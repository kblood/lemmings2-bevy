//! Pictures: sprite banks, lemming animations, fonts, panel and full screens. See `FORMATS-GRAPHICS.md`.

use crate::{Error, Result, STYLES, be16, be32, bes16, bytes, err, iff::Form, program::Program, rnc, source::Source, u8_at};
use crate::prelude::*;

/// Marks a transparent pixel in an [`Image`].
pub const CLEAR: u8 = 0xff;

/// One colour number per pixel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

impl Image {
    pub fn new(w: usize, h: usize, v: u8) -> Image {
        Image { w, h, px: vec![v; w * h] }
    }

    /// Copies the opaque pixels of `o`, clipped.
    pub fn blit(&mut self, o: &Image, x: i32, y: i32) {
        self.blit_map(o, x, y, |v| v);
    }

    pub fn blit_map(&mut self, o: &Image, x: i32, y: i32, f: impl Fn(u8) -> u8) {
        for r in 0..o.h as i32 {
            let ty = y + r;
            if ty < 0 || ty >= self.h as i32 {
                continue;
            }
            for c in 0..o.w as i32 {
                let tx = x + c;
                let v = o.px[(r * o.w as i32 + c) as usize];
                if v != CLEAR && tx >= 0 && tx < self.w as i32 {
                    self.px[(ty * self.w as i32 + tx) as usize] = f(v);
                }
            }
        }
    }

    pub fn crop(&self, x: usize, y: usize, w: usize, h: usize) -> Image {
        let mut out = Image::new(w, h, CLEAR);
        out.blit(self, -(x as i32), -(y as i32));
        out
    }
}

#[derive(Clone, Copy)]
enum Mask {
    None,
    /// Offset of a separate plane.
    At(usize),
    /// Colour 0 is transparent.
    Zero,
}

fn planar(d: &[u8], off: usize, w: usize, h: usize, planes: usize, plane_step: usize, row_step: usize, mask: Mask) -> Result<Image> {
    let rb = w.div_ceil(8);
    if planes > 8 || w > 4096 || h > 4096 {
        return err("odd picture size");
    }
    if h > 0 && planes > 0 {
        bytes(d, off, (planes - 1) * plane_step + (h - 1) * row_step + rb)?;
        if let Mask::At(m) = mask {
            bytes(d, m, h * rb)?;
        }
    }
    let bit = |o: usize, x: usize| d[o + (x >> 3)] >> (7 - (x & 7)) & 1;
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let v = (0..planes).fold(0, |v, p| v | bit(off + p * plane_step + y * row_step, x) << p);
            let on = match mask {
                Mask::None => true,
                Mask::At(m) => bit(m + y * rb, x) != 0,
                Mask::Zero => v != 0,
            };
            px.push(if on { v } else { CLEAR });
        }
    }
    Ok(Image { w, h, px })
}

/// A frame of a `FORM L2AM` bank with its raw planes, which the terrain code needs.
#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub dx: i16,
    pub dy: i16,
    pub w: usize,
    pub h: usize,
    pub planes: usize,
    /// `planes` planes of `h` rows of `w/16` words.
    pub data: Vec<u16>,
    /// One more plane; `None` when the file has no mask.
    pub mask: Option<Vec<u16>>,
    pub image: Image,
}

#[derive(Clone, Debug, Default)]
pub struct SpriteBank {
    pub anims: Vec<Vec<Frame>>,
}

impl SpriteBank {
    /// `d` starts at `FORM`; the pointers inside count from there.
    pub fn parse(d: &[u8]) -> Result<SpriteBank> {
        let si = Form::parse(d)?.chunk(b"L2SI")?.at;
        let mut anims = Vec::new();
        for i in 0..be16(d, si)? as usize {
            let a = be32(d, si + 2 + 4 * i)? as usize;
            let n = be16(d, a)? as usize;
            anims.push((0..n).map(|k| Frame::parse(d, be32(d, a + 2 + 4 * k)? as usize)).collect::<Result<_>>()?);
        }
        Ok(SpriteBank { anims })
    }

    pub fn frame(&self, anim: usize, frame: usize) -> Option<&Frame> {
        self.anims.get(anim)?.get(frame)
    }
}

impl Frame {
    fn parse(d: &[u8], f: usize) -> Result<Frame> {
        let w16 = |o: usize| be16(d, f + o).map(|v| v as usize);
        let (w, h, planes, size, mask) = (w16(4)?, w16(6)?, w16(8)?, w16(10)?, w16(12)?);
        let ptr = be32(d, f + 14)? as usize;
        if w % 16 != 0 || planes > 5 || size != w / 8 * h || (mask != 0 && mask != size * planes) {
            return err(format!("sprite frame at {f:#x}: {w}x{h}x{planes}, plane {size:#x}, mask {mask:#x}"));
        }
        let words = |at: usize, n: usize| -> Result<Vec<u16>> {
            Ok(bytes(d, at, n)?.chunks_exact(2).map(|b| u16::from_be_bytes([b[0], b[1]])).collect())
        };
        let m = if mask != 0 { Mask::At(ptr + mask) } else { Mask::Zero };
        Ok(Frame {
            dx: bes16(d, f)?,
            dy: bes16(d, f + 2)?,
            w,
            h,
            planes,
            data: words(ptr, size * planes)?,
            mask: if mask != 0 { Some(words(ptr + mask, size)?) } else { None },
            image: planar(d, ptr, w, h, planes, size, w / 8, m)?,
        })
    }
}

/// Offsets of the four banks inside the program.
pub const BANK_PANEL: u32 = 0x3ceba;
pub const BANK_COMMON: u32 = 0x51b30;
/// Shapes that remove terrain.
pub const BANK_MASKS: u32 = 0x597c0;
pub const BANK_MENU: u32 = 0x5a4c8;

