//! Lille LZ77-pakker til C64-data (PLAN-C64 runde 29).
//!
//! Formatet er bevidst dumt, saa 6502-afkoderen kan vaere tynd:
//! en stroem af kontrolbyte, hvor hver bit (MSI foerst) er en token:
//! 0 = literal (oeget byte foelger), 1 = match (offset u16 litet + laengde u8).
//! Greedy-pakker kigger de 8 seneste positioner pr. bydevaerdi.

use alloc::vec;
use alloc::vec::Vec;

/// Pakker `data`: en stroem af poster: tag 0 = literal (oeget byte),
/// tag 1..=255 = match med laengde = tag og offset u16 litet bagefter.
pub fn lz_pack(data: &[u8]) -> Vec<u8> {
    let mut pos: Vec<Vec<usize>> = vec![Vec::new(); 256];
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    let mut i = 0;
    let n = data.len();
    while i < n {
        let mut best_len = 0usize;
        let mut best_off = 0usize;
        for &p in pos[data[i] as usize].iter().rev() {
            if p >= i || i - p > 65535 {
                continue;
            }
            let mut l = 0;
            while l < 255 && i + l < n && data[p + l] == data[i + l] {
                l += 1;
            }
            if l > best_len {
                best_len = l;
                best_off = i - p;
            }
        }
        if best_len >= 3 {
            out.push(best_len as u8);
            out.extend_from_slice(&(best_off as u16).to_le_bytes());
            for k in 0..best_len {
                pos[data[i + k] as usize].push(i + k);
            }
            i += best_len;
        } else {
            out.push(0);
            out.push(data[i]);
            pos[data[i] as usize].push(i);
            i += 1;
        }
    }
    out
}

/// Afkoder en stroem fra `lz_pack` (bruges paa vaert og paa 6502).
pub fn lz_unpack(d: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let n = u32::from_le_bytes([d[0], d[1], d[2], d[3]]) as usize;
    let mut i = 4;
    while out.len() < n {
        let tag = d[i];
        i += 1;
        if tag == 0 {
            out.push(d[i]);
            i += 1;
        } else {
            let off = u16::from_le_bytes([d[i], d[i + 1]]) as usize;
            i += 2;
            let start = out.len() - off;
            for j in 0..tag as usize {
                let b = out[start + j];
                out.push(b);
            }
        }
    }
    out
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn round_trip() {
        let pats: Vec<Vec<u8>> = vec![
            vec![],
            vec![1],
            vec![7; 300],
            b"AAABAAAABBBBBCCCC".to_vec(),
            (0..1000u32).map(|i| (i % 7) as u8).collect(),
            (0..20000u32).map(|i| (i / 13) as u8).collect(),
        ];
        for (pi, p) in pats.iter().enumerate() {
            eprintln!("pat {pi} laengde {}", p.len());
            let z = lz_pack(&p);
            assert_eq!(lz_unpack(&z).as_slice(), p.as_slice(), "round trip fejlede for laengde {}", p.len());
        }
    }
}
