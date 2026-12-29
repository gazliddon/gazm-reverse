pub mod d64;
pub const HARDWARE: &str = include_str!("../assets/c64.gazm");
pub mod vice;
use serde::Deserialize;
use serde_json::json;
use std::fs;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Options {
    rebuilt: String,
}
pub fn rebuilt(folder: &std::path::Path) -> Result<String, String> {
    let path = folder.join("c64.toml");
    let config = match fs::read_to_string(path) {
        Ok(v) => v,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok("rebuilt.prg".into()),
        Err(e) => return Err(e.to_string()),
    };
    let options: Options = toml::from_str(&config).map_err(|e| e.to_string())?;
    let name = options.rebuilt;
    if !name.to_ascii_lowercase().ends_with(".prg")
        || std::path::Path::new(&name).file_name() != Some(name.as_ref())
    {
        return Err("Expected a local .prg filename".into());
    }
    Ok(name)
}
pub fn sprite(base: u16, origin: u16, bytes: &[u8], multi: bool) -> Result<String, String> {
    if base % 64 != 0 {
        return Err("VIC-II sprite blocks require 64-byte alignment".into());
    }
    let start = base.checked_sub(origin).ok_or("Outside game.bin")? as usize;
    let data = bytes.get(start..start + 64).ok_or("Incomplete block")?;

    let pixels = data[..63]
        .chunks_exact(3)
        .map(|row| {
            row.iter()
                .flat_map(|byte| {
                    let n = if multi { 4 } else { 8 };
                    (0..n).rev().map(move |i| {
                        if multi {
                            b".123"[((byte >> (2 * i)) & 3) as usize] as char
                        } else if (byte >> i) & 1 == 1 {
                            '#'
                        } else {
                            '.'
                        }
                    })
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>();
    Ok(json!({"address":format!("${base:04X}"),"bank_offset":base%16384,"pointer":(base%16384)/64,"multicolor":multi,"pixels":pixels,"unused_byte":data[63],"scope":"VIC-II interpretation of image bytes. Confirm use with a live sprite pointer and bank."}).to_string())
}
