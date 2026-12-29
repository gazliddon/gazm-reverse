//! Decode canonical Z80 instructions using the same forms as Gazm.
use emuz80::isa::Dbase;
use reverse_core::{Instruction, Use};
use std::collections::HashMap;
pub mod project;
pub struct Decoder {
    forms: HashMap<usize, Form>,
}
struct Form {
    op: String,
    args: String,
    len: usize,
    offset: usize,
}
#[derive(Debug)]
pub struct Decoded {
    pub len: usize,
    pub op: String,
    pub args: String,
    pub target: Option<u16>,
    pub address: Option<u16>,
    pub flow: Instruction,
}
impl Default for Decoder {
    fn default() -> Self {
        let mut forms = HashMap::new();
        for row in Dbase::new().instructions() {
            let op = row.action.to_lowercase();
            if matches!(
                op.as_str(),
                "in0"
                    | "out0"
                    | "tst"
                    | "tstio"
                    | "slp"
                    | "mlt"
                    | "otim"
                    | "otimr"
                    | "otdm"
                    | "otdmr"
            ) || matches!(row.opcode, 0xed63 | 0xed6b)
            {
                continue;
            }
            let index = match row.opcode >> 8 {
                0xdd => "IX",
                0xfd => "IY",
                _ => "",
            };
            'expand: for byte in 0..256usize {
                let mut args = row.template.clone();
                let mut code = row.opcode;
                let mut high_low = false;
                for (field, &shift) in &row.bit_fields {
                    let v = (byte >> shift) & if field == "dd" { 3 } else { 7 };
                    code |= v << shift;
                    let val = match field.as_str() {
                        "dd" => {
                            if v == 2 && !index.is_empty() {
                                index.to_owned()
                            } else {
                                ["BC", "DE", "HL", "SP"][v].to_owned()
                            }
                        }
                        "p" => format!("${:02x}", v * 8),
                        "b" => v.to_string(),
                        _ => {
                            if v == 6 {
                                continue 'expand;
                            }
                            if !index.is_empty() && !args.contains('(') && matches!(v, 4 | 5) {
                                high_low = true;
                                format!("{}{}", index, if v == 4 { "H" } else { "L" })
                            } else {
                                ["B", "C", "D", "E", "H", "L", "", "A"][v].to_owned()
                            }
                        }
                    };
                    args = args.replace(field, &val);
                }
                if code & 255 != byte {
                    continue;
                }
                if !index.is_empty()
                    && row.template.contains('r')
                    && !args.contains('(')
                    && !high_low
                {
                    continue;
                }
                forms.entry(code).or_insert_with(|| Form {
                    op: op.clone(),
                    args,
                    len: row.size,
                    offset: row.operand_offset,
                });
            }
        }
        Self { forms }
    }
}
impl Decoder {
    pub fn decode(&self, pc: u16, b: &[u8]) -> Option<Decoded> {
        let first = *b.first()? as usize;
        let key = match first {
            0xdd | 0xfd if *b.get(1)? == 0xcb => (first << 16) | 0xcb00 | *b.get(3)? as usize,
            0xdd | 0xfd | 0xcb | 0xed => (first << 8) | *b.get(1)? as usize,
            _ => first,
        };
        let f = self.forms.get(&key)?;
        let b = b.get(..f.len)?;
        let mut args = f.args.clone();
        let mut pos = f.offset;
        let mut flow = Instruction::default();
        let mut target = None;
        let mut address = None;
        let next = pc.wrapping_add(f.len as u16);
        if args.contains("+d") {
            args = args.replace("+d", &format!("{:+}", *b.get(pos)? as i8));
            pos += 1;
        }
        if args.contains("nn") {
            let v = u16::from_le_bytes([*b.get(pos)?, *b.get(pos + 1)?]);
            if matches!(f.op.as_str(), "call" | "jp") {
                target = Some(v)
            } else if args.contains("(nn)") {
                address = Some(v);
                flow.accesses.push(Use {
                    base: v.into(),
                    kind: if args.starts_with('(') {
                        "write"
                    } else {
                        "read"
                    },
                    indexed: false,
                });
            }
            args = args.replace("nn", &format!("${v:04x}"));
        } else if args.contains('n') {
            args = args.replace('n', &format!("${:02x}", *b.get(pos)?));
        } else if args.contains('d') {
            let v = next.wrapping_add_signed(*b.get(pos)? as i8 as i16);
            args = args.replace('d', &format!("${v:04x}"));
            target = Some(v)
        }
        let mut fall = true;
        match f.op.as_str() {
            "jp" | "jr" | "djnz" => {
                fall = args.contains(',') || f.op == "djnz";
                if let Some(v) = target {
                    flow.successors.push(v.into())
                } else {
                    flow.exit = Some("indirect jump")
                }
            }
            "call" => flow.calls.push(target?.into()),
            "rst" => {
                target = Some((first & 56) as u16);
                flow.calls.push((first & 56) as u64)
            }
            "ret" | "reti" | "retn" => {
                flow.exit = Some("return");
                fall = !args.is_empty()
            }
            _ => {}
        }
        if fall {
            flow.successors.push(next.into())
        }
        Some(Decoded {
            op: f.op.clone(),
            len: f.len,
            args: args.to_lowercase(),
            target,
            address,
            flow,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn forms() {
        let d = Decoder::default();
        for (b, want) in [
            (&[0x76][..], "halt"),
            (&[0x18, 0xfc], "jr $fffe"),
            (&[0xdd, 0x36, 0xfe, 7], "ld (ix-2),$07"),
            (&[0xfd, 0xcb, 0xfe, 0x5e], "bit 3,(iy-2)"),
            (&[0xed, 0x47], "ld i,a"),
            (&[0x22, 1, 0x40], "ld ($4001),hl"),
            (&[0xef], "rst $28"),
            (&[0x01, 0, 0x10], "ld bc,$1000"),
        ] {
            let i = d.decode(0, b).unwrap();
            assert_eq!(format!("{} {}", i.op, i.args).trim(), want);
            for end in 0..b.len() {
                assert!(d.decode(0, &b[..end]).is_none())
            }
        }
        for op in 0u8..=255 {
            if !matches!(op, 0xdd | 0xfd | 0xed | 0xcb) {
                assert!(d.decode(0, &[op, 0, 0]).is_some(), "{op:02x}")
            }
        }
    }
}
pub mod style;
