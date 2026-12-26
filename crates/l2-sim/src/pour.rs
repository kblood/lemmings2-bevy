//! Poured sand, glue and water: single pixels that run downhill and settle (`$fdb2`).
//!
//! Source: 0 drops, 2 direction, 4 rule table, then drops of x, y, terrain address, bit, direction.

use crate::{Sim, mem::*, terrain::{PLANE, SOLID, SOLID_AT}};

impl Sim {
    pub(crate) fn pour_blocked(&self, x: i16, y: i16) -> bool {
        self.solid(x, y)
    }

    pub(crate) fn put_drop(&mut self, at: u32, x: i16, y: i16, dir: i16) {
        let (p, bit) = self.ptr(x, y);
        self.m.set(at, x);
        self.m.set(at + 2, y);
        self.m.setl(at + 4, SOLID_AT.wrapping_add((p * 2) as u32));
        self.m.set(at + 8, bit as i16);
        self.m.set(at + 10, dir);
    }

    /// Gives a new pourer one of the four sources (`$a398`); `rules` is the table of its liquid.
    pub(crate) fn new_source(&mut self, dir: i16, rules: u32) -> Option<u32> {
        let s = (0..4).map(|i| POURS + i * POUR_SIZE).find(|&s| self.m.l(s) == 0)?;
        self.m.set(s, 0);
        self.m.set(s + 2, dir);
        self.m.setl(s + 4, rules);
        Some(s)
    }

    pub(crate) fn run_pours(&mut self) {
        for s in (0..4).map(|i| POURS + i * POUR_SIZE) {
            let n = self.m.w(s);
            if n == 0 {
                continue;
            }
            let rules = self.m.l(s + 4);
            let mut moving = 0;
            for i in 0..(n as u16 as u32).min(80) {
                let d = s + 8 + i * 12;
                if self.m.w(d) != 0 {
                    moving += (self.run_drop(d, rules) && self.run_drop(d, rules)) as u32;
                    if self.m.w(d) != 0 {
                        self.drops.push((self.m.w(d), self.m.w(d + 2)));
                    }
                }
            }
            if moving == 0 {
                self.m.setl(s, 0);
            }
        }
    }

    /// One pixel of movement by the rule for its surroundings; false when it settles or leaves.
    fn run_drop(&mut self, d: u32, rules: u32) -> bool {
        let (mut x, mut y, mut dir) = (self.m.w(d), self.m.w(d + 2), self.m.w(d + 10));
        let mut bit = self.m.u(d + 8);
        let mut p = (self.m.l(d + 4).wrapping_sub(SOLID_AT) as i32) >> 1;
        let row = self.cols as i32;
        let right = if bit == 1 { (p + 1, 0x8000) } else { (p, bit >> 1) };
        let left = if bit == 0x8000 { (p - 1, 1) } else { (p, bit << 1) };
        let near = [(right, 0), (right, row), ((p, bit), row), (left, row), (left, 0)];
        let i = near.iter().enumerate().map(|(k, &((q, b), r))| (self.bit(q + r, b) as u32) << k).sum::<u32>();
        // The rule tables are lists of branches in the program: 32 for each direction.
        let at = rules + (i + if dir < 0 { 0 } else { 32 }) * 4;
        let disp = if self.m.b(at + 1) == 0 { self.m.w(at + 2) as i32 } else { self.m.b(at + 1) as i8 as i32 };
        let rule = (at as i32 + 2 + disp) as u32;
        if matches!(rule, 0x10252 | 0x10266) {
            dir = -dir;
        }
        let on = match rule {
            0x10244 => {
                y += 1;
                p += row;
                y < self.bottom
            }
            0x10252 | 0x10254 => {
                (p, bit) = left;
                x -= 1;
                x >= self.limit_left
            }
            0x10266 | 0x10268 => {
                (p, bit) = right;
                x += 1;
                x < self.right
            }
            _ => {
                self.drops.push((x, y));
                self.set_word_pixel(p, bit);
                // The program is left with the mask of the pixel in this register.
                dir = !bit as i16;
                false
            }
        };
        for (o, v) in [(0, if on { x } else { 0 }), (2, y), (8, bit as i16), (10, dir)] {
            self.m.set(d + o, v);
        }
        self.m.setl(d + 4, SOLID_AT.wrapping_add((p * 2) as u32));
        on
    }

    /// A solid pixel in colour 4 (`$1027e`, `$46e4`).
    fn set_word_pixel(&mut self, p: i32, bit: u16) {
        for k in 0..5 {
            if let Ok(i) = usize::try_from((k * PLANE) as i32 + p) {
                if k * PLANE == SOLID || k == 2 {
                    self.planes.update(i, |w| w | bit)
                } else {
                    self.planes.update(i, |w| w & !bit)
                }
            }
        }
        self.changed = true;
    }

    pub(crate) fn set_pixel(&mut self, x: i16, y: i16) {
        let (p, b) = self.ptr(x, y);
        self.set_word_pixel(p, b);
    }
}
