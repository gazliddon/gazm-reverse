use reverse_6502::Project;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1).peekable();
    if matches!(
        args.peek().map(String::as_str),
        Some("--d64" | "--unpack-prg")
    ) {
        use std::io::Write;
        let mode = args.next().unwrap();
        let input = std::fs::read(args.next().ok_or("expected input path")?)?;
        let parameter = args.next().ok_or("expected PRG name or loader recipe")?;
        if args.next().is_some() {
            return Err("unexpected argument".into());
        }
        let bytes = if mode == "--d64" {
            reverse_6502::d64::extract(&input, parameter.as_bytes())?
        } else {
            reverse_6502::loader::unpack(&input, &std::fs::read_to_string(parameter)?)?
        };
        std::io::stdout().lock().write_all(&bytes)?;
        return Ok(());
    }
    if args.peek().map(String::as_str) == Some("--sites") {
        use reverse_session::source::{Index, Lookup};
        args.next();
        let index = Index::open(std::path::Path::new(
            &args.next().ok_or("expected source index")?,
        ))?;
        let q = Lookup {
            term: args.next().ok_or("expected symbol or $address")?,
            target: args.next(),
            offset: None,
        };
        let image = if let Some(path) = args.next() {
            Some((
                std::fs::read(path)?,
                usize::from_str_radix(
                    args.next()
                        .ok_or("expected hex origin")?
                        .trim_start_matches("0x"),
                    16,
                )?,
            ))
        } else {
            None
        };
        if args.next().is_some() {
            return Err("unexpected argument".into());
        }
        println!(
            "{}",
            index.query(&q, image.as_ref().map(|(b, n)| (b.as_slice(), *n)))?
        );
        return Ok(());
    }
    if args.peek().map(String::as_str) == Some("--atr") {
        args.next();
        let data = std::fs::read(args.next().ok_or("expected ATR path")?)?;
        let disk = reverse_6502::research::atr::Atr::parse(&data)?;
        if let Some(first) = args.next() {
            let bytes = disk.sectors(
                first.parse()?,
                args.next().ok_or("expected sector count")?.parse()?,
            )?;
            if args.next().is_some() {
                return Err("unexpected argument".into());
            }
            std::io::Write::write_all(&mut std::io::stdout(), bytes)?;
        } else {
            println!(
                "{} sectors, {} bytes per standard sector",
                disk.count, disk.size
            );
        }
        return Ok(());
    }
    let row = if args.peek().map(String::as_str) == Some("--row-function") {
        args.next();
        Some((
            args.next().ok_or("expected stride constant")?,
            args.next().ok_or("expected function name")?,
        ))
    } else {
        None
    };
    if args.peek().map(String::as_str) == Some("--split") {
        args.next();
        let layout = std::fs::read_to_string(args.next().ok_or("expected layout TOML")?)?;
        let listing = std::fs::read_to_string(args.next().ok_or("expected rendered listing")?)?;
        let dir = args.next().ok_or("expected new source directory")?;
        if args.next().is_some() {
            return Err("unexpected split argument".into());
        }
        print!(
            "{}",
            reverse_gazm::modules::generate(&layout, &listing, std::path::Path::new(&dir))?
        );
        return Ok(());
    }
    if matches!(
        args.peek().map(String::as_str),
        Some("--quality" | "--verify")
    ) {
        let mode = args.next().unwrap();
        let folder = std::path::PathBuf::from(args.next().ok_or("expected project directory")?)
            .canonicalize()?;
        let base = reverse_session::parse(&args.next().ok_or("expected hex origin")?)?;
        let app = reverse_session::Workbench::open(folder, base)?;
        if mode == "--quality" {
            println!("{}", app.source_quality(Default::default())?);
        } else {
            println!("Verified {} bytes", app.verify_image()?);
        }
        return Ok(());
    }
    let mut project: Project = toml::from_str(&std::fs::read_to_string(
        args.next().ok_or("expected project.toml")?,
    )?)?;
    if let Some((width, name)) = row {
        let mut found = false;
        for grid in project.grids.iter_mut().filter(|g| g.width_name == width) {
            grid.row_function = Some(name.clone());
            found = true;
        }
        if !found {
            return Err("no grid for requested stride".into());
        }
    }
    let image = std::fs::read(
        args.next()
            .ok_or("expected PRG file or raw image with hex origin")?,
    )?;
    let (origin, bytes) = if let Some(hex) = args.next() {
        (
            u16::from_str_radix(hex.trim_start_matches("0x"), 16)?,
            &image[..],
        )
    } else if let [lo, hi, rest @ ..] = &image[..] {
        (u16::from_le_bytes([*lo, *hi]), rest)
    } else {
        return Err("missing PRG header".into());
    };
    if project.entries.is_empty() {
        eprintln!("No entry points set. Preserving the image as data.")
    }
    let a = project.analyze(origin, bytes)?;
    eprintln!("{} instructions, {} blocks", a.code.len(), a.blocks.len());
    for (addr, refs) in &a.refs {
        eprint!("${addr:04x} {}", a.names[addr]);
        for x in refs {
            eprint!("  {:?} @ ${:04x}", x.access, x.from)
        }
        eprintln!();
    }
    for note in a.review {
        eprintln!("Review {note}")
    }
    print!("{}", a.source);
    Ok(())
}
