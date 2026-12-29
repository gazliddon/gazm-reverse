//! Optional source presentation, independent of board addresses and task IDs.
use crate::{project::Project, Decoded};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InlineCall {
    pub name: String,
    pub target: u16,
    pub params: Vec<String>,
    pub word: Option<usize>,
    pub selector: Option<usize>,
    pub table: Option<u16>,
    pub prefix: Option<String>,
}
fn valid(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic())
        && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
impl InlineCall {
    pub fn size(&self) -> usize {
        self.params.len() + usize::from(self.word.is_some())
    }
    pub fn matches(&self, i: &Decoded) -> bool {
        i.target == Some(self.target) && (i.op == "rst" || i.op == "call" && !i.args.contains(','))
    }
    fn constant(&self, handler: &str) -> String {
        format!(
            "{}_{}",
            self.prefix.as_deref().unwrap_or(&self.name),
            handler
        )
        .to_ascii_uppercase()
    }
    pub fn render(
        &self,
        data: &[u8],
        words: &BTreeMap<u16, u16>,
        names: &BTreeMap<u16, String>,
        project: &Project,
    ) -> Result<String, String> {
        let mut args = Vec::new();
        let mut offset = 0;
        for j in 0..self.params.len() {
            let value = data[offset];
            let arg = if Some(j) == self.word {
                offset += 1;
                let word = u16::from_le_bytes([value, data[offset]]);
                format!("${word:04x}")
            } else if Some(j) == self.selector {
                let t = project
                    .tables
                    .iter()
                    .find(|t| Some(t.start) == self.table)
                    .ok_or("Unknown selector table")?;
                if value as usize >= t.count {
                    return Err(format!("{} index {value} outside table", self.name));
                }
                let handler = words[&(t.start + 2 * value as u16)];
                self.constant(&names[&handler])
            } else {
                format!("${value:02x}")
            };
            args.push(arg);
            offset += 1;
        }
        Ok(format!("{}({})", self.name, args.join(", ")))
    }
}

impl Project {
    pub(crate) fn preamble(
        &self,
        names: &BTreeMap<u16, String>,
        words: &BTreeMap<u16, u16>,
        used: &mut BTreeSet<String>,
    ) -> Result<String, String> {
        let mut src = String::new();
        for (key, doc) in &self.ram_docs {
            if !self.reserve.contains_key(key) || doc.trim().is_empty() {
                return Err(format!(
                    "Expected a reserved RAM label and nonempty documentation for {key}"
                ));
            }
        }
        let mut regions = BTreeMap::new();
        for (key, &len) in &self.reserve {
            let base = *self
                .ram
                .get(key)
                .ok_or_else(|| format!("Unknown RAM region {key}"))?
                as usize;
            if len == 0
                || len > 65536 - base
                || self
                    .ram
                    .values()
                    .any(|&v| (base + 1..base + len).contains(&(v as usize)))
            {
                return Err(format!("Bad size or overlapping RAM region {key}"));
            }
            regions.insert(base, (key, len));
        }
        let mut next = None;
        for (base, (key, len)) in regions {
            if next != Some(base) {
                writeln!(src, "\n    org ${base:04x}").unwrap()
            }
            if let Some(doc) = self.ram_docs.get(key) {
                for line in doc.lines() {
                    writeln!(src, ";;; {line}").unwrap();
                }
            }
            writeln!(src, "{:<28} defs {len}", format!("{key}:")).unwrap();
            next = Some(base + len);
        }
        for (title, map) in [
            ("Address constants", &self.ram),
            ("Hardware reads", &self.reads),
            ("Hardware writes", &self.writes),
            ("I/O port writes", &self.port_writes),
        ] {
            let mut list: Vec<_> = map
                .iter()
                .filter(|(k, _)| !self.reserve.contains_key(*k))
                .collect();
            list.sort_by_key(|(_, v)| **v);
            if !list.is_empty() {
                writeln!(src, "\n; {title}").unwrap()
            }
            for (k, v) in list {
                if let Some(note) = self.hardware_notes.get(k) {
                    for line in note.lines() {
                        writeln!(src, ";;; {line}").unwrap();
                    }
                }
                writeln!(src, "{k:<28} equ ${v:04x}").unwrap()
            }
        }
        let mut targets = BTreeSet::new();
        for m in &self.inline_calls {
            let mut params = BTreeSet::new();
            if !valid(&m.name)
                || !used.insert(m.name.to_lowercase())
                || !targets.insert(m.target)
                || m.params.is_empty()
                || m.params
                    .iter()
                    .any(|p| !valid(p) || !params.insert(p.to_lowercase()))
                || m.word.is_some_and(|j| j >= m.params.len())
                || m.selector
                    .is_some_and(|j| j >= m.params.len() || Some(j) == m.word)
                || m.table.is_some() != m.selector.is_some()
                || m.prefix.as_ref().is_some_and(|v| !valid(v))
            {
                return Err(format!("Invalid inline call definition {}", m.name));
            }
            if let Some(base) = m.table {
                let t = self
                    .tables
                    .iter()
                    .find(|t| t.start == base)
                    .ok_or("Missing handler table")?;
                if t.count > 256 {
                    return Err("Selector needs more than one byte".into());
                }
                writeln!(src, "\n; {} indices in table order at ${base:04x}", m.name).unwrap();
                for j in 0..t.count {
                    let addr = words[&(base + 2 * j as u16)];
                    let name = m.constant(names.get(&addr).ok_or("Missing handler name")?);
                    if !used.insert(name.to_lowercase()) {
                        return Err(format!("Duplicate selector {name}"));
                    }
                    writeln!(src, "{name:<36} equ ${j:02x}").unwrap();
                }
            }
            writeln!(src, "\nmacro {}({}) {{", m.name, m.params.join(", ")).unwrap();
            if let Some(r) = self.restart.iter().find(|r| r.vector == m.target) {
                if r.inline != Some(m.size()) {
                    return Err(format!("{} size differs from RST rule", m.name));
                }
                writeln!(src, "    rst ${:02x}", m.target).unwrap()
            } else {
                writeln!(
                    src,
                    "    call {}",
                    names.get(&m.target).ok_or("Missing callee name")?
                )
                .unwrap()
            }
            for (j, param) in m.params.iter().enumerate() {
                writeln!(
                    src,
                    "    {} {param}",
                    if Some(j) == m.word { "dw" } else { "db" }
                )
                .unwrap()
            }
            src.push_str("}\n");
        }
        Ok(src)
    }

