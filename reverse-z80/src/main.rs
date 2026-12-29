use reverse_z80::project::Project;
use serde_json::json;
use std::{env, fs};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let project: Project =
        toml::from_str(&fs::read_to_string(args.next().ok_or("project.toml")?)?)?;
    let bytes = fs::read(args.next().ok_or("image.bin")?)?;
    let a = project.analyze(&bytes)?;
    if let Some(query) = args.next() {
        if query == "--report" {
            let rows=a.graph.iter().map(|(pc,i)|json!({"pc":pc,"next":i.successors,"calls":i.calls,"exit":i.exit,"accesses":i.accesses})).collect::<Vec<_>>();
            println!(
                "{}",
                json!({"instructions":rows.len(),"code_bytes":a.code_bytes,"warnings":a.warnings,"names":a.names,"graph":rows})
            );
        } else {
            let pc = a
                .names
                .iter()
                .find(|(_, name)| **name == query)
                .map(|(k, _)| *k)
                .or_else(|| u16::from_str_radix(query.trim_start_matches('$'), 16).ok())
                .ok_or("Expected symbol, hexadecimal PC or --report")?;
            if !a.graph.contains_key(&(pc as u64)) {
                return Err("Not an instruction boundary".into());
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&reverse_core::summarize(&a.graph, pc.into(), 4096))?
            );
        }
    } else {
        eprintln!(
            "{} instructions, {} code bytes, {} other bytes",
            a.graph.len(),
            a.code_bytes,
            bytes.len() - a.code_bytes
        );
        for w in a.warnings {
            eprintln!("{w}")
        }
        print!("{}", a.source);
    }
    Ok(())
}
