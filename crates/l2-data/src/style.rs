//! `astyle.dat`: tiles, objects, cell animations, sprites and colours of one tribe.

use crate::{Result, STYLES, be16, be32, bes16, bytes, err, gfx::SpriteBank, iff::Form, source::Source};
use crate::prelude::*;

#[derive(Clone, Copy, Debug, Default)]
pub struct Part {
    pub flags: u16,
    pub dx: i16,
    pub dy: i16,
    pub bits: u32,
    pub graphic: u16,
}

#[derive(Clone, Debug, Default)]
pub struct ObjectType {
    pub kind: u16,
    pub data: [i16; 8],
    pub parts: Vec<Part>,
}

/// Animation made of map cells.
#[derive(Clone, Debug, Default)]
pub struct CellAnim {
    pub w: usize,
    pub h: usize,
    pub frames: Vec<Vec<u16>>,
}

pub struct Style {
    pub name: &'static str,
    /// 64 bytes each: four planes of eight words.
    pub tiles: Vec<[u16; 32]>,
    pub objects: Vec<ObjectType>,
    pub anims: Vec<CellAnim>,
    pub sprites: SpriteBank,
    /// 16 colours, 0RGB.
    pub colours: [u16; 16],
}

impl Style {
    pub fn load(src: &dyn Source, index: usize) -> Result<Style> {
        let name = *STYLES.get(index).ok_or_else(|| crate::Error(format!("no style {index}")))?;
        Style::parse(&src.load(&format!("{name}/astyle.dat"))?, name)
    }

    pub fn parse(d: &[u8], name: &'static str) -> Result<Style> {
        let form = Form::parse(d)?;
        let ob = form.chunk(b"L2OB")?.data;
        let (mut objects, mut p) = (Vec::new(), 2);
        for _ in 0..be16(ob, 0)? {
            let n = be16(ob, p)? as usize;
            let mut o = ObjectType { kind: be16(ob, p + 2)?, ..Default::default() };
            for (i, v) in o.data.iter_mut().enumerate() {
                *v = bes16(ob, p + 4 + i * 2)?;
            }
            for i in 0..n {
                let q = p + 20 + i * 12;
                o.parts.push(Part {
                    flags: be16(ob, q)?,
                    dx: bes16(ob, q + 2)?,
                    dy: bes16(ob, q + 4)?,
                    bits: be32(ob, q + 6)?,
                    graphic: be16(ob, q + 10)?,
                });
            }
            if n == 0 {
                return err("object without parts");
            }
            p += 20 + n * 12;
            objects.push(o);
        }
        let bi = form.chunk(b"L2BI")?.at;
        let mut anims = Vec::new();
        for i in 0..be16(d, bi)? as usize {
            let a = be32(d, bi + 2 + 4 * i)? as usize;
            let (n, w, h) = (be16(d, a)? as usize, be16(d, a + 2)? as usize, be16(d, a + 4)? as usize);
            if w * h > 4096 || n > 4096 {
                return err("cell animation too large");
            }
            let frames = (0..n).map(|k| words(d, be32(d, a + 6 + 4 * k)? as usize, w * h)).collect::<Result<_>>()?;
            anims.push(CellAnim { w, h, frames });
        }
        let bl = form.chunk(b"L2BL")?.data;
        let tiles = (0..be16(bl, 0)? as usize)
            .map(|i| words(bl, 2 + i * 64, 32).map(|w| w.try_into().unwrap()))
            .collect::<Result<_>>()?;
        let cl = form.chunk(b"L2CL")?;
        Ok(Style { name, tiles, objects, anims, sprites: SpriteBank::parse(d)?, colours: words(d, cl.at, 16)?.try_into().unwrap() })
    }
}

fn words(d: &[u8], at: usize, n: usize) -> Result<Vec<u16>> {
    Ok(bytes(d, at, n * 2)?.chunks_exact(2).map(|b| u16::from_be_bytes([b[0], b[1]])).collect())
}
