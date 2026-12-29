//! Read closed PRGs on standard 35-track Commodore disks.
fn sector(disk: &[u8], track: u8, sector: u8) -> Result<&[u8], String> {
    let count = |t| match t {
        1..=17 => 21,
        18..=24 => 19,
        25..=30 => 18,
        _ => 17,
    };
    if !(1..=35).contains(&track) || sector >= count(track) {
        return Err("bad D64 link".into());
    }
    let block = (1..track).map(|t| count(t) as usize).sum::<usize>() + sector as usize;
    disk.get(block * 256..block * 256 + 256)
        .ok_or("short disk".into())
}

pub fn extract(disk: &[u8], name: &[u8]) -> Result<Vec<u8>, String> {
    if name.is_empty() || name.len() > 16 {
        return Err("expected 1 to 16 PETSCII bytes".into());
    }
    let mut wanted = [0xa0; 16];
    wanted[..name.len()].copy_from_slice(name);
    let (mut t, mut s) = (18, 1);
    let mut seen = std::collections::HashSet::new();
    while t != 0 {
        if !seen.insert((t, s)) {
            return Err("cyclic directory".into());
        }
        let dir = sector(disk, t, s)?;
        for entry in dir.chunks_exact(32) {
            if entry[2] & 0x87 == 0x82 && entry[5..21] == wanted {
                return read_chain(disk, entry[3], entry[4]);
            }
        }
        (t, s) = (dir[0], dir[1]);
    }
    Err("PRG not found".into())
}

fn read_chain(disk: &[u8], mut t: u8, mut s: u8) -> Result<Vec<u8>, String> {
    if t == 0 {
        return Err("missing first block".into());
    }
    let mut seen = std::collections::HashSet::new();
    let mut prg = vec![];
    while t != 0 {
        if !seen.insert((t, s)) {
            return Err("cyclic sector chain".into());
        }
        let b = sector(disk, t, s)?;
        (t, s) = (b[0], b[1]);
        if t == 0 && s == 0 {
            return Err("bad final block".into());
        }
        prg.extend_from_slice(&b[2..if t == 0 { s as usize + 1 } else { 256 }]);
    }

    Ok(prg)
}

#[test]
fn directory_and_file_links() {
    let mut disk = vec![0; 174848];
    let d = (17 * 21 + 1) * 256;
    disk[d..d + 2].copy_from_slice(&[18, 2]);
    let e = d + 256 + 32;
    disk[e + 2..e + 5].copy_from_slice(&[0x82, 1, 0]);
    disk[e + 5..e + 21].fill(0xa0);
    disk[e + 5..e + 8].copy_from_slice(b"ABC");
    disk[..4].copy_from_slice(&[1, 1, 1, 8]);
    disk[256..259].copy_from_slice(&[0, 2, 42]);
    let prg = extract(&disk, b"ABC").unwrap();
    assert_eq!(prg.len(), 255);
    assert_eq!(prg[254], 42);
    assert!(extract(&disk, b"AB").is_err());
    disk[256] = 1;
    disk[257] = 0;
    assert!(extract(&disk, b"ABC").is_err());
    disk[d + 1] = 1;
    assert!(extract(&disk, b"ABC").is_err());
    assert!(extract(&disk[..1], b"ABC").is_err());
}
