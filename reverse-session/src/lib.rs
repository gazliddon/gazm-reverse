//! Shared project operations for native, command-line and MCP clients.
pub mod batch;
pub mod c64;
pub mod experiment;
pub mod notes;
pub mod research;
pub mod source;
pub mod vice;
use emu6502::{cpu::Mos6502, cpu_core::AddrModeEnum};
use emucore::{byteorder::LittleEndian, cpu::Cpu, mem::MemBlock};
use reverse_6502::{Analysis, Project};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
};

#[derive(Deserialize, JsonSchema)]
pub struct Query {
    /// Hex address such as $0820, or project symbol.
    address: String,
    /// Maximum rows, 1 to 96.
    count: Option<usize>,
    /// Number of matching records to skip.
    offset: Option<usize>,
}
#[derive(Deserialize, JsonSchema)]
pub struct Search {
    /// Case-insensitive symbol substring, for example CIA1 or ptr_.
    text: String,
    offset: Option<usize>,
}
#[derive(Deserialize, JsonSchema)]
pub struct Slot {
    /// Hex slot index, for example 7f.
    index: String,
    /// Distance between parallel array bases in bytes, defaults to 128.
    stride: Option<u16>,
}
#[derive(Deserialize, JsonSchema)]
pub struct Patch {
    address: String,
    value: u8,
}
#[derive(Deserialize, JsonSchema)]
pub struct Probe {
    /// Start and stop are hex addresses or symbols. Stop is exclusive.
    start: String,
    stop: String,
    /// Up to 32 initial byte assignments in disposable RAM. Values are decimal.
    #[serde(default)]
    initial: Vec<Patch>,
    /// Up to 32 hex addresses or symbols. Use table[3], table[X] or table[Y] with initial register values.
    #[serde(default)]
    watch: Vec<String>,
    /// Include the first 128 executed instructions with cycle costs.
    trace: Option<bool>,
    x: Option<u8>,
    y: Option<u8>,
    a: Option<u8>,
    /// Instruction budget, maximum 4096.
    steps: Option<usize>,
}
fn hex(v: u16) -> String {
    format!("${v:04X}")
}
pub fn parse(s: &str) -> Result<u16, String> {
    u16::from_str_radix(
        s.trim().trim_start_matches('$').trim_start_matches("0x"),
        16,
    )
    .map_err(|_| format!("Unknown address or symbol {s}"))
}
pub struct Snapshot {
    config: String,
    bytes: Vec<u8>,
    base: u16,
    p: Project,
    graph: std::sync::OnceLock<reverse_6502::research::Graph>,
    a: Analysis,
}
impl Snapshot {
    fn addr(&self, s: &str) -> Result<u16, String> {
        if s.starts_with('$') || s.starts_with("0x") {
            return parse(s);
        }
        if let Some(alias) = self
            .p
            .aliases
            .iter()
            .find(|v| v.name.eq_ignore_ascii_case(s))
        {
            return Ok(alias.address);
        }
        if let Some(r) = self.p.ram.iter().find(|r| {
            r.name
                .as_ref()
                .is_some_and(|name| name.eq_ignore_ascii_case(s))
        }) {
            return Ok(r.start);
        }
        let mut matches = self.a.names.iter().filter(|(pc, n)| {
            n.eq_ignore_ascii_case(s)
                || self.a.local_scopes.get(pc).is_some_and(|owner| {
                    format!("{}.{}", self.a.names[owner], n.trim_start_matches('!'))
                        .eq_ignore_ascii_case(s)
                })
        });
        let Some((&pc, _)) = matches.next() else {
            return parse(s);
        };
        if matches.next().is_some() {
            return Err("Ambiguous local name. Use owner.local or a hexadecimal address".into());
        }
        Ok(pc)
    }
    fn row(&self, pc: u16) -> Value {
        let i = self.a.code[&pc];
        let operand = i.operand.filter(|_| i.mode != AddrModeEnum::Immediate);
        json!({"pc":hex(pc),"label":self.a.names.get(&pc),"asm":i.to_string(),"repeat_start":self.a.repeat_sites.get(&pc).map(|v|hex(*v)),"alias_operand":self.a.alias_operands.get(&pc),"grid_operand":self.a.grid_operands.get(&pc),"constant":self.a.immediates.get(&pc),"vector_operand":self.a.vector_operands.get(&pc).map(|(t,k)|json!({"address":hex(*t),"name":self.a.names.get(t),"part":format!("{k:?}")})),"target":operand.and_then(|v|self.a.names.get(&v)),"local_scope":self.a.local_scopes.get(&pc).map(|v|hex(*v)),"routine":self.p.routines.iter().find(|v|v.address==pc),"comment":self.p.comments.iter().find(|c|c.address==pc).map(|c|&c.text)})
    }
    fn probe(&self, q: Probe) -> Result<Value, String> {
        if q.initial.len() > 32 || q.watch.len() > 32 {
            return Err("Maximum 32 initial bytes and 32 watches".into());
        }
        let mut cpu = Mos6502::new(MemBlock::<LittleEndian>::new("scratch", false, &(0..65536)));
        cpu.bus.data[self.base as usize..][..self.bytes.len()].copy_from_slice(&self.bytes);
        cpu.r.pc = self.addr(&q.start)?;
        let stop = self.addr(&q.stop)?;
        cpu.r.x = q.x.unwrap_or(0);
        cpu.r.y = q.y.unwrap_or(0);
        cpu.r.a = q.a.unwrap_or(0);
        let input = json!({"X":cpu.r.x,"Y":cpu.r.y});
        for v in q.initial {
            cpu.bus.data[experiment::addr(self, &v.address, Some(&input))? as usize] = v.value
        }
        let watch = q
            .watch
            .iter()
            .map(|n| experiment::addr(self, n, Some(&input)))
            .collect::<Result<Vec<_>, _>>()?;
        let mut before = [0u8; 32];
        let mut changes = vec![];
        let mut trace = vec![];
        let mut reason = "budget";
        for _ in 0..q.steps.unwrap_or(256).min(4096) {
            let pc = cpu.r.pc;
            if pc == stop {
                break;
            }
            if pc < self.base || pc as usize >= self.base as usize + self.bytes.len() {
                reason = "outside image";
                break;
            }
            for (old, &addr) in before.iter_mut().zip(&watch) {
                *old = cpu.bus.data[addr as usize];
            }
            let step = cpu
                .step()
                .map_err(|s| format!("CPU stopped at {} {s:?}", hex(pc)))?;
            if q.trace == Some(true) && trace.len() < 128 {
                trace
                    .push(json!({"pc":hex(pc),"cycles":step.cycles,"label":self.a.names.get(&pc)}));
            }
            for (&addr, old) in watch.iter().zip(before) {
                let new = cpu.bus.data[addr as usize];
                if new != old && changes.len() < 96 {
                    changes.push(json!([hex(pc), hex(addr), old, new]));
                }
            }
        }
        if cpu.r.pc == stop {
            reason = "stop"
        }
        Ok(
            json!({"model":"isolated NMOS CPU, zero-filled flat RAM outside image, no hardware, ROM or interrupts","reason":reason,"pc":hex(cpu.r.pc),"cycles":cpu.stats().cycles,"trace":trace,"steps":cpu.stats().instructions,"registers":{"a":cpu.r.a,"x":cpu.r.x,"y":cpu.r.y,"p":cpu.r.p.bits()},"first_96_changes_pc_address_old_new":changes,"final":watch.iter().map(|&v|(hex(v),cpu.bus.data[v as usize])).collect::<Vec<_>>()}),
        )
    }
}
#[derive(Clone)]
pub struct Workbench {
    vice: Arc<Mutex<Option<vice::Monitor>>>,
    folder: PathBuf,
    base: u16,
    cache: Arc<Mutex<Option<Arc<Snapshot>>>>,
}
impl Workbench {
    fn snapshot(&self) -> Result<Arc<Snapshot>, String> {
        let mut cache = self.cache.lock().map_err(|_| "cache unavailable")?;
        let config =
            fs::read_to_string(self.folder.join("project.toml")).map_err(|e| e.to_string())?;
        let bytes = fs::read(self.folder.join("game.bin")).map_err(|e| e.to_string())?;
        if let Some(old) = cache.as_ref() {
            if old.config == config && old.bytes == bytes {
                return Ok(old.clone());
            }
        }
        let p: Project = toml::from_str(&config).map_err(|e| e.to_string())?;
        let a = p.analyze(self.base, &bytes)?;
        let snap = Arc::new(Snapshot {
            graph: Default::default(),
            config,
            bytes,
            base: self.base,
            p,
            a,
        });
        *cache = Some(snap.clone());
        Ok(snap)
    }
}
impl Workbench {
    pub fn open(folder: PathBuf, base: u16) -> Result<Self, String> {
        let app = Self {
            folder,
            base,
            vice: Default::default(),
            cache: Default::default(),
        };
        app.snapshot()?;
        Ok(app)
    }
    pub fn verify_image(&self) -> Result<usize, String> {
        let s = self.snapshot()?;
        reverse_gazm::verify(s.base, &s.bytes, &s.p, &s.a)?;
        Ok(s.bytes.len())
    }
    pub fn record_layouts(&self) -> Result<String, String> {
        research::layouts(self)
    }
    pub fn routine_summary(&self, q: Query) -> Result<String, String> {
        research::routine(self.snapshot()?.as_ref(), q)
    }
    pub fn memory_usage(&self, q: research::Range) -> Result<String, String> {
        research::memory(self.snapshot()?.as_ref(), q)
    }
    pub fn infer_tables(&self, q: research::Page) -> Result<String, String> {
        Ok(research::tables(self.snapshot()?.as_ref(), q))
    }
    pub fn research_status(&self, q: research::Page) -> Result<String, String> {
        notes::status(self, q)
    }
    pub fn c64_sprite_preview(&self, q: c64::Sprite) -> Result<String, String> {
        c64::sprite(self.snapshot()?.as_ref(), q)
    }
    pub fn inspect_record(&self, q: research::Record) -> Result<String, String> {
        research::inspect(self, q)
    }
    pub fn trace_record(&self, q: research::Timeline) -> Result<String, String> {
        research::timeline(self, q)
    }
    pub fn trace_writes(&self, q: research::Watch) -> Result<String, String> {
        research::writes(self, q)
    }
    pub fn rename_symbol(&self, q: batch::Rename) -> Result<String, String> {
        batch::rename(self, q)
    }
    pub fn vice_launch(&self, q: vice::Launch) -> Result<String, String> {
        self.launch(
            q.image.unwrap_or(vice::Image::Snapshot),
            q.stop_at_entry.unwrap_or(false),
            q.save_entry.unwrap_or(false),
        )
    }
    pub fn vice_restore(&self) -> Result<String, String> {
        self.restore()
    }
    pub fn vice_state(&self) -> Result<String, String> {
        self.live(|m, s| Ok(m.state(s)?.to_string()))
    }
    pub fn vice_memory(&self, q: vice::Memory) -> Result<String, String> {
        self.live(|m, s| {
            let pc = s.addr(&q.address)?;
            let count = q.count.unwrap_or(16);
            if !(1..=1024).contains(&count) {
                return Err("count must be 1..1024".into());
            }
            let data = m.memory(pc, count, q.ram.unwrap_or(false))?;
            let text = data
                .iter()
                .map(|v| format!("{v:02X}"))
                .collect::<Vec<_>>()
                .join(" ");
            Ok(
                json!({"address":hex(pc),"bytes_decimal":data,"hex":text,"paused":true})
                    .to_string(),
            )
        })
    }
    pub fn vice_until(&self, q: vice::Until) -> Result<String, String> {
        self.live(|m, s| {
            Ok(m.until(
                s,
                s.addr(&q.address)?,
                q.access,
                q.timeout_ms.unwrap_or(5000).clamp(100, 20000),
            )?
            .to_string())
        })
    }
    pub fn vice_control(&self, q: vice::Control) -> Result<String, String> {
        use vice::Action::*;
        if matches!(q.action, Disconnect) {
            *self.vice.lock().map_err(|_| "Monitor unavailable")? = None;
            return Ok(json!({"disconnected":true}).to_string());
        }
        self.live(|m, s| {
            match q.action {
                Resume => {
                    m.cmd(0xaa, &[])?;
                    return Ok(json!({"running":true}).to_string());
                }
                Step => {
                    let n = q.instructions.unwrap_or(1);
                    if !(1..=1000).contains(&n) {
                        return Err("instructions must be 1..1000".into());
                    }
                    m.state(s)?;
                    m.cmd(0x71, &[0, n as u8, (n >> 8) as u8])?;
                    if !m.wait(3000)? {
                        return Err("Step timed out".into());
                    }
                }
                _ => {}
            }
            Ok(m.state(s)?.to_string())
        })
    }
    pub fn vice_joystick(&self, q: vice::Joy) -> Result<String, String> {
        if !(1..=2).contains(&q.port) || q.bits > 31 || !(1..=300).contains(&q.frames) {
            return Err("Invalid controller or duration".into());
        }
        self.live(|m, _| {
            m.cmd(
                0xa3,
                &[q.port, q.bits, 0, q.frames as u8, (q.frames >> 8) as u8],
            )?;
            Ok(json!({"queued":true,"paused":true}).to_string())
        })
    }
    pub fn vice_screen(&self) -> Result<Vec<u8>, String> {
        self.live(|m, _| m.frame())
    }
    pub fn vice_compare(&self) -> Result<String, String> {
        self.live(|m, s| {
            let mut differences = vec![];
            let mut total = 0;
            for (i, chunk) in s.bytes.chunks(16384).enumerate() {
                let base = s.base as usize + 16384 * i;
                for (off, (&expected, actual)) in chunk
                    .iter()
                    .zip(m.memory(base as u16, chunk.len(), true)?)
                    .enumerate()
                {
                    if actual != expected {
                        total += 1;
                        if differences.len() < 32 {
                            differences.push(json!([hex((base + off) as u16), expected, actual]))
                        }
                    }
                }
            }
            let report = json!({
            "paused":true, "compared":s.bytes.len(), "different":total,
            "address_expected_actual":differences
            });
            Ok(report.to_string())
        })
    }
    pub fn find_notes(&self, q: notes::Find) -> Result<String, String> {
        notes::find(self, q)
    }
    pub fn read_note(&self, q: notes::Id) -> Result<String, String> {
        notes::read(self, q)
    }
    pub fn save_note(&self, q: notes::Note) -> Result<String, String> {
        self.save(q)
    }
    pub fn overview(&self) -> Result<String, String> {
        let s = self.snapshot()?;
        Ok(json!({"base":hex(s.base),"size":s.bytes.len(),"instructions":s.a.code.len(),"blocks":s.a.blocks.len(),"entries":s.p.entries.iter().copied().map(hex).collect::<Vec<_>>(),"constants":s.p.constants.iter().map(|c|(&c.name,c.value)).collect::<Vec<_>>(),"names":s.p.names.iter().map(|(k,&v)|(k,hex(v))).collect::<Vec<_>>(),"references":s.p.references.iter().map(|r|json!({"source":r.url,"terms":r.terms})).collect::<Vec<_>>(),"io_visible":s.p.io_visible}).to_string())
    }
    pub fn disassemble(&self, q: Query) -> Result<String, String> {
        let s = self.snapshot()?;
        let mut pc = s.addr(&q.address)?;
        let mut lines = vec![];
        let skip = q.offset.unwrap_or(0).min(65536);
        for n in 0..skip + q.count.unwrap_or(24).clamp(1, 96) {
            let Some(i) = s.a.code.get(&pc) else { break };
            if n >= skip {
                lines.push(s.row(pc))
            }
            let Some(next) = pc.checked_add(i.size as u16) else {
                break;
            };
            pc = next;
        }
        if lines.is_empty() {
            return Err(
                "No analysed instruction here. Check memory or use an instruction boundary.".into(),
            );
        }
        Ok(json!(lines).to_string())
    }
    pub fn xrefs(&self, q: Query) -> Result<String, String> {
        let s = self.snapshot()?;
        let pc = s.addr(&q.address)?;
        let refs = s.a.refs.get(&pc).map(Vec::as_slice).unwrap_or_default();
        let mut rows = refs.iter().collect::<Vec<_>>();
        rows.sort_by_key(|x| x.from);
        Ok(json!({"address":hex(pc),"name":s.a.names.get(&pc),"total":rows.len(),"refs":rows.into_iter().skip(q.offset.unwrap_or(0)).take(q.count.unwrap_or(32).clamp(1,96)).map(|r|json!([hex(r.from),format!("{:?}",r.access),s.a.code[&r.from].to_string()])).collect::<Vec<_>>()}).to_string())
    }
    pub fn memory(&self, q: Query) -> Result<String, String> {
        let s = self.snapshot()?;
        let index = s
            .addr(&q.address)?
            .checked_sub(s.base)
            .ok_or("outside image")? as usize;
        let i = index
            .checked_add(q.offset.unwrap_or(0))
            .filter(|&v| v < s.bytes.len())
            .ok_or("outside image")?;
        Ok(json!({"address":hex(s.base+i as u16),"bytes":s.bytes[i..].iter().take(q.count.unwrap_or(32).clamp(1,96)).map(|b|format!("{b:02X}")).collect::<Vec<_>>(),"image":"pre-entry"}).to_string())
    }
    pub fn symbols(&self, q: Search) -> Result<String, String> {
        let s = self.snapshot()?;
        let query = q.text.to_ascii_lowercase();
        Ok(json!(s
            .a
            .names
            .iter()
            .filter(|(_, n)| n.to_ascii_lowercase().contains(&query))
            .skip(q.offset.unwrap_or(0))
            .take(64)
            .map(|(&v, n)| (hex(v), n))
            .collect::<Vec<_>>())
        .to_string())
    }
    pub fn slot_candidates(&self, q: Slot) -> Result<String, String> {
        let s = self.snapshot()?;
        let stride = q.stride.unwrap_or(128);
        let ix = parse(&q.index)?;
        if ix >= stride || stride < 2 {
            return Err("index must be below stride, stride at least 2".into());
        }
        let mut out = vec![];
        for (&base, refs) in &s.a.refs {
            if base % stride != 0 {
                continue;
            }
            let Some(addr) = base.checked_add(ix) else {
                continue;
            };
            let Some(direct) = s.a.refs.get(&addr) else {
                continue;
            };
            let indexed = refs.iter().filter(|x| x.indexed).count();
            if indexed > 0 && direct.iter().any(|x| !x.indexed) {
                out.push(json!({"base":hex(base),"indexed":indexed,"slot":hex(addr),"direct_sites":direct.iter().filter(|x|!x.indexed).take(8).map(|x|hex(x.from)).collect::<Vec<_>>()}));
                if out.len() >= 64 {
                    break;
                }
            }
        }
        Ok(json!(out).to_string())
    }
    pub fn probe_batch(&self, q: batch::Batch) -> Result<String, String> {
        Ok(batch::run(self.snapshot()?.as_ref(), q)?.to_string())
    }
    pub fn edit_metadata(&self, q: batch::Edit) -> Result<String, String> {
        batch::edit(self, q)
    }
    pub fn source_quality(&self, q: batch::Quality) -> Result<String, String> {
        Ok(batch::quality(self.snapshot()?.as_ref(), q).to_string())
    }
    pub fn vice_experiment(&self, q: experiment::Request) -> Result<String, String> {
        experiment::execute(self, q)
    }
    pub fn probe(&self, q: Probe) -> Result<String, String> {
        Ok(self.snapshot()?.probe(q)?.to_string())
    }
}
