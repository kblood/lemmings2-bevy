//! Rob Northen ProPack, method 1. Written from the public format description.

use crate::{Result, be16, be32, bytes, err};
use crate::prelude::*;

/// Largest unpacked size accepted; the biggest file of the game is far below it.
/// 8 MiB on machines with 32-bit pointers; on the 6502 (16-bit `usize`) the largest it can hold.
const MAX_UNPACKED: usize = if cfg!(target_pointer_width = "16") { usize::MAX } else { 8 << 20 };

pub fn crc16(data: &[u8]) -> u16 {
    let mut c = 0u16;
    for &b in data {
        c ^= b as u16;
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xa001 } else { c >> 1 };
        }
    }
    c
}

pub fn is_packed(d: &[u8]) -> bool {
    d.starts_with(b"RNC\x01")
}

struct Bits<'a> {
    body: &'a [u8],
    pos: usize,
    bits: u16,
    left: u32,
}

impl Bits<'_> {
    fn get(&mut self, n: u32) -> u32 {
        let mut v = 0;
        for i in 0..n {
            if self.left == 0 {
                let b = |i: usize| self.body.get(i).copied().unwrap_or(0) as u16;
                self.bits = b(self.pos) | b(self.pos + 1) << 8;
                self.pos += 2;
                self.left = 16;
            }
            v |= ((self.bits & 1) as u32) << i;
            self.bits >>= 1;
            self.left -= 1;
        }
        v
    }

    /// Canonical Huffman table: (code length, code, symbol), sorted by length and code.
    fn table(&mut self) -> Vec<(u32, u32, u32)> {
        let n = self.get(5);
        let lengths: Vec<u32> = (0..n).map(|_| self.get(4)).collect();
        let (mut out, mut code) = (Vec::new(), 0);
        for length in 1..16 {
            for (sym, _) in lengths.iter().enumerate().filter(|(_, l)| **l == length) {
                out.push((length, code, sym as u32));
                code += 1;
            }
            code <<= 1;
        }
        out
    }

    fn value(&mut self, t: &[(u32, u32, u32)]) -> Result<usize> {
        let (mut code, mut length, mut i) = (0, 0, 0);
        while length < 15 {
            code = code << 1 | self.get(1);
            length += 1;
            while i < t.len() && (t[i].0 < length || (t[i].0 == length && t[i].1 < code)) {
                i += 1;
            }
            if i < t.len() && t[i].0 == length && t[i].1 == code {
                let s = t[i].2;
                return Ok(if s < 2 { s } else { 1 << (s - 1) | self.get(s - 1) } as usize);
            }
        }
        err("RNC: bad Huffman code")
    }
}

pub fn unpack(d: &[u8]) -> Result<Vec<u8>> {
    if !is_packed(d) {
        return err("not RNC method 1");
    }
    let (ulen, plen) = (be32(d, 4)? as usize, be32(d, 8)? as usize);
    let (ucrc, pcrc) = (be16(d, 12)?, be16(d, 14)?);
    let body = bytes(d, 18, plen)?;
    if ulen > MAX_UNPACKED {
        return err("RNC: unpacked size too large");
    }
    if crc16(body) != pcrc {
        return err("RNC: packed CRC mismatch");
    }
    let mut b = Bits { body, pos: 0, bits: 0, left: 0 };
    let mut out = Vec::with_capacity(ulen);
    b.get(2);
    while out.len() < ulen {
        if b.pos > body.len() + 2 {
            return err("RNC: data ends early");
        }
        let (lit, dist, len) = (b.table(), b.table(), b.table());
        let n = b.get(16);
        for i in 0..n {
            let run = b.value(&lit)?;
            if run > 0 {
                out.extend_from_slice(bytes(body, b.pos, run)?);
                b.pos += run;
            }
            if i + 1 < n {
                let off = b.value(&dist)? + 1;
                let count = b.value(&len)? + 2;
                if off > out.len() || out.len() + count > ulen {
                    return err("RNC: bad match");
                }
                for _ in 0..count {
                    out.push(out[out.len() - off]);
                }
            }
        }
    }
    if out.len() != ulen || crc16(&out) != ucrc {
        return err("RNC: unpacked CRC mismatch");
    }
    Ok(out)
}

/// Unpacks when packed, otherwise copies.
pub fn maybe_unpack(d: &[u8]) -> Result<Vec<u8>> {
    if is_packed(d) { unpack(d) } else { Ok(d.to_vec()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_check_value() {
        assert_eq!(crc16(b"123456789"), 0xbb3d); // CRC-16/ARC
    }

    #[test]
    fn rejects_garbage() {
        assert!(unpack(b"RNC\x01").is_err());
        assert!(unpack(&[b'R', b'N', b'C', 1, 0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]).is_err());
    }
}