    // A promoted global definition can split another branch's local scope.
    pub(crate) fn scope_labels(
        &self,
        code: &BTreeMap<u16, Decoded>,
        names: &mut BTreeMap<u16, String>,
    ) -> Result<BTreeMap<u16, String>, String> {
        let mut listing = names.clone();
        if !self.auto_locals {
            return Ok(listing);
        }
        let mut globals = BTreeSet::new();
        let mut refs: BTreeMap<u16, Vec<u16>> = BTreeMap::new();
        let explicit: BTreeSet<_> = self
            .names
            .values()
            .copied()
            .chain(self.entries.iter().copied())
            .collect();
        for (&pc, name) in names.iter() {
            if explicit.contains(&pc) || name != &format!("loc_{pc:04x}") {
                globals.insert(pc);
            } else {
                refs.insert(pc, vec![]);
            }
        }
        for (&pc, i) in code {
            for dest in [i.target, i.address].into_iter().flatten() {
                if let Some(v) = refs.get_mut(&dest) {
                    v.push(pc)
                }
            }
        }
        loop {
            let count = globals.len();
            for (&pc, from) in &refs {
                let owner = globals.range(..=pc).next_back();
                if owner.is_none()
                    || from
                        .iter()
                        .any(|v| globals.range(..=*v).next_back() != owner)
                {
                    globals.insert(pc);
                }
            }
            if globals.len() == count {
                break;
            }
        }
        let mut custom = BTreeSet::new();
        let mut seen = BTreeSet::new();
        for (&pc, from) in &refs {
            if globals.contains(&pc) {
                continue;
            }
            let owner = *globals.range(..=pc).next_back().unwrap();
            let key = format!("{pc:04x}");
            let kind = if from.iter().any(|v| *v >= pc) {
                "loop"
            } else if code[&pc].op == "ret" {
                "return"
            } else {
                "skip"
            };
            let label = if let Some(l) = self.locals.get(&key) {
                custom.insert(key);
                l.clone()
            } else {
                format!("{kind}_{pc:04x}")
            };
            if !valid(&label) || !seen.insert((owner, label.to_lowercase())) {
                return Err(format!("Invalid local {label}"));
            }
            listing.insert(pc, format!("!{label}"));
            names.insert(pc, format!("{}.{label}", names[&owner]));
        }
        if let Some(k) = self.locals.keys().find(|k| !custom.contains(*k)) {
            return Err(format!("No local branch scope at {k}"));
        }
        Ok(listing)
    }
}
