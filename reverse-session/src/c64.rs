use super::*;
pub use reverse_c64::rebuilt;
#[derive(Deserialize, JsonSchema)]
pub struct Sprite {
    address: String,
    multicolor: Option<bool>,
}
pub fn sprite(s: &Snapshot, q: Sprite) -> Result<String, String> {
    let base = s.addr(&q.address)?;
    reverse_c64::sprite(base, s.base, &s.bytes, q.multicolor.unwrap_or(false))
}
