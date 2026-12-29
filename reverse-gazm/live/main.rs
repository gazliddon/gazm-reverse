//! Optional bridge for the IR worktree. One completed in-memory assembly per target.
use gazm::{
    assembler::{
        facts::{Origin, Position},
        Assembler,
    },
    cpukind::CpuKind,
    opts::Opts,
};
use serde_json::{json, Value};
use std::{fs, path::Path};
/// Report explicit data operands only. No implicit stack, pointer or fetch traffic.
fn memory_6809(db: &emu6809::isa::Dbase, bytes: &[u8]) -> Option<Value> {
    use emu6809::isa::AddrModeEnum::{Direct, Extended};
    let (opcode, operand) = match bytes {
        [prefix @ (0x10 | 0x11), op, rest @ ..] => (u16::from_be_bytes([*prefix, *op]), rest),
        [op, rest @ ..] => (u16::from(*op), rest),
        _ => return None,
    };
    let ins = db.get(opcode);
    if ins.size != bytes.len() {
        return None;
    }
    let address = match (ins.addr_mode, operand) {
        (Direct, [lo]) => u16::from(*lo),
        (Extended, [hi, lo]) => u16::from_be_bytes([*hi, *lo]),
        _ => return None,
    };
    let (access, width) = match ins.action.as_str() {
        "sta" | "stb" | "clr" => ("write", 1),
        "std" | "stx" | "sty" | "stu" | "sts" => ("write", 2),
        "ldd" | "ldx" | "ldy" | "ldu" | "lds" | "cmpd" | "cmpx" | "cmpy" | "cmpu" | "cmps"
        | "subd" | "addd" => ("read", 2),
        "neg" | "com" | "lsr" | "ror" | "asr" | "lsl_asl" | "rol" | "dec" | "inc" => {
            ("read_modify_write", 1)
        }
        "lda" | "ldb" | "bita" | "bitb" | "tst" | "cmpa" | "cmpb" | "anda" | "andb" | "eora"
        | "eorb" | "ora" | "orb" | "adca" | "adcb" | "adda" | "addb" | "suba" | "subb" | "sbca"
        | "sbcb" => ("read", 1),
        _ => return None,
    };
    Some(
        json!({"mode":ins.addr_mode.to_string(),"operand":address,"width":width,"access":access,"mnemonic":ins.action}),
    )
}

fn site(asm: &Assembler, p: &Position, root: &Path) -> Value {
    let info = match asm.get_source_info(p) {
        Ok(info) => info,
        Err(e) => {
            return json!({"unresolved":format!("{e:?}"),"line":p.line()+1,"column":p.col()+1,"span":p.range()})
        }
    };
    let file = info.file();
    json!({"file":file.strip_prefix(root).unwrap_or(file),"line":p.line()+1,"column":p.col()+1,"span":p.range()})
}
fn target(root: &Path, t: &toml::Value, config: &toml::Value) -> Result<Value, String> {
    let field = |key: &str| {
        t.get(key)
            .and_then(|x| x.as_str())
            .ok_or_else(|| format!("missing {key}"))
    };
    let name = field("name")?;
    let cpu = match field("cpu")? {
        "CpuJagrisc" => CpuKind::CpuJagrisc,
        "Cpu68000" => CpuKind::Cpu68000,
        "Cpu6809" => CpuKind::Cpu6809,
        "Cpu6502" => CpuKind::Cpu6502,
        other => return Err(format!("unsupported CPU {other}")),
    };
    let mut opts = Opts {
        target_name: Some(name.into()),
        assemble_dir: Some(root.into()),
        project_file: field("project-file")?.into(),
        cpu,
        madmac_compat: t
            .get("madmac-compat")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        ..Default::default()
    };
    if let Some(n) = t.get("mem-size").and_then(|v| v.as_integer()) {
        opts.mem_size = n.try_into().map_err(|_| "invalid memory size")?;
    }
    for table in [config, t] {
        if let Some(vars) = table.get("vars").and_then(toml::Value::as_table) {
            for (name, value) in vars {
                opts.vars.set_var(
                    name.as_str(),
                    value.as_str().ok_or("expected string variable")?,
                );
            }
        }
    }
    let asm = Assembler::assemble_with_facts(opts).map_err(|e| format!("{name}: {e:?}"))?;
    let f = asm
        .asm_out
        .source_facts
        .as_deref()
        .ok_or("no source facts")?;
    let origin = |o: &Origin| json!({"source":site(&asm,&o.position,root),"includes":o.includes.iter().map(|p|site(&asm,p,root)).collect::<Vec<_>>()});
    let mut symbols = vec![];
    for s in &f.symbols {
        let sym = asm
            .get_symbols()
            .get_symbol_info_from_id(s.id)
            .map_err(|e| format!("{e:?}"))?;
        symbols.push(
            json!({"name":sym.name(),"qualified":sym.scoped_name(),"value":sym.value,
            "role":format!("{:?}",s.role),"origin":origin(&s.origin),"expansion":s.expansion}),
        );
    }
    let expansions=f.expansions.iter().map(|x|json!({"scope":x.scope_id,"call":origin(&x.call),"declaration":origin(&x.declaration)})).collect::<Vec<_>>();
    let db = matches!(cpu, CpuKind::Cpu6809).then(emu6809::isa::Dbase::new);
    let writes = f.writes.iter().map(|w| {
        let mut row = json!({"logical":w.logical,"physical":w.physical,"instruction":w.instruction,
                             "origin":origin(&w.origin),"macros":w.macros});
        if let Some(db) = &db {
            if w.instruction && (2..=4).contains(&w.physical.len()) {
                if let Ok(data) = asm.asm_out.binary.get_bytes_range(w.physical.clone()) {
                    if let Some(memory) = memory_6809(db, data) {
                        row["memory"] = memory;
                    }
                }
            }
        }
        row
    }).collect::<Vec<_>>();
    let mut result = json!({"target":f.target,"cpu":format!("{:?}",f.cpu),"symbols":symbols,
                            "expansions":expansions,"writes":writes});
    if db.is_some() {
        result["memory_6809"] = json!(1);
    }
    Ok(result)
}
fn main() -> Result<(), String> {
    let file = std::env::args_os()
        .nth(1)
        .ok_or("expected built manifest")?;
    let path = fs::canonicalize(file).map_err(|e| e.to_string())?;
    let root = path.parent().unwrap();
    let config: toml::Value = fs::read_to_string(&path)
        .map_err(|e| e.to_string())?
        .parse()
        .map_err(|e: toml::de::Error| e.to_string())?;
    let mut results = vec![];
    let selected = std::env::args().nth(2);
    for t in config["targets"].as_array().ok_or("no targets")? {
        if selected
            .as_deref()
            .is_some_and(|name| t.get("name").and_then(toml::Value::as_str) != Some(name))
        {
            continue;
        }
        results.push(target(root, t, &config)?);
    }
    if results.is_empty() {
        return Err("No matching target".into());
    }
    println!("{}", json!({"project":path,"targets":results}));
    Ok(())
}
