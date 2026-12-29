//! Atari disk geometry only. A game's second-stage loader owns its sector map.
pub struct Atr<'a> {
    data: &'a [u8],
    pub size: usize,
    pub count: usize,
}
impl<'a> Atr<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, &'static str> {
        let h = bytes.get(..16).ok_or("short ATR header")?;
        if h[..2] != [0x96, 2] {
            return Err("bad ATR signature");
        }
        let size = u16::from_le_bytes([h[4], h[5]]) as usize;
        if !matches!(size, 128 | 256) {
            return Err("unsupported ATR geometry");
        }
        let data = &bytes[16..];
        let paragraphs = u32::from_le_bytes([h[2], h[3], h[6], 0]) as usize;
        if paragraphs * 16 != data.len() || data.len() < 384 || (data.len() - 384) % size != 0 {
            return Err("invalid ATR length or partial sector");
        }
        Ok(Self {
            size,
            count: 3 + (data.len() - 384) / size,
            data,
        })
    }
    pub fn sectors(&self, first: usize, count: usize) -> Result<&'a [u8], &'static str> {
        let index = first.checked_sub(1).ok_or("sectors start at 1")?;
        if count == 0 || index >= self.count || count > self.count - index {
            return Err("invalid sector extent");
        }
        let offset = |n: usize| n.min(3) * 128 + n.saturating_sub(3) * self.size;
        Ok(&self.data[offset(index)..offset(index + count)])
    }
}
#[test]
fn mixed_sizes() {
    let mut b = vec![0; 16 + 384 + 256];
    b[..6].copy_from_slice(&[0x96, 2, 40, 0, 0, 1]);
    let d = Atr::parse(&b).unwrap();
    assert_eq!(d.sectors(3, 2).unwrap().len(), 384);
    assert!(d.sectors(0, 1).is_err() && d.sectors(4, usize::MAX).is_err());
    assert!(Atr::parse(&b[1..]).is_err() && Atr::parse(&b[..b.len() - 1]).is_err());
}
