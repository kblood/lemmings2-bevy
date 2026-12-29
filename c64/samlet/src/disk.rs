//! En tom, formateret 1541-diskette (D64, 35 spor).

const SECTOR: usize = 256;

fn sectors(track: usize) -> usize {
    match track {
        ..18 => 21,
        ..25 => 19,
        ..31 => 18,
        _ => 17,
    }
}

pub fn empty(name: &str, id: &str) -> Vec<u8> {
    let total: usize = (1..=35).map(sectors).sum();
    let mut disk = vec![0u8; total * SECTOR];
    let directory = (1..18).map(sectors).sum::<usize>() * SECTOR;
    let b = &mut disk[directory..directory + SECTOR];
    b[..4].copy_from_slice(&[18, 1, 0x41, 0]);
    for track in 1..=35 {
        let n = sectors(track);
        // kortet over ledige sektorer; hovedet og den første fillistesektor er brugt
        let used = if track == 18 { 3u32 } else { 0 };
        let map = ((1u32 << n) - 1) & !used;
        b[track * 4] = map.count_ones() as u8;
        b[track * 4 + 1..track * 4 + 4].copy_from_slice(&map.to_le_bytes()[..3]);
    }
    b[0x90..0xab].fill(0xa0);
    b[0x90..0x90 + name.len()].copy_from_slice(name.as_bytes());
    b[0xa2..0xa2 + id.len()].copy_from_slice(id.as_bytes());
    b[0xa5..0xa7].copy_from_slice(b"2A");
    disk[directory + SECTOR + 1] = 0xff;
    disk
}
