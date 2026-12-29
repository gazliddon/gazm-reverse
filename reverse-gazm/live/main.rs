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
fn target(root: &Path, t: &toml::Value) -> Result<Value, String> {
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
    let writes=f.writes.iter().map(|w|json!({"logical":w.logical,"physical":w.physical,"instruction":w.instruction,"origin":origin(&w.origin),"macros":w.macros})).collect::<Vec<_>>();
    Ok(
        json!({"target":f.target,"cpu":format!("{:?}",f.cpu),"symbols":symbols,"expansions":expansions,"writes":writes}),
    )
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
    for t in config["targets"].as_array().ok_or("no targets")? {
        results.push(target(root, t)?);
    }
    println!("{}", json!({"project":path,"targets":results}));
    Ok(())
}
