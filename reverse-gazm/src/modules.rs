//! Split a rendered listing at reviewed global labels. Keep the exact input
//! text so post-processing (such as character encoding) is preserved.
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
};

fn valid(name: &str) -> bool {
    matches!(
        name.as_bytes().first(),
        Some(b'a'..=b'z' | b'A'..=b'Z' | b'_')
    ) && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

pub fn split<'a>(layout: &str, source: &'a str) -> Result<Vec<(String, &'a str)>, String> {
    let mut config: toml::Table = toml::from_str(layout).map_err(|e| e.to_string())?;
    let first = config
        .remove("preamble")
        .and_then(|v| v.as_str().map(String::from))
        .ok_or("Missing preamble")?;
    let modules: Vec<(String, String)> = config
        .remove("modules")
        .ok_or("Missing modules")?
        .try_into()
        .map_err(|e: toml::de::Error| e.to_string())?;
    if !config.is_empty() || modules.is_empty() {
        return Err("Expected preamble and nonempty modules only".into());
    }
    let mut labels = HashMap::new();
    let (mut offset, mut header) = (0, 0);
    for line in source.split_inclusive('\n') {
        let text = line.trim();
        offset += line.len();
        if text.is_empty() || text.starts_with(';') {
            continue;
        }
        let mut tokens = text.split_whitespace();
        let equate = tokens
            .next()
            .filter(|_| tokens.next().is_some_and(|s| s.eq_ignore_ascii_case("equ")));
        if let Some(label) = text.strip_suffix(':').or(equate).filter(|l| valid(l)) {
            if labels.insert(label, header).is_some() {
                return Err(format!("Duplicate global label {label}"));
            }
        }
        header = offset;
    }
    let mut seen = HashSet::new();
    let mut parts = vec![];
    let mut current = first;
    let mut start = 0;
    for (file, label) in modules {
        let end = *labels
            .get(label.as_str())
            .ok_or_else(|| format!("Missing global label {label}"))?;
        if end <= start {
            return Err(format!("Empty or out-of-order module before {label}"));
        }
        parts.push((current, &source[start..end]));
        current = file;
        start = end;
    }
    parts.push((current, &source[start..]));
    for (file, _) in &parts {
        if !valid(file) || !seen.insert(file.to_ascii_lowercase()) {
            return Err(format!("Unsafe or duplicate module name {file}"));
        }
    }
    Ok(parts)
}

/// Create a fresh output directory. Never overwrite hand-edited files.
pub fn generate(layout: &str, source: &str, dir: &Path) -> Result<String, String> {
    let folder = dir
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| valid(s))
        .ok_or("Invalid source folder name")?;
    let parts = split(layout, source)?;
    let mut index = String::from("; Generated from the module layout. Include in image order.\n");
    fs::create_dir(dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    for (name, text) in parts {
        fs::write(dir.join(format!("{name}.gazm")), text).map_err(|e| e.to_string())?;
        index.push_str(&format!("    include \"{folder}/{name}.gazm\"\n"));
    }
    Ok(index)
}

#[cfg(test)]
mod tests {
    use super::*;
    const SOURCE:&str="base equ $40\n    org $1000\n\n; Routine\nfirst:\n!again:\n    bne !again\n    ; Data\nnext:\n    fcc \"TEST\"\n";
    const PLAN: &str = "preamble='symbols'\nmodules=[['code','first'],['data','next']]";
    #[test]
    fn preserves_headers_locals_and_postprocessed_text() {
        let parts = split(PLAN, SOURCE).unwrap();
        assert_eq!(parts[1].1, "\n; Routine\nfirst:\n!again:\n    bne !again\n");
        assert!(parts[2].1.starts_with("    ; Data"));
        assert_eq!(parts.iter().map(|p| p.1).collect::<String>(), SOURCE);
    }
    #[test]
    fn rejects_invalid_boundaries_and_collisions() {
        for bad in [
            "['x','next'],['y','first']",
            "['x','first'],['X','next']",
            "['../x','next']",
            "['code','!again']",
            "['code','unknown']",
            "['code','first'],['data','first']",
        ] {
            assert!(split(&format!("preamble='head'\nmodules=[{bad}]"), SOURCE).is_err());
        }
    }
    #[test]
    fn refuses_existing_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("src");
        let index = generate(PLAN, SOURCE, &dir).unwrap();
        assert!(index.contains("include \"src/code.gazm\""));
        assert!(generate(PLAN, SOURCE, &dir).is_err());
    }

    #[test]
    fn splits_at_equates() {
        let s = "    org $4000\nram: defs 1\n\n; Hardware\nPORT equ $5000\n\n; Tasks\nTASK equ 0\n";
        let parts = split(
            "preamble='ram'\nmodules=[['board','PORT'],['tasks','TASK']]",
            s,
        )
        .unwrap();
        assert_eq!(parts[1].1, "\n; Hardware\nPORT equ $5000\n");
    }
}
