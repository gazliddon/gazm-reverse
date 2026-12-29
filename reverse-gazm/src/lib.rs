//! Reassemble into private temporary files and compare the full image.
use gazm::{assembler::Assembler, cpukind::CpuKind, opts::Opts};
use reverse_6502::{Analysis, Project};
use std::fs;
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub fn verify(base: u16, bytes: &[u8], p: &Project, a: &Analysis) -> Result<(), String> {
    let tmp = tempfile::tempdir().map_err(err)?;
    let dir = tmp.path();
    for t in p.tables.iter().filter(|t| t.incbin) {
        let start = t.start.checked_sub(base).ok_or("Table before image")? as usize;
        if t.name.contains(['/', '\\']) {
            return Err("Invalid asset name".into());
        }
        let data = bytes
            .get(start..start.checked_add(t.length).ok_or("Asset overflow")?)
            .ok_or("Asset outside image")?;
        fs::write(dir.join(format!("{}.bin", t.name)), data).map_err(err)?;
    }

    let path = dir.join("main.gazm");
    fs::write(&path, &a.source).map_err(err)?;
    let mut asm = Assembler::new(Opts {
        project_file: path,
        assemble_dir: Some(dir.to_owned()),
        cpu: CpuKind::Cpu6502,
        ..Default::default()
    })
    .map_err(|e| format!("{e:?}"))?;
    asm.assemble()
        .map_err(|e| format!("Reassembly failed {e:?}"))?;
    if asm
        .get_binary()
        .get_bytes(base as usize, bytes.len())
        .map_err(|e| format!("{e:?}"))?
        != bytes
    {
        return Err("Reassembled bytes differ".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verifies_an_incbin_and_rejects_an_instruction_change() {
        let p: Project = toml::from_str(
            "entries=[4096]\n[[tables]]\nname='tiles'\nstart=4097\nlength=2\nincbin=true",
        )
        .unwrap();
        let bytes = [0x60, 0x34, 0x56];
        let mut a = p.analyze(4096, &bytes).unwrap();
        verify(4096, &bytes, &p, &a).unwrap();
        a.source = a.source.replace("rts", "nop");
        assert!(verify(4096, &bytes, &p, &a)
            .unwrap_err()
            .contains("bytes differ"));
    }
}
pub mod modules;
