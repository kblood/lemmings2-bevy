//! Swinging ropes and chains (`$cda90`, positions of their links from `$cdb1c`), moved by the fan.

use crate::{Sim, mem::SWINGS};

const LINKS_AT: u32 = 0xcdb1c;
const HEAD: u32 = 0x1c;
const BLOCK: u32 = 0x140;

impl Sim {
    /// `$2c56`: `n` links hanging from a point; `part` is the first link's part in the object record.
    pub(crate) fn swing_init(&mut self, id: i16, x: i16, y: i16, n: i16, part: u32) {
        let (s, b) = (SWINGS + id as u32 * HEAD, LINKS_AT + id as u32 * BLOCK);
        if id >= 5 {
            return;
        }
        let len = n * 12;
        self.m.setl(s + 0x18, part);
        self.m.set(s + 0x12, n);
        self.m.set(s + 0x10, self.m.sb(0x2ea4, n));
        for (o, v) in [(0xe, 0), (0, x), (2, y), (4, x + len), (6, y + 12 + len), (8, x - len), (0xa, y + 12), (0x16, 8)] {
            self.m.set(s + o, v);
        }
        self.m.set(b + 0x1a, 4);
        self.m.set(b + 0x18, 0);
    }

    /// Once a tick (`$2d34`).
    pub(crate) fn run_swings(&mut self) {
        let count = self.swings.min(5) as u32;
        for id in 0..count {
            // $d0ec: the fan sets how wide it swings.
            let s = SWINGS + id * HEAD;
            let wide = self.wind(self.m.w(s), self.m.w(s + 2) - 0x26).side() >> 3;
            self.m.set(s + 0x14, (wide as i16).min(0x43) + 4);
            // The middle part of the object shows the strength.
            let p = self.m.l(s + 0x18) - 0x18;
            let f = self.m.u(LINKS_AT + id * BLOCK + 0x1a) >> 3;
            self.m.set(p + 6, f as i16);
            let g = self.m.u(p + 4) | 0x800;
            self.m.set(p + 4, g as i16);
        }
        for id in 0..count {
            self.run_swing(SWINGS + id * HEAD, LINKS_AT + id * BLOCK);
        }
    }

    fn run_swing(&mut self, s: u32, head: u32) {
        let mut wide = self.m.w(head + 0x1a);
        if wide != self.m.w(s + 0x14) {
            if self.m.add(s + 0x16, -1) == 0 {
                wide = if wide > self.m.w(s + 0x14) { wide - 2 } else { (wide + 8).min(0x43) };
                self.m.set(s + 0x16, 8);
            }
            self.m.set(head + 0x1a, wide);
            self.m.set(head + 0x18, (wide - 4) as u16 as i16 >> 5);
        }
        let turn = self.m.w(head + 0x18) * 2 + self.m.w(s + 0x10);
        let phase = (self.m.add(s + 0xe, -turn) as u16 >> 1) as i16;
        let (mut x, mut y, mut a) = (self.m.w(head + 4), self.m.w(head + 6), self.m.w(head + 0x16));
        let mut part = self.m.l(s + 0x18);
        let (bx, by) = (self.m.w(s), self.m.w(s + 2));
        for i in 0..self.m.w(s + 0x12).clamp(1, 9) {
            let e = head + 0x20 + i as u32 * 0x20;
            let wave = self.m.sb(0x38308, (i * 8 + phase) & 0xff);
            if (-15..=15).contains(&wave) {
                let v = self.m.l(e - 8);
                self.m.setl(e + 0x18, v);
            }
            let step = |a: i16| (self.m.w(0x2eae + a as u32), self.m.w(0x2eb0 + a as u32));
            let (dx, dy) = step(a);
            a = i.wrapping_shl(self.m.w(e + 0x18) as u32) + self.m.w(e + 0x1a);
            a = (((a as i32 * wave as i32) as i16 >> 6) + 4) & 0x1fc;
            let (ex, ey) = step(a);
            (x, y) = (x + dx + ex, y + dy + ey);
            self.m.set(e + 0x16, a);
            for o in [0xc, 0xe, 0x10, 0x12] {
                let v = self.m.w(e + o + 2);
                self.m.set(e + o, v);
            }
            self.m.set(e + 0x14, a >> 3);
            let (px, py) = ((x >> 7) + bx, (y >> 7) + by);
            let speed = (x - self.m.w(e + 4), y - self.m.w(e + 6));
            for (o, v) in [(8, speed.0), (0xa, speed.1), (4, x), (6, y), (0, px), (2, py)] {
                self.m.set(e + o, v);
            }
            for (o, v) in [(0, px), (2, py), (6, a >> 3)] {
                self.m.set(part + o, v);
            }
            part += 8;
        }
    }

    /// The link a lemming can catch hold of, if any, and the number of its swing (`$2ba4`).
    pub(crate) fn find_swing(&mut self, x: i16, y: i16, lemming: u32) -> Option<(u32, i16)> {
        for id in 0..self.swings.min(5) as u32 {
            let s = SWINGS + id * HEAD;
            if x < self.m.w(s + 8) || y < self.m.w(s + 0xa) || x > self.m.w(s + 4) || y > self.m.w(s + 6) {
                continue;
            }
            let wide = self.m.w(s + 0x14) >> 4;
            for i in 0..self.m.w(s + 0x12).max(1) as u32 {
                let e = LINKS_AT + id * BLOCK + 0x20 + i * 0x20;
                let (ex, ey) = (self.m.w(e), self.m.w(e + 2));
                if (ex + 5 - wide..=ex + 11 + wide).contains(&x) && (ey + 10..=ey + 22).contains(&y) {
                    self.m.setl(e + 0x1c, lemming);
                    return Some((e, id as i16));
                }
            }
        }
        None
    }
}
