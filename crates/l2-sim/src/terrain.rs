//! The map: cells of 16x8 pixels, the picture made of them and the bitmap of solid pixels.
//!
//! Digging and building change the picture and the solid bitmap, not the cells. Cells whose bit 31 is
//! set are drawn again from their tile when they are in view (`$2170`), so animated terrain grows back.

use crate::Sim;
use l2_data::level::CELLS;
use crate::planes;
use crate::prelude::*;

/// Words of one bitplane; the solid bitmap is the fifth plane (`$7e848`, `$9d448`).
pub const PLANE: usize = 0x3d80;
pub const SOLID: usize = 4 * PLANE;
/// Original address of the solid bitmap: stored pointers count from here.
pub const SOLID_AT: u32 = 0x9d448;
const ROWS: i32 = 672;

pub const REDRAW: u32 = 1 << 31;
pub const NOT_SOLID: u32 = 1 << 30;
/// Within hearing of an attractor.
pub const MUSIC: u32 = 1 << 29;
pub const STEEL: u32 = 1 << 28;

/// Flags of the sprite drawer `$10826`.
pub const DRAW: u16 = 0x8000;
pub const ERASE: u16 = 0xc000;

/// A sprite drawn into the picture at the end of the tick (list at `$d2f84`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stamp {
    pub x: i16,
    pub y: i16,
    /// Bank common to all styles, or -1-n for one of the terrain masks.
    pub anim: i16,
    pub frame: i16,
    pub flags: u16,
}

impl Sim {
    /// Offset in bytes of a pixel row (table `$d2244`), with the original's 16-bit wrap.
    pub fn row(&self, y: i16) -> i16 {
        if (0..ROWS).contains(&(y as i32)) { (y as i32 * self.cols as i32 * 2) as i16 } else { 0 }
    }

    /// Word index and bit of a pixel (`$9902`).
    pub fn ptr(&self, x: i16, y: i16) -> (i32, u16) {
        let at = ((x as u16 >> 4) * 2) as i16 + self.row(y);
        ((at >> 1) as i32, 0x8000 >> (x & 15))
    }

    pub fn word(&self, at: i32) -> u16 {
        match u32::try_from(SOLID as i32 + at) {
            Ok(i) => self.planes.read(i),
            // Below the picture lies the program.
            Err(_) => self.m.u((SOLID_AT as i32).wrapping_add(at.wrapping_mul(2)) as u32),
        }
    }

    pub fn bit(&self, at: i32, bit: u16) -> bool {
        self.word(at) & bit != 0
    }

    /// Whether a pixel is solid (`$9928`).
    pub fn solid(&self, x: i16, y: i16) -> bool {
        let (p, b) = self.ptr(x, y);
        self.bit(p, b)
    }

    /// Index of the cell at a pixel, as the program computes it.
    pub fn cell_at(&self, x: i16, y: i16) -> i32 {
        let row = (y as u16 >> 3) as i32;
        // The table of row offsets ($48(a5)) has 90 entries.
        let row = if row < 90 { row } else { 0 };
        row * self.cols as i32 + ((x as u16 & 0xfff0) as i16 as i32 >> 4)
    }

    pub fn cell(&self, x: i16, y: i16) -> u32 {
        usize::try_from(self.cell_at(x, y)).ok().and_then(|i| self.cells.get(i)).unwrap_or(0)
    }

    pub(crate) fn draw_all(&mut self) {
        (0..self.cols * self.rows).for_each(|i| self.draw_tile(i));
    }

    fn draw_tile(&mut self, i: usize) {
        let c = self.cells.get(i).unwrap_or(0);
        let tile = self.a.style.tiles.get((c & 0x3ff) as usize).copied().unwrap_or([0; 32]);
        let at = i / self.cols * 8 * self.cols + i % self.cols;
        for y in 0..8 {
            let mut solid = 0;
            for p in 0..4 {
                let w = tile[p * 8 + y];
                solid |= w;
                self.planes.write(planes::word_at(p, at + y * self.cols), w);
            }
            self.planes.write((SOLID + at + y * self.cols) as u32, if c & NOT_SOLID != 0 || self.hollow { 0 } else { solid });
        }
        self.changed = true;
    }

    /// Background cell: only where nothing solid covers it (`$2004`).
    fn draw_behind(&mut self, i: usize) {
        let tile = self.a.style.tiles.get((self.cells.get(i).unwrap_or(0) & 0x3ff) as usize).copied().unwrap_or([0; 32]);
        let at = i / self.cols * 8 * self.cols + i % self.cols;
        for y in 0..8 {
            let solid = self.planes.read((SOLID + at + y * self.cols) as u32);
            for p in 0..4 {
                let i = planes::word_at(p, at + y * self.cols);
                let w = self.planes.read(i);
                self.planes.write(i, w & solid | tile[p * 8 + y] & !solid);
            }
        }
        self.changed = true;
    }