pub fn program_bank(p: &Program, at: u32) -> Result<SpriteBank> {
    let d = p.tail(at);
    if d.is_empty() {
        // Tyndt program (6502): banken kommer fra kunstgoeretojet, ikke fra programmet.
        return Ok(SpriteBank::default());
    }
    SpriteBank::parse(d)
}

/// `alemms.comp`: the lemming animations by number. All are 16 pixels wide.
#[derive(Clone, Debug, Default)]
pub struct LemmingAnim {
    pub height: usize,
    pub planes: usize,
    pub frames: Vec<Image>,
    /// First left-facing frame; 0 when there are none.
    pub left: usize,
}

pub fn lemmings(d: &[u8]) -> Result<Vec<LemmingAnim>> {
    let form = Form::parse(d)?;
    if &form.kind != b"L2AL" {
        return err("not FORM L2AL");
    }
    let mut out = vec![LemmingAnim::default(); 256];
    for c in &form.chunks {
        let id = core::str::from_utf8(&c.tag[2..])
            .ok()
            .and_then(|t| usize::from_str_radix(t, 16).ok())
            .ok_or_else(|| Error("odd lemming chunk".into()))?;
        let b = c.data;
        let (height, planes, n, two) = (u8_at(b, 0)? as usize, u8_at(b, 1)? as usize, u8_at(b, 2)? as usize, u8_at(b, 3)?);
        if height > 16 || planes > 5 {
            return err("odd lemming animation");
        }
        let (mut p, mut frames) = (4, Vec::new());
        for _ in 0..n {
            let end = p + 2 + be16(b, p)? as usize;
            p += 2;
            let mut px = vec![0u8; 256];
            for pl in 0..planes {
                let rows = be16(b, p)?;
                p += 2;
                for y in (0..16).filter(|y| rows >> y & 1 != 0) {
                    let v = be16(b, p)?;
                    p += 2;
                    for x in 0..16 {
                        px[y * 16 + x] |= ((v >> (15 - x) & 1) as u8) << pl;
                    }
                }
            }
            if p != end {
                return err(format!("lemming animation {id:x}: bad frame length"));
            }
            px.truncate(16 * height);
            px.iter_mut().filter(|v| **v == 0).for_each(|v| *v = CLEAR);
            frames.push(Image { w: 16, h: height, px });
        }
        out[id] = LemmingAnim { height, planes, frames, left: if two != 0 { (n & !1) / 2 } else { 0 } };
    }
    Ok(out)
}

/// The walker is stored apart: 16 frames right, 16 left, 32x10 pixels, already shifted to x & 15.
pub fn walker(p: &Program) -> Result<Vec<Image>> {
    (0..32).map(|i| 0x4d014 + i / 16 * 0x780 + i % 16 * 120).map(|o| planar(p.tail(o), 0, 32, 10, 2, 40, 4, Mask::At(80))).collect()
}

/// 16x11 text characters `!` to `z` in up to three shades.
pub fn font_main(p: &Program) -> Result<Vec<Image>> {
    (0..90).map(|i| planar(p.tail(0x4f208 + i * 66), 0, 16, 11, 2, 22, 2, Mask::At(44))).collect()
}
/// Advance width of a character, space first.
pub fn font_width(p: &Program, c: u8) -> usize {
    p.u8(0xf554 + c.saturating_sub(32) as u32) as usize
}
/// 8x9 characters, space to `z`, in panel colours.
pub fn font_panel(p: &Program) -> Result<Vec<Image>> {
    (0..91).map(|i| planar(p.tail(0x4df54 + i * 36), 0, 8, 9, 4, 9, 1, Mask::None)).collect()
}
/// Skill count digits 16x9: background, ten tens, ten ones.
pub fn digits(p: &Program) -> Result<Vec<Image>> {
    (0..21).map(|i| planar(p.tail(0x4ec20 + i * 72), 0, 16, 9, 4, 2, 8, Mask::None)).collect()
}
/// Hardware sprite of 16 pixels width; `at` points at its control words.
pub fn hw_sprite(p: &Program, at: u32, h: usize) -> Result<Image> {
    planar(p.tail(at + 4), 0, 16, h, 2, 2, 4, Mask::Zero)
}

pub type Rgb = [u8; 3];

pub fn rgb(c: u16) -> Rgb {
    [8, 4, 0].map(|s| (c >> s & 15) as u8 * 17)
}
pub fn palette(d: &[u8], at: usize, n: usize) -> Result<Vec<Rgb>> {
    (0..n).map(|i| be16(d, at + i * 2).map(rgb)).collect()
}

/// Full-screen picture of 320x200 in five planes.
pub fn screen(d: &[u8], at: usize) -> Result<Image> {
    planar(d, at, 320, 200, 5, 8000, 40, Mask::None)
}
pub const SCREEN_MENU: u32 = 0x38f8a;
pub const SCREEN_MAIN: u32 = 0x4292a;
pub fn program_screen(p: &Program, at: u32) -> Result<Image> {
    screen(&rnc::unpack(p.tail(at))?, 0)
}

/// `tribe.dat`: picture 64x48, name 96x32, 32 colours.
pub struct TribeCard {
    pub picture: Image,
    pub name: Image,
    pub colours: Vec<Rgb>,
}

pub fn tribe_card(src: &dyn Source, style: usize) -> Result<TribeCard> {
    let d = src.load(&format!("{}/tribe.dat", STYLES[style]))?;
    Ok(TribeCard {
        picture: planar(&d, 0, 64, 48, 5, 384, 8, Mask::None)?,
        name: planar(&d, 0x780, 96, 32, 5, 384, 12, Mask::None)?,
        colours: palette(&d, 0xf00, 32)?,
    })
}
