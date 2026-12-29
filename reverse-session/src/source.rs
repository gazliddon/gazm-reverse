//! Immutable, project-scoped snapshot. Clients reopen it after a build.
use super::*;
use reverse_6502::research::source::{m68k_access, Role, Symbol};
#[derive(Deserialize)]
pub struct Index {
    project: String,
    targets: Vec<Target>,
}
#[derive(Deserialize)]
struct Target {
    target: String,
    cpu: String,
    symbols: Vec<Symbol<Value>>,
    expansions: Vec<Value>,
    writes: Vec<Value>,
}
#[derive(Deserialize, JsonSchema)]
pub struct Lookup {
    pub term: String,
    pub target: Option<String>,
    pub offset: Option<usize>,
}
impl Index {
    pub fn open(path: &std::path::Path) -> Result<Self, String> {
        let bytes = fs::read(path).map_err(|e| e.to_string())?;
        serde_json::from_slice(&bytes).map_err(|e| e.to_string())
    }
    pub fn query(&self, q: &Lookup, image: Option<(&[u8], usize)>) -> Result<String, String> {
        let mut rows = vec![];
        for t in &self.targets {
            if q.target.as_ref().is_some_and(|k| k != &t.target) {
                continue;
            }
            for s in t.symbols.iter().filter(|s| s.matches(&q.term)) {
                let loc = &s.origin["source"];
                let mut writes = vec![];
                let mut access = None;
                if s.role == Role::Reference && loc.get("file").is_some() {
                    for w in &t.writes {
                        let p = &w["origin"]["source"];
                        if p["file"] != loc["file"] || p["line"] != loc["line"] {
                            continue;
                        }
                        if let Some(i) = s.expansion {
                            if !w["macros"]
                                .as_array()
                                .is_some_and(|ids| ids.contains(&json!(i)))
                            {
                                continue;
                            }
                        }
                        writes.push(w);
                    }
                    if t.cpu == "Cpu68000" && writes.len() == 1 && writes[0]["instruction"] == true
                    {
                        if let (Some((b, base)), Some(v)) =
                            (image, s.value.and_then(|v| u32::try_from(v).ok()))
                        {
                            let r = &writes[0]["physical"];
                            let off =
                                |k: &str| usize::try_from(r[k].as_u64()?).ok()?.checked_sub(base);
                            if let (Some(a), Some(z)) = (off("start"), off("end")) {
                                access = b.get(a..z).map(|bytes| m68k_access(bytes, v));
                            }
                        }
                    }
                }
                rows.push(json!({"target":t.target,"cpu":t.cpu,"symbol":s,"expansion":s.expansion.and_then(|i|t.expansions.get(i)),"line_writes":writes,"access":access}));
            }
        }
        let total = rows.len();
        Ok(json!({"project":self.project,"total":total,"sites":rows.into_iter().skip(q.offset.unwrap_or(0)).take(96).collect::<Vec<_>>()}).to_string())
    }
}
impl Workbench {
    pub fn source_sites(&self, q: Lookup) -> Result<String, String> {
        Index::open(&self.folder.join("source-index.json"))?.query(&q, None)
    }
}
