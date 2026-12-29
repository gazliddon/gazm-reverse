//! Symbol identity is local to a target. Preserve all matching sites, including aliases.
use serde::{Deserialize, Serialize};
#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq)]
pub enum Role {
    Label,
    Assignment,
    Reference,
}
#[derive(Deserialize, Serialize, Debug)]
pub struct Symbol<O> {
    pub name: String,
    pub qualified: String,
    pub role: Role,
    pub value: Option<i64>,
    pub origin: O,
    pub expansion: Option<usize>,
}
impl<O> Symbol<O> {
    pub fn matches(&self, term: &str) -> bool {
        if let Some(hex) = term.strip_prefix('$') {
            self.role != Role::Reference
                && self
                    .value
                    .is_some_and(|v| Some(v) == i64::from_str_radix(hex, 16).ok())
        } else {
            self.qualified == term || self.name == term
        }
    }
}
#[derive(Debug, PartialEq, Serialize)]
pub enum Access {
    Read,
    Write,
    Unknown,
}
/// Only unambiguous absolute-long operands. Other forms require a decoder.
pub fn m68k_access(bytes: &[u8], addr: u32) -> Access {
    let operand = addr.to_be_bytes();
    match bytes {
        [0x23, 0xfc, _, _, _, _, dst @ ..] if dst == operand => Access::Write,
        [0x23, 0xf9, rest @ ..] if rest.len() == 8 => {
            match (rest[..4] == operand, rest[4..] == operand) {
                (true, false) => Access::Read,
                (false, true) => Access::Write,
                _ => Access::Unknown,
            }
        }
        [0x20, 0x79, src @ ..] if src == operand => Access::Read,
        [0x0c, 0xb9, _, _, _, _, src @ ..] if src == operand => Access::Read,
        _ => Access::Unknown,
    }
}
#[test]
fn direction_matters() {
    let b = [0x23, 0xf9, 0, 0, 0, 2, 0, 0, 0, 4];
    assert_eq!(m68k_access(&b, 2), Access::Read);
    assert_eq!(m68k_access(&b, 4), Access::Write);
    assert_eq!(m68k_access(&b, 6), Access::Unknown);
}
