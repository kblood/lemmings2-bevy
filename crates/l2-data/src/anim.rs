//! `endseq.dat`: an IFF ANIM of 320x200 in six planes, hold-and-modify. Every picture after the first
//! holds the bytes that differ from the picture two before it, column by column (ANIM method 5).

use crate::{Error, Result, be16, be32, bytes, err, gfx::Image, iff::Form, u8_at};
use crate::prelude::*;

pub struct Anim {
    data: Vec<u8>,
    pub colours: Vec<u16>,
    /// Pictures the player shows; the file may hold more.
    pub frames: usize,
    w: usize,
    h: usize,
    planes: usize,
    first: Image,
    /// Place and length of the changes to each later picture.
    deltas: Vec<(usize, usize)>,
}

impl Anim {
    pub fn parse(d: Vec<u8>) -> Result<Anim> {
        let outer = Form::parse(&d)?;
        let mut forms = outer.chunks.iter().filter(|c| &c.tag == b"FORM").map(|c| Form::parse(&d[c.at - 8..]).map(|f| (c.at - 8, f)));
        let Some(start) = forms.next() else { return err("an animation without pictures") };
        let (base, start) = start?;
        let head = start.chunk(b"BMHD")?.data;
        let (w, h, planes, packed) = (be16(head, 0)? as usize, be16(head, 2)? as usize, u8_at(head, 8)? as usize, u8_at(head, 10)?);
        if (w, h) != (320, 200) || planes > 8 || packed > 1 {
            return err(format!("an animation of {w}x{h} in {planes} planes"));
        }
        let map = start.chunk(b"CMAP")?.data;
        let nibble = |i: usize| map.get(i).map_or(0, |v| *v as u16 >> 4);
        let colours = (0..32).map(|i| nibble(i * 3) << 8 | nibble(i * 3 + 1) << 4 | nibble(i * 3 + 2)).collect();
        let frames = be16(start.chunk(b"DPAN")?.data, 2)? as usize;
        let mut deltas = Vec::new();
        for f in forms {
            let (at, f) = f?;
            let c = f.chunk(b"DLTA")?;
            deltas.push((at + c.at, c.data.len()));
        }
        let body = start.chunk(b"BODY")?;
        let body = unpack(&d, base + body.at, body.data.len(), packed == 1, w / 8 * h * planes)?;
        let mut first = Image::new(w, h, 0);
        for (i, b) in body.into_iter().enumerate() {
            let row = i / (w / 8);
            set(&mut first, row % planes, i % (w / 8), row / planes, b);
        }
        Ok(Anim { colours, frames: frames.min(deltas.len() + 1), w, h, planes, first, deltas, data: d })
    }

    /// Picture `n`, made from the picture before it and the one before that.
    pub fn frame(&self, n: usize, last: &Image, before: &Image) -> Result<Image> {
        let Some(&(at, len)) = n.checked_sub(1).and_then(|i| self.deltas.get(i)) else { return Ok(self.first.clone()) };
        // The second picture has only one before it.
        let mut out = if n == 1 { last.clone() } else { before.clone() };
        let d = bytes(&self.data, at, len)?;
        for plane in 0..self.planes {
            let mut p = be32(d, plane * 4)? as usize;
            if p == 0 {
                continue;
            }
            let mut next = || {
                p += 1;
                u8_at(d, p - 1)
            };
            for x in 0..self.w / 8 {
                let mut y = 0;
                for _ in 0..next()? {
                    match next()? {
                        0 => {
                            let (n, v) = (next()?, next()?);
                            for _ in 0..n {
                                set(&mut out, plane, x, y, v);
                                y += 1;
                            }
                        }
                        n if n < 0x80 => y += n as usize,
                        n => {
                            for _ in 0..n & 0x7f {
                                let v = next()?;
                                set(&mut out, plane, x, y, v);
                                y += 1;
                            }
                        }
                    }
                }
                if y > self.h {
                    return Err(Error(format!("picture {n} of the animation is too high")));
                }
            }
        }
        Ok(out)
    }
}

/// Eight pixels of a plane.
fn set(out: &mut Image, plane: usize, x: usize, y: usize, v: u8) {
    if let Some(px) = out.px.get_mut((y * out.w + x * 8)..(y * out.w + x * 8 + 8)) {
        for (i, p) in px.iter_mut().enumerate() {
            *p = *p & !(1 << plane) | (v >> (7 - i) & 1) << plane;
        }
    }
}

/// The run lengths of ILBM.
fn unpack(d: &[u8], at: usize, len: usize, packed: bool, size: usize) -> Result<Vec<u8>> {
    let d = bytes(d, at, len)?;
    if !packed {
        return Ok(bytes(d, 0, size)?.to_vec());
    }
    let (mut out, mut i) = (Vec::with_capacity(size), 0);
    while out.len() < size {
        let n = u8_at(d, i)? as i8 as isize;
        i += 1;
        match n {
            0.. => {
                out.extend_from_slice(bytes(d, i, n as usize + 1)?);
                i += n as usize + 1;
            }
            -128 => {}
            _ => {
                out.resize(out.len() + (1 - n) as usize, u8_at(d, i)?);
                i += 1;
            }
        }
    }
    out.truncate(size);
    Ok(out)
}
