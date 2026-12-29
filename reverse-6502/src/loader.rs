//! Run a PRG in flat RAM, with bounded stages and explicit ROM call stubs.
use emu6502::cpu::Mos6502;
use emucore::{byteorder::LittleEndian, cpu::Cpu, mem::MemBlock};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recipe {
    stage: Vec<Stage>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Stage {
    start: u16,
    stop: u16,
    limit: u32,
    #[serde(default)]
    return_from: Vec<u16>,
    #[serde(default)]
    brk: Option<Dispatch>,
    #[serde(default)]
    check: Vec<Check>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Dispatch {
    at: u16,
    vector: u16,
    target: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Check {
    address: u16,
    bytes: Vec<u8>,
}

pub fn unpack(prg: &[u8], recipe: &str) -> Result<Vec<u8>, String> {
    let recipe: Recipe = toml::from_str(recipe).map_err(|e| e.to_string())?;
    if recipe.stage.is_empty() || prg.len() < 3 || prg.len() > 65538 {
        return Err("expected PRG with payload and at least one stage".into());
    }
    let base = u16::from_le_bytes([prg[0], prg[1]]) as usize;
    let mut cpu = Mos6502::new(MemBlock::<LittleEndian>::new("ram", false, &(0..65536)));
    cpu.bus
        .data
        .get_mut(base..base + prg.len() - 2)
        .ok_or("PRG exceeds RAM")?
        .copy_from_slice(&prg[2..]);
    for stage in recipe.stage {
        cpu.r.pc = stage.start;
        for _ in 0..stage.limit {
            if cpu.r.pc == stage.stop {
                break;
            }
            if stage.return_from.contains(&cpu.r.pc) {
                let lo = cpu.bus.data[0x100 + cpu.r.s.wrapping_add(1) as usize];
                let hi = cpu.bus.data[0x100 + cpu.r.s.wrapping_add(2) as usize];
                cpu.r.s = cpu.r.s.wrapping_add(2);
                cpu.r.pc = u16::from_le_bytes([lo, hi]).wrapping_add(1);
                continue;
            }
            if let Some(b) = stage.brk.as_ref().filter(|b| b.at == cpu.r.pc) {
                let v = b.vector as usize;
                if cpu.bus.data[b.at as usize] != 0
                    || cpu.bus.data.get(v..v + 2) != Some(b.target.to_le_bytes().as_slice())
                {
                    return Err("unexpected BRK instruction or vector".into());
                }
                cpu.r.pc = b.target;
                continue;
            }
            cpu.step().map_err(|e| format!("{e:?}"))?;
        }
        if cpu.r.pc != stage.stop {
            return Err(format!(
                "step limit reached at ${:04x}, expected ${:04x}",
                cpu.r.pc, stage.stop
            ));
        }
        for check in stage.check {
            let start = check.address as usize;
            if cpu.bus.data.get(start..start + check.bytes.len()) != Some(check.bytes.as_slice()) {
                return Err(format!("unexpected RAM at ${start:04x}"));
            }
        }
    }
    Ok(cpu.bus.data.to_vec())
}

#[test]
fn bounded_loader() {
    let recipe = "[[stage]]\nstart=4096\nstop=4100\nlimit=2\ncheck=[{address=42,bytes=[7]}]";
    let prg = [0, 16, 0xa9, 7, 0x85, 42];
    assert_eq!(unpack(&prg, recipe).unwrap()[42], 7);
    assert!(unpack(&prg, &recipe.replace("limit=2", "limit=1")).is_err());
    assert!(unpack(&[255, 255, 0, 1], recipe).is_err());
    assert!(unpack(&prg, &recipe.replace("[7]", "[8]")).is_err());
}
