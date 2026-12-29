use crate::{Decoded, Decoder};
use reverse_core::Graph;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Write;
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Project {
    pub auto_locals: bool,
    pub constants: Vec<Constant>,
    pub locals: BTreeMap<String, String>,
    pub ram_docs: BTreeMap<String, String>,
    pub reserve: BTreeMap<String, usize>,
    pub inline_calls: Vec<crate::style::InlineCall>,
    pub entries: Vec<u16>,
    pub names: BTreeMap<String, u16>,
    pub ram: BTreeMap<String, u16>,
    pub reads: BTreeMap<String, u16>,
    pub port_writes: BTreeMap<String, u16>,
    pub hardware_notes: BTreeMap<String, String>,
    pub writes: BTreeMap<String, u16>,
    pub pointers: BTreeMap<String, Vec<u16>>,
    pub comments: BTreeMap<String, String>,
    pub restart: Vec<Restart>,
    pub tables: Vec<Table>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Constant {
    pub doc: Option<String>,
    pub name: String,
    pub value: u16,
    pub sites: Vec<u16>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Restart {
    pub vector: u16,
    pub inline: Option<usize>,
    pub dispatch: Option<bool>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Table {
    pub start: u16,
    pub count: usize,
}
pub struct Analysis {
    pub graph: Graph,
    pub source: String,
    pub names: BTreeMap<u16, String>,
    pub warnings: Vec<String>,
    pub code_bytes: usize,
}
impl Project {
    pub fn analyze(&self, image: &[u8]) -> Result<Analysis, String> {
        if image.is_empty() || image.len() > 65536 {
            return Err("Expected a zero-based image of 1 to 65536 bytes".into());
        }
        let mut queue: VecDeque<_> = self.entries.iter().copied().collect();
        let mut names = BTreeMap::new();
        let mut used = BTreeSet::new();
        for (k, &v) in self.names.iter().chain(&self.ram) {
            if k.is_empty()
                || !k.starts_with(|c: char| c.is_ascii_alphabetic())
                || !k.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                || !used.insert(k.to_lowercase())
                || names.insert(v, k.clone()).is_some()
            {
                return Err(format!("Bad or duplicate symbol {k}"));
            }
        }
        let mut io = BTreeMap::new();
        for (kind, map) in [
            ("read", &self.reads),
            ("write", &self.writes),
            ("out", &self.port_writes),
        ] {
            for (k, &v) in map {
                if !k.starts_with(|c: char| c.is_ascii_alphabetic())
                    || !k.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                    || !used.insert(k.to_lowercase())
                    || io.insert((kind, v), k).is_some()
                {
                    return Err(format!("Bad or duplicate {kind} symbol {k}"));
                }
            }
        }
        let mut vectors = BTreeSet::new();
        for r in &self.restart {
            if r.vector > 56
                || r.vector % 8 != 0
                || !vectors.insert(r.vector)
                || r.dispatch.unwrap_or(false) == r.inline.is_some()
            {
                return Err("Specify one inline count or dispatch rule per RST vector".into());
            }
        }
        let mut comments = BTreeMap::new();
        for (k, v) in &self.comments {
            let pc = u16::from_str_radix(k, 16).map_err(|e| e.to_string())?;
            comments.insert(pc, v);
        }
        let mut data = BTreeSet::new();
        let mut words = BTreeMap::new();
        let mut calls = BTreeSet::new();
        let mut labels = BTreeSet::new();
        for t in &self.tables {
            let start = t.start as usize;
            if start >= image.len() || t.count == 0 || t.count > (image.len() - start) / 2 {
                return Err(format!("Invalid table at {start:04x}"));
            }
            for i in 0..t.count {
                let at = start + 2 * i;
                if !data.insert(at as u16) || !data.insert(at as u16 + 1) {
                    return Err("Overlapping tables".into());
                }
                let v = u16::from_le_bytes([image[at], image[at + 1]]);
                words.insert(at as u16, v);
                calls.insert(v);
                queue.push_back(v);
            }
        }
        let d = Decoder::default();
        let mut code: BTreeMap<u16, Decoded> = BTreeMap::new();
        let mut occupied = BTreeSet::new();
        let mut warnings = Vec::new();
        let mut visited = BTreeSet::new();
        let mut inline = BTreeMap::new();
        while let Some(pc) = queue.pop_front() {
            if !visited.insert(pc) {
                continue;
            }
            let at = pc as usize;
            if at >= image.len() {
                warnings.push(format!("Outside image {pc:04x}"));
                continue;
            }
            let Some(mut ins) = d.decode(pc, &image[at..]) else {
                warnings.push(format!("Unknown opcode at {pc:04x}"));
                continue;
            };
            let end = at + ins.len;
            if (at..end).any(|i| data.contains(&(i as u16)) || occupied.contains(&(i as u16))) {
                warnings.push(format!("Overlap at {pc:04x}"));
                continue;
            }
            occupied.extend((at..end).map(|v| v as u16));
            let macro_form = self.inline_calls.iter().find(|m| m.matches(&ins));
            if let Some(m) = macro_form {
                if (ins.op == "rst") != vectors.contains(&m.target) {
                    return Err(format!("Wrong inline opcode at {pc:04x}"));
                }
            }
            if ins.op == "call" && macro_form.is_some() || ins.op == "rst" {
                let rule = self
                    .restart
                    .iter()
                    .find(|r| Some(r.vector) == ins.target && ins.op == "rst");
                if rule.is_some() || macro_form.is_some() {
                    ins.flow.successors.clear();
                    if rule.and_then(|r| r.dispatch).unwrap_or(false) {
                        ins.flow.exit = Some("inline dispatch");
                        if let Some(t) = self.tables.iter().find(|t| t.start as usize == end) {
                            ins.flow.calls.extend(
                                (0..t.count).map(|i| words[&((end + 2 * i) as u16)] as u64),
                            );
                        } else {
                            warnings.push(format!("Unresolved dispatch at {pc:04x}"))
                        }
                    } else {
                        let count = rule
                            .and_then(|r| r.inline)
                            .or_else(|| macro_form.map(|m| m.size()))
                            .unwrap_or(0);
                        if count > image.len() - end {
                            return Err(format!("Truncated restart at {pc:04x}"));
                        }
                        if count > 0 {
                            for i in end..end + count {
                                if occupied.contains(&(i as u16)) || !data.insert(i as u16) {
                                    return Err(format!("Conflicting inline bytes at {pc:04x}"));
                                }
                            }
                            inline.insert(end as u16, count);
                        }
                        ins.flow.successors.push((end + count) as u64);
                    }
                }
            }
            if let Some(v) = ins.target {
                labels.insert(v);
            }
            for &v in &ins.flow.calls {
                calls.insert(v as u16);
            }
            for &v in ins.flow.calls.iter().chain(&ins.flow.successors) {
                if v < image.len() as u64 {
                    queue.push_back(v as u16)
                }
            }
            code.insert(pc, ins);
        }
        for &v in calls.iter().chain(&labels).chain(&self.entries) {
            if code.contains_key(&v) {
                names.entry(v).or_insert_with(|| {
                    format!("{}_{v:04x}", if calls.contains(&v) { "sub" } else { "loc" })
                });
            }
        }
        let mut sites = BTreeSet::new();
        for (name, pcs) in &self.pointers {
            let v = self
                .names
                .get(name)
                .or_else(|| self.ram.get(name))
                .or_else(|| self.writes.get(name))
                .or_else(|| self.reads.get(name))
                .ok_or_else(|| format!("Unknown pointer {name}"))?;
            let literal = format!("${v:04x}");
            for pc in pcs {
                let i = code
                    .get_mut(pc)
                    .ok_or_else(|| format!("Missing pointer site {pc:04x}"))?;
                if !sites.insert(pc) || i.op != "ld" || !i.args.ends_with(&format!(",{literal}")) {
                    return Err(format!("Wrong immediate for {name} at {pc:04x}"));
                }
                i.args = i.args.replace(&literal, name);
            }
        }
        let mut src = self.preamble(&names, &words, &mut used)?;
        // Only the reviewed final immediate is symbolic. Keep identical
        // literals elsewhere and all branch targets and memory uses intact.
        for c in &self.constants {
            let name = &c.name;
            if !name.starts_with(|ch: char| ch.is_ascii_alphabetic())
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                || !used.insert(name.to_lowercase())
                || c.sites.is_empty()
            {
                return Err(format!("Invalid or duplicate constant {name}"));
            }
            for pc in &c.sites {
                let i = code
                    .get_mut(pc)
                    .ok_or_else(|| format!("Missing constant site {pc:04x}"))?;
                let arg = i.args.rsplit(',').next().unwrap_or_default();
                if !sites.insert(pc)
                    || i.target.is_some()
                    || i.address.is_some()
                    || !arg.starts_with('$')
                    || !matches!(arg.len(), 3 | 5)
                    || u16::from_str_radix(&arg[1..], 16).ok() != Some(c.value)
                {
                    return Err(format!("Wrong immediate for {name} at {pc:04x}"));
                }
                i.args.truncate(i.args.len() - arg.len());
                i.args.push_str(name);
            }
            if let Some(doc) = &c.doc {
                if doc.trim().is_empty() {
                    return Err(format!("Missing documentation for {name}"));
                }
                for line in doc.lines() {
                    writeln!(src, ";;; {line}").unwrap();
                }
            }
            writeln!(src, "{name:<28} equ ${:02x}", c.value).unwrap();
        }
        writeln!(src, "\n    org $0000").unwrap();
        let listing = self.scope_labels(&code, &mut names)?;
        // Only direct memory operands imply a reference into a reservation.
        let regions: BTreeMap<_, _> = self
            .reserve
            .iter()
            .map(|(key, len)| (self.ram[key], (key, *len)))
            .collect();
        let mut pos = 0;
        let mut graph = Graph::new();
        let mut emitted = BTreeSet::new();
        while pos < image.len() {
            let pc = pos as u16;
            emitted.insert(pc);
            if let Some(note) = comments.get(&pc) {
                src.push('\n');
                for line in note.lines() {
                    let prefix = if listing.get(&pc).is_some_and(|n| !n.starts_with('!')) {
                        ";;;"
                    } else {
                        "    ;"
                    };
                    writeln!(src, "{prefix} {line}").unwrap()
                }
            }
            if let Some(name) = listing.get(&pc) {
                if !name.starts_with('!') && !comments.contains_key(&pc) {
                    src.push('\n');
                }
                writeln!(src, "{name}:").unwrap()
            }
            if let Some(i) = code.remove(&pc) {
                if let Some(m) = self.inline_calls.iter().find(|m| m.matches(&i)) {
                    let start = pos + i.len;
                    let end = start + m.size();
                    let args = image.get(start..end).ok_or("Truncated inline arguments")?;
                    writeln!(src, "    {}", m.render(args, &words, &listing, self)?).unwrap();
                    graph.insert(pc as u64, i.flow);
                    pos = end;
                    continue;
                }
                let mut args = i.args;
                if i.op == "out" {
                    if let Some(port) = args
                        .strip_prefix("($")
                        .and_then(|s| s.strip_suffix("),a"))
                        .and_then(|s| u8::from_str_radix(s, 16).ok())
                    {
                        if let Some(name) = io.get(&("out", u16::from(port))) {
                            args = format!("({name}),a");
                        }
                    }
                }
                if let Some(v) = i.address.or(i.target) {
                    let access = i
                        .flow
                        .accesses
                        .first()
                        .and_then(|x| io.get(&(x.kind, v)).copied());
                    if let Some(name) = access.or_else(|| listing.get(&v)) {
                        if i.op == "rst" {
                            // Gazm needs the vector at parse time.
                            args.push_str(&format!(" ; {name}"));
                        } else {
                            args = args.replace(&format!("${v:04x}"), name);
                        }
                    } else if i.address.is_some() && !i.flow.accesses.is_empty() {
                        if let Some((&base, (key, len))) = regions.range(..=v).next_back() {
                            let offset = usize::from(v - base);
                            if offset < *len {
                                args = args
                                    .replace(&format!("${v:04x}"), &format!("{key} + {offset}"));
                            }
                        }
                    }
                }
                writeln!(
                    src,
                    "    {}{}",
                    i.op,
                    if args.is_empty() {
                        String::new()
                    } else {
                        format!(" {args}")
                    }
                )
                .unwrap();
                graph.insert(pc as u64, i.flow);
                pos += i.len;
            } else if let Some(v) = words.get(&pc) {
                writeln!(
                    src,
                    "    dw {}",
                    listing
                        .get(v)
                        .cloned()
                        .unwrap_or_else(|| format!("${v:04x}"))
                )
                .unwrap();
                pos += 2;
            } else {
                let mut end = pos + 1;
                if let Some(size) = inline.get(&pc) {
                    end = pos + size
                } else {
                    while end < image.len() && end - pos < 16 {
                        let a = end as u16;
                        if code.contains_key(&a)
                            || names.contains_key(&a)
                            || comments.contains_key(&a)
                            || words.contains_key(&a)
                            || inline.contains_key(&a)
                        {
                            break;
                        }
                        end += 1;
                    }
                }
                writeln!(
                    src,
                    "    db {}",
                    image[pos..end]
                        .iter()
                        .map(|b| format!("${b:02x}"))
                        .collect::<Vec<_>>()
                        .join(",")
                )
                .unwrap();
                pos = end;
            }
        }
        for v in self.names.values().chain(comments.keys()) {
            if !emitted.contains(v) {
                return Err(format!("No source boundary at {v:04x}"));
            }
        }
        if self.ram.values().any(|v| (*v as usize) < image.len()) {
            return Err("External symbol overlaps image".into());
        }
        Ok(Analysis {
            graph,
            source: src,
            names,
            warnings,
            code_bytes: occupied.len(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn analyze(toml: &str, b: &[u8]) -> Result<Analysis, String> {
        toml::from_str::<Project>(toml).unwrap().analyze(b)
    }
    #[test]
    fn inline_dispatch_has_no_false_fallthrough() {
        let a = analyze(
            "entries=[0]\nrestart=[{vector=0,dispatch=true}]\ntables=[{start=1,count=1}]",
            &[0xc7, 3, 0, 0xc9],
        )
        .unwrap();
        assert_eq!(a.graph[&0].calls, [0, 3]);
        assert!(a.graph[&0].successors.is_empty());
        assert_eq!(a.code_bytes, 2);
        assert!(a.source.contains("dw sub_0003"));
    }
    #[test]
    fn skip_inline_and_reject_truncation() {
        let spec = "entries=[0]\nrestart=[{vector=0,inline=2}]";
        let a = analyze(spec, &[0xc7, 0xff, 0xff, 0xc9]).unwrap();
        assert_eq!(a.graph[&0].successors, [3]);
        assert_eq!(a.code_bytes, 2);
        assert!(analyze(spec, &[0xc7, 0]).is_err());
    }
    #[test]
    fn distinguishes_read_write_and_pointer() {
        let spec =
            "entries=[0]\n[reads]\nbuttons=20480\n[writes]\nlatch=20480\n[pointers]\nlatch=[6]";
        let a = analyze(spec, &[0x3a, 0, 80, 0x32, 0, 80, 0x21, 0, 80, 0xc9]).unwrap();
        assert!(a
            .source
            .contains("ld a,(buttons)\n    ld (latch),a\n    ld hl,latch"));
        assert!(analyze(spec, &[0xc9]).is_err());
    }

    #[test]
    fn reviewed_immediates_are_site_specific() {
        let bytes = [0xdd, 0x36, 1, 0x50, 0x3e, 0x50, 0xe6, 0x50, 0xc3, 0, 0];
        let spec = "entries=[0]\n[[constants]]\nname='CHAR_P'\nvalue=80\nsites=[0,6]";
        let a = analyze(spec, &bytes).unwrap();
        assert!(a
            .source
            .contains("ld (ix+1),CHAR_P\n    ld a,$50\n    and CHAR_P"));
        for bad in ["[0,0]", "[3]", "[8]", "[]"] {
            assert!(analyze(&spec.replace("[0,6]", bad), &bytes).is_err());
        }
        assert!(analyze(&spec.replace("value=80", "value=81"), &bytes).is_err());
        assert!(analyze(
            &spec.replace("value=80", "value=0").replace("[0,6]", "[8]"),
            &bytes
        )
        .is_err());
    }

    #[test]
    fn separates_port_and_memory() {
        let a = analyze(
            "entries=[0]\n[port_writes]\nVECTOR=0\n[writes]\nLATCH=0",
            &[0xd3, 0, 0x32, 0, 0, 0xc9],
        )
        .unwrap();
        assert!(a.source.contains("out (VECTOR),a\n    ld (LATCH),a"));
    }
    #[test]
    fn local_loops_keep_cross_scope_targets_global() {
        let b = &[0, 0, 0x10, 0xfd, 0xc9];
        let a = analyze("entries=[0]\nauto_locals=true", b).unwrap();
        assert!(a.source.contains("!loop_0001:"));
        let a = analyze("entries=[0,2]\nauto_locals=true", b).unwrap();
        assert!(!a.source.contains("!loop_0001:"));
    }
    #[test]
    fn call_skips_inline_word() {
        let spec="entries=[0]\ninline_calls=[{name='fill',target=6,params=['destination'],word=0}]\n[names]\ncallee=6";
        let a = analyze(spec, &[0xcd, 6, 0, 0x34, 0x12, 0xc9, 0xc9]).unwrap();
        assert_eq!(a.graph[&0].successors, [5]);
        assert_eq!(a.code_bytes, 5);
        assert!(a.source.contains("fill($1234)"));
        assert!(analyze(spec, &[0xcd, 6, 0, 0x34]).is_err());
    }

    #[test]
    fn interior_addresses_only_symbolise_direct_memory() {
        let a = analyze(
            "entries=[0]\n[ram]\npixel=16384\n[reserve]\npixel=2",
            &[0x3a, 1, 64, 0x32, 2, 64, 0x21, 1, 64, 0xc9],
        )
        .unwrap();
        assert!(a
            .source
            .contains("ld a,(pixel + 1)\n    ld ($4002),a\n    ld hl,$4001"));
    }

    #[test]
    fn help_attaches_to_ram_and_global_definitions_only() {
        let spec = r#"entries=[0]
[names]
start=0
[comments]
"0000"="Start here"
"0001"="Inline only"
[ram]
pixel=16384
[reserve]
pixel=2
[ram_docs]
pixel="Y byte\nX byte""#;
        let a = analyze(spec, &[0, 0xc9]).unwrap();
        assert!(a.source.contains(";;; Y byte\n;;; X byte\npixel:"));
        assert!(a.source.contains(";;; Start here\nstart:"));
        assert!(a.source.contains("\n    ; Inline only\n"));
        assert!(analyze(
            &spec.replace("[ram_docs]\npixel", "[ram_docs]\nmissing"),
            &[0xc9]
        )
        .is_err());
    }
}
