//! The game's main program, used as a data file: hunks laid out back to back from address 0.
//!
//! The engine takes its tables (animations, launch curves, permissions ...) and the graphics and levels
//! inside the program from here instead of holding copies. Offsets are those of `MECHANICS.md`.

use crate::{Result, be32, bytes, err, gfx, rnc, source::Source};
use crate::prelude::*;

pub struct Program {
    img: Vec<u8>,
    /// Kun de intervaller reglerne真正 læser; tom på pc, fyldt på 6502
    /// (PLAN-C64 runde 23). Når `img` er tom, læses fra `ranges`.
    ranges: Vec<(u32, Vec<u8>)>,
}

const PACKED_SIZE: u32 = 393_068;
/// Program offsets are `u32`: on the 6502 `usize` is 16 bits, and the image is 393 KB.
const CRC: u16 = 0x225c;
/// Table of the lemmings' animations, 20 bytes per state: first frame, x and y offset, state (at 14).
const ANIMS: u32 = 0xb54c;

impl Program {
    /// The program as it is in memory after its start-up, not as it is in the file.
    pub fn load(src: &dyn Source) -> Result<Program> {
        let exe = src.load("Lemmings2")?;
        if exe.len() as u32 != PACKED_SIZE || rnc::crc16(&exe) != CRC {
            return err(format!(
                "Lemmings2 is another version of the program ({} bytes, CRC {:04x}); its tables are at other places",
                exe.len(),
                rnc::crc16(&exe)
            ));
        }
        let mut p = Program::from_hunks(&exe)?;
        p.fill_anims(&gfx::lemmings(&src.load("alemms.comp")?)?);
        Ok(p)
    }

    /// Height, bytes per plane, bytes of all planes and place of the left-facing frames of each
    /// animation (`$106c2`). They are 0 in the file, except for the walker, whose pictures are apart.
    fn fill_anims(&mut self, anims: &[gfx::LemmingAnim]) {
        for (id, a) in anims.iter().enumerate().filter(|(_, a)| !a.frames.is_empty()) {
            let plane = 2 * a.height;
            // The place counts pointers of 4 bytes.
            for (i, v) in [a.height, plane, plane * a.planes, 4 * a.left].into_iter().enumerate() {
                let at = ANIMS + (id * 20 + 6 + i * 2) as u32;
                self.img[at as usize..at as usize + 2].copy_from_slice(&(v as u16).to_be_bytes());
            }
        }
        // The skier and the roller in the air share pictures with those on the ground (`$280c`).
        for (from, to) in [(0x1e, 0x87), (0x0d, 0x88)] {
            let at = ANIMS + from * 20 + 6;
            self.img.copy_within(at as usize..at as usize + 8, (ANIMS + to * 20 + 6) as usize);
        }
    }

    /// Flattens an Amiga hunk file and relocates it to address 0.
    pub fn from_hunks(d: &[u8]) -> Result<Program> {
        let mut p = 0;
        let mut next = |d: &[u8]| -> Result<u32> {
            let v = be32(d, p)?;
            p += 4;
            Ok(v)
        };
        if next(d)? != 0x3f3 || next(d)? != 0 {
            return err("not a plain hunk executable");
        }
        next(d)?;
        let (first, last) = (next(d)?, next(d)?);
        if last < first || last - first > 1000 {
            return err("bad hunk table");
        }
        let (mut bases, mut total) = (Vec::new(), 0);
        for _ in first..=last {
            bases.push(total);
            total += ((next(d)? & 0x3fff_ffff) * 4) as usize;
            if total > limit() {
                return err("hunks too large");
            }
        }
        bases.push(total);
        let mut img = vec![0; total];
        let mut i = 0;
        while p < d.len() && i + 1 < bases.len() {
            let mut next = || -> Result<u32> {
                let v = be32(d, p)?;
                p += 4;
                Ok(v)
            };
            match next()? & 0x3fff_ffff {
                0x3e9 | 0x3ea => {
                    let n = next()? as usize * 4;
                    let code = bytes(d, p, n)?;
                    if bases[i] + n > bases[i + 1] {
                        return err("hunk longer than its size");
                    }
                    img[bases[i]..bases[i] + n].copy_from_slice(code);
                    p += n;
                }
                0x3eb => {
                    next()?;
                }
                0x3ec => loop {
                    let n = next()?;
                    if n == 0 {
                        break;
                    }
                    let target = next()? as usize;
                    for _ in 0..n {
                        let a = bases[i] + next()? as usize;
                        let Some(base) = bases.get(target) else { return err("bad relocation") };
                        let v = be32(&img, a)?.wrapping_add(*base as u32);
                        img[a..a + 4].copy_from_slice(&v.to_be_bytes());
                    }
                },
                0x3f2 => i += 1,
                t => return err(format!("hunk type {t:#x} not supported")),
            }
        }
        Ok(Program { img, ranges: Vec::new() })
    }

    /// Reads outside the image give 0, so a bad table index cannot stop the engine.
    pub fn u8(&self, at: u32) -> u8 {
        if self.img.is_empty() {
            for (base, data) in &self.ranges {
                let off = at.wrapping_sub(*base) as usize;
                if off < data.len() {
                    return data[off];
                }
            }
            return 0;
        }
        self.img.get(at as usize).copied().unwrap_or(0)
    }

    /// Et tyndt program: kun (adresse, byte) for intervallerne reglerne rører.
    /// Bruges af 6502-varianten og af memtrace-eksemplet på pc.
    pub fn thin(ranges: &[(u32, &[u8])]) -> Program
    {
        Program {
            img: Vec::new(),
            ranges: ranges.iter().map(|(a, d)| (*a, d.to_vec())).collect(),
        }
    }
    pub fn u16(&self, at: u32) -> u16 {
        (self.u8(at) as u16) << 8 | self.u8(at + 1) as u16
    }
    pub fn s16(&self, at: u32) -> i16 {
        self.u16(at) as i16
    }
    pub fn u32(&self, at: u32) -> u32 {
        (self.u16(at) as u32) << 16 | self.u16(at + 2) as u32
    }
    pub fn bytes(&self, at: u32, n: usize) -> Result<&[u8]> {
        if self.img.is_empty() {
            for (base, data) in &self.ranges {
                let off = at.wrapping_sub(*base) as usize;
                if *base <= at && off + n <= data.len() {
                    return Ok(&data[off..off + n]);
                }
            }
            return err(format!("bytes {at:#x}+{n} findes ikke i tyndt program"));
        }
        bytes(&self.img, at as usize, n)
    }
    /// Everything from an offset on, for structures that know their own length.
    pub fn tail(&self, at: u32) -> &[u8] {
        if self.img.is_empty() {
            return &[];
        }
        self.img.get(at as usize..).unwrap_or(&[])
    }

    /// One of the 13 level banks: 0-11 are the tribes, 12 the practice levels.
    pub fn level_bank(&self, bank: u32) -> Result<Vec<u8>> {
        if bank > 12 {
            return err("no such level bank");
        }
        rnc::unpack(self.tail(self.u32(0x37d98 + bank * 4)))
    }
}


/// The unpacked program may not grow past this; 16 MiB where `usize` is wide enough.
fn limit() -> usize {
    if cfg!(target_pointer_width = "16") { usize::MAX } else { 16 << 20 }
}
