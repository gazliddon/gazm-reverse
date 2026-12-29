from pathlib import Path
p=Path('src/project.rs')
s=p.read_text().replace('    pub comments:', '''    pub reads: BTreeMap<String,u16>,
    pub writes: BTreeMap<String,u16>,
    pub pointers: BTreeMap<String,Vec<u16>>,
    pub comments:''')
s=s.replace('        let mut comments =', '''        let mut io=BTreeMap::new();
        for (kind,map) in [("read",&self.reads),("write",&self.writes)]{
            for (k,&v) in map{
                if !k.starts_with(|c:char|c.is_ascii_alphabetic())||!k.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'_')||!used.insert(k.to_lowercase())||io.insert((kind,v),k).is_some(){
                    return Err(format!("Bad or duplicate {kind} symbol {k}"))
                }
            }
        }
        let mut vectors=BTreeSet::new();
        for r in &self.restart{
            if r.vector>56||r.vector%8!=0||!vectors.insert(r.vector)||r.dispatch.unwrap_or(false)==r.inline.is_some(){return Err("Specify one inline count or dispatch rule per RST vector".into())}
        }
        let mut comments =''')
s=s.replace('ins.flow.exit = Some("inline dispatch")','''ins.flow.exit = Some("inline dispatch");
                        if let Some(t)=self.tables.iter().find(|t|t.start as usize==end){
                            ins.flow.calls.extend((0..t.count).map(|i|words[&((end+2*i) as u16)] as u64));
                        }else{warnings.push(format!("Unresolved dispatch at {pc:04x}"))}''')
s=s.replace('        let mut src = String::new();','''        let mut sites=BTreeSet::new();
        for (name,pcs) in &self.pointers{
            let v=self.names.get(name).or_else(||self.ram.get(name)).or_else(||self.writes.get(name)).or_else(||self.reads.get(name)).ok_or_else(||format!("Unknown pointer {name}"))?;
            let literal=format!("${v:04x}");
            for pc in pcs{
                let i=code.get_mut(pc).ok_or_else(||format!("Missing pointer site {pc:04x}"))?;
                if !sites.insert(pc)||i.op!="ld"||!i.args.ends_with(&format!(",{literal}")){return Err(format!("Wrong immediate for {name} at {pc:04x}"))}
                i.args=i.args.replace(&literal,name);
            }
        }
        let mut src = String::new();''')
s=s.replace('for (k, v) in &self.ram {','for (k, v) in self.ram.iter().chain(&self.reads).chain(&self.writes) {')
s=s.replace('if let Some(name) = names.get(&v) {','''let access=i.flow.accesses.first().and_then(|x|io.get(&(x.kind,v)).copied());
                    if let Some(name) = access.or_else(||names.get(&v)) {''')
p.write_text(s)
