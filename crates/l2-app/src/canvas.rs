//! The picture as the Amiga showed it: colour numbers, and palettes that change on the way down.

use l2_data::gfx::{CLEAR, Image};

pub const W: usize = 320;
pub const H: usize = 200;

/// 32 colours of 4 bits per channel.
pub type Palette = [u16; 32];

pub const BLACK: Palette = [0; 32];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fade {
    /// Steps from the first colour towards the palette; 16 are enough.
    In(u16),
    ToBlack(u16),
    ToWhite(u16),
}

impl Fade {
    pub const NONE: Fade = Fade::In(16);

    pub fn apply(self, c: u16) -> u16 {
        // Each channel moves by one a step until it is there (`$e3b2`).
        [0, 4, 8].into_iter().fold(0, |out, s| {
            let v = c >> s & 15;
            out | match self {
                Fade::In(k) => v.min(k),
                Fade::ToBlack(k) => v.saturating_sub(k),
                Fade::ToWhite(k) => (v + k).min(15),
            } << s
        })
    }
}

#[derive(Clone)]
pub struct Canvas {
    pub px: Image,
    /// Palettes with the line they start at, in order; the first starts at 0.
    pub palettes: Vec<(usize, Palette)>,
    pub fade: Fade,
    /// Hold-and-modify, for the ending: six bits a pixel, and the upper two may change one channel of
    /// the pixel to the left (01 blue, 10 red, 11 green).
    pub ham: bool,
}

impl Default for Canvas {
    fn default() -> Canvas {
        Canvas { px: Image::new(W, H, 0), palettes: vec![(0, BLACK)], fade: Fade::NONE, ham: false }
    }
}

impl Canvas {
    /// A hardware sprite: its colours come from the upper half of the palette, four per pair.
    pub fn sprite(&mut self, img: &Image, x: i32, y: i32, pair: u8) {
        self.px.blit_map(img, x, y, |v| 16 + pair * 4 + v);
    }

    pub fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, v: u8) {
        self.px.blit(&Image::new(w, h, v), x as i32, y as i32);
    }

    pub fn rgba(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(W * H * 4);
        let mut pal = [[0u8; 4]; 32];
        for (y, row) in self.px.px.chunks_exact(W).enumerate() {
            if let Some((_, p)) = self.palettes.iter().find(|p| p.0 == y) {
                for (to, c) in pal.iter_mut().zip(p) {
                    let [r, g, b] = l2_data::gfx::rgb(self.fade.apply(*c));
                    *to = [r, g, b, 255];
                }
            }
            if self.ham {
                let mut c = pal[0];
                for &v in row {
                    match v >> 4 & 3 {
                        0 => c = pal[v as usize & 15],
                        k => c[[2, 0, 1][k as usize - 1]] = (v & 15) * 17,
                    }
                    out.extend(c);
                }
                continue;
            }
            for &v in row {
                out.extend(if v == CLEAR { [0, 0, 0, 255] } else { pal[v as usize & 31] });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fades_end_at_their_goal() {
        for c in [0, 0x123, 0xfff, 0xf08] {
            assert_eq!(Fade::NONE.apply(c), c);
            assert_eq!(Fade::In(0).apply(c), 0);
            assert_eq!(Fade::ToBlack(0).apply(c), c);
            assert_eq!(Fade::ToBlack(15).apply(c), 0);
            assert_eq!(Fade::ToWhite(15).apply(c), 0xfff);
        }
        assert_eq!(Fade::ToBlack(3).apply(0x258), 0x025);
    }

    #[test]
    fn hold_and_modify_starts_each_line_anew() {
        let mut c = Canvas { ham: true, ..Default::default() };
        c.palettes[0].1[1] = 0x123;
        c.px.px[..5].copy_from_slice(&[1, 0x1f, 0x2e, 0x3d, 0]);
        let out = c.rgba();
        let want = [[0x11, 0x22, 0x33, 255], [0x11, 0x22, 0xff, 255], [0xee, 0x22, 0xff, 255], [0xee, 0xdd, 0xff, 255], [0, 0, 0, 255]];
        assert_eq!(out[..20], want.concat());
        c.px.px[W] = 0x1f;
        assert_eq!(c.rgba()[W * 4..][..4], [0, 0, 255, 255]);
    }

    #[test]
    fn palettes_change_at_their_line() {
        let mut c = Canvas::default();
        c.px.px.fill(1);
        let (mut a, mut b) = (BLACK, BLACK);
        (a[1], b[1]) = (0xf00, 0x00f);
        c.palettes = vec![(0, a), (100, b)];
        let out = c.rgba();
        assert_eq!(out.len(), W * H * 4);
        assert_eq!(out[99 * W * 4..][..4], [255, 0, 0, 255]);
        assert_eq!(out[100 * W * 4..][..4], [0, 0, 255, 255]);
    }
}