    /// Draws changed cells in view (`$2170`): 22x24 cells from the scroll position.
    pub(crate) fn redraw(&mut self) {
        let (left, top) = ((self.scroll.0 >> 4) as i32, (self.scroll.1 as u16 >> 3) as i32);
        let mut behind = Vec::new();
        for y in top..top + 24 {
            for x in left..left + 22 {
                let i = y * self.cols as i32 + x;
                if i < 0 || i as usize >= self.cols * self.rows {
                    continue;
                }
                let i = i as usize;
                if self.cells.get(i).unwrap_or(0) & REDRAW != 0 {
                    self.cells.set(i, self.cells.get(i).unwrap_or(0) & !REDRAW);
                    if self.cells.get(i).unwrap_or(0) & NOT_SOLID != 0 { behind.push(i) } else { self.draw_tile(i) }
                }
            }
        }
        behind.into_iter().for_each(|i| self.draw_behind(i));
        if core::mem::take(&mut self.steel_hit) {
            for i in 0..self.cols * self.rows {
                if self.cells.get(i).unwrap_or(0) & (REDRAW | NOT_SOLID) == REDRAW {
                    self.cells.set(i, self.cells.get(i).unwrap_or(0) & !REDRAW);
                    self.draw_tile(i);
                }
            }
        }
    }

    /// The picture planes as the screen would show them with the view at another scroll position. Cells are
    /// drawn, and made solid, only in view, so a demo that is to end as planned leaves the simulation's own
    /// view alone and shows this instead.
    #[cfg(feature = "std")]
    pub fn picture(&self, scroll: (i16, i16)) -> Vec<u16> {
        let mut s = self.clone();
        s.scroll = scroll;
        s.redraw();
        s.planes.copy_to(&mut s.shown, 0, (4 * PLANE) as u32);
        s.shown
    }

    /// Applies the tick's drawing into the terrain (`$394`).
    pub(crate) fn flush_stamps(&mut self) {
        for s in core::mem::take(&mut self.stamps) {
            self.stamp(s);
        }
    }

    pub(crate) fn queue(&mut self, x: i16, y: i16, anim: i16, frame: i16, flags: u16) {
        self.stamps.push(Stamp { x, y, anim, frame, flags });
    }

    /// The sprite drawer `$10826` on surface 5, the level bitmap.
    pub(crate) fn stamp(&mut self, s: Stamp) {
        let a = self.a.clone();
        let (bank, anim) = if s.anim < 0 { (&a.masks, -(s.anim as i32) - 1) } else { (&a.common, s.anim as i32) };
        let Some(f) = bank.frame(anim as usize, s.frame as u16 as usize) else { return };
        let (x, y) = (s.x as i32 + f.dx as i32, s.y as i32 + f.dy as i32);
        let (right, bottom) = (self.cols as i32 * 16, self.rows as i32 * 8);
        // Clipping in whole words, as the blitter does; the numbers decide which steel is restored.
        let (mut cx, mut cy, mut cw, mut ch) = (x, y, f.w as i32, f.h as i32);
        if cy < 0 {
            ch += cy;
            cy = 0;
        }
        ch -= (cy + ch - bottom).max(0);
        if cx < 0 {
            let cut = -cx & !15;
            cw -= cut;
            cx += cut;
        }
        if cw <= 0 || ch <= 0 {
            return;
        }
        if cx + cw > right {
            cw -= (cx + cw - right) & !15;
            if cw <= 0 {
                return;
            }
            cw -= 16;
        }
        if s.flags == ERASE {
            self.restore_steel(cx, cy, cw, ch);
        }
        let (row, size) = (f.w / 16, f.w / 16 * f.h);
        let word = |k: usize| f.data.get(k).copied().unwrap_or_else(|| {
            f.mask.as_ref().and_then(|m| m.get(k - f.data.len())).copied().unwrap_or(0)
        });
        for j in 0..f.h {
            for i in 0..f.w {
                let (px, py) = (x + i as i32, y + j as i32);
                if px < 0 || py < 0 || px >= right || py >= bottom {
                    continue;
                }
                let (k, b) = (j * row + i / 16, 0x8000u16 >> (i % 16));
                let mask = f.mask.as_ref().map_or(f.data[k], |m| m[k]);
                if mask & b == 0 {
                    continue;
                }
                let (at, to) = (py as usize * self.cols + px as usize / 16, 0x8000u16 >> (px % 16));
                for p in 0..5 {
                    let i = planes::word_at(p, at);
                    let mut w = self.planes.read(i);
                    w &= !to;
                    if s.flags != ERASE && word(p * size + k) & b != 0 {
                        w |= to;
                    }
                    self.planes.write(i, w);
                }
            }
        }
        self.changed = true;
    }

    /// Steel and background cells under an erased area are drawn again (`$111f6`).
    fn restore_steel(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let mut cols = ((w + 15) >> 4) + (x & 15 != 0) as i32;
        let rows = ((h + 7) >> 3) + (y & 7 != 0) as i32;
        let mut x = x & !15;
        if x < 0 {
            x += 16;
            cols -= 1;
        }
        for j in 0..rows.max(0) {
            for i in 0..cols.max(0) {
                let at = ((y >> 3) + j) * self.cols as i32 + (x >> 4) + i;
                if let Ok(i) = usize::try_from(at) {
                    if self.cells.get(i).unwrap_or(0) & (NOT_SOLID | STEEL) != 0 {
                        self.cells.or_at(i, REDRAW);
                        self.steel_hit = true;
                    }
                }
            }
        }
    }

    /// Empties the outermost cells (`$cfc8`).
    pub(crate) fn clear_border(&mut self) {
        let (c, r) = (self.cols, self.rows);
        for x in 0..c {
            for y in [0, 1, r - 2, r - 1] {
                self.cells.set(y * c + x, 0);
            }
        }
        for y in 0..r {
            self.cells.set(y * c, 0);
            self.cells.set(y * c + c - 1, 0);
        }
        debug_assert!(self.cells.len() == CELLS);
    }
}
