//! Objects: building them into the map (`$c34a`), their animation (`$c7f0`) and timing (`$c928`).
//!
//! Record: part count, size, kind, eight data words, then parts of x, y, graphic, frame.

use crate::{Bank, Bob, Mode, Sim, Sprite, mem::*, terrain::REDRAW};
use crate::prelude::*;

const PARTS: u32 = 0x16;
/// Graphic word: draw the animation frame again although it does not run by itself.
const SHOW: u16 = 0x800;
const RUNS: u16 = 0x1000;
const SPRITE: u16 = 0x2000;
const COMMON: u16 = 0x4000;
const BITS_ONLY: u16 = 0x8000;

impl Sim {
    pub(crate) fn build_objects(&mut self) {
        let (style, level) = (self.a.style.clone(), self.level.clone());
        self.m.clear(OBJECTS, LINKS + 0x180 - OBJECTS);
        let (mut at, mut links, mut last) = (OBJECTS, 0u32, 0u32);
        for p in level.placements.iter().filter(|p| p.kind >= 0) {
            // Unlike the program, ignore missing types; the 124 levels have none.
            let Some(o) = style.objects.get(p.kind as usize) else { continue };
            let rec = at;
            self.m.set(rec + 4, o.kind as i16);
            for (i, v) in o.data.iter().enumerate() {
                self.m.set(rec + 6 + i as u32 * 2, *v);
            }
            at += PARTS;
            let (mut across, mut down, mut x, mut y) = (p.across, p.down, p.x, p.y);
            let mut i = 0;
            while i < o.parts.len() {
                if at + 12 > LINKS {
                    break;
                }
                let q = o.parts[i];
                i += 1;
                if q.flags & 0x8000 == 0 {
                    x = p.x;
                }
                x += q.dx;
                if q.flags & 0x4000 == 0 {
                    y = p.y + q.dy;
                } else if q.flags & 0x2000 == 0 {
                    y += q.dy;
                }
                for (k, v) in [x, y, q.graphic as i16, 0].into_iter().enumerate() {
                    self.m.set(at + k as u32 * 2, v);
                }
                at += 8;
                self.m.add(rec, 1);
                if q.graphic & SPRITE == 0 {
                    let one = Default::default();
                    let (w, h, frame) = match style.anims.get((q.graphic & 0xff) as usize) {
                        _ if q.graphic == BITS_ONLY => (1, 1, &one),
                        Some(a) if !a.frames.is_empty() => (a.w, a.h, &a.frames[0]),
                        _ => (0, 0, &one),
                    };
                    for k in 0..w * h {
                        let mut link = 0;
                        if q.flags & 0x400 != 0 {
                            link = last;
                        } else if q.flags & 0x800 != 0 && links < 64 {
                            last = links << 22;
                            self.m.setl(LINKS + links * 6, rec);
                            self.m.set(LINKS + links * 6 + 4, (q.flags & 0xff) as i16);
                            links += 1;
                            link = last;
                        }
                        let cell = ((y >> 3) as i32 + (k / w) as i32) * self.cols as i32 + (x >> 4) as i32 + (k % w) as i32;
                        if let Ok(i) = usize::try_from(cell) {
                            self.cells.update(i, |c| {
                                let v = if q.graphic == BITS_ONLY { c } else { REDRAW | frame[k] as u32 };
                                v | q.bits | link
                            });
                        }
                    }
                }
                if q.flags & 0x2000 != 0 {
                    across -= 1;
                    if across >= 0 {
                        i -= 1;
                        continue;
                    }
                }
                if q.flags & 0x1000 != 0 {
                    x = p.x;
                    if q.flags & 0x2000 != 0 {
                        y += q.dy;
                    }
                    across = p.across;
                    down -= 1;
                    if down >= 0 {
                        i -= 1;
                    }
                }
            }
            self.m.set(rec + 2, (at - rec) as i16);
        }
        self.init_objects();
    }

    fn part(&self, rec: u32, i: i32, field: u32) -> u32 {
        rec.wrapping_add(PARTS).wrapping_add((i * 8) as u32).wrapping_add(field)
    }

    /// Starting state per kind (`$c51c`).
    fn init_objects(&mut self) {
        (self.swings, self.entrances, self.pourers) = (0, 0, 0);
        self.m.clear(SWITCHES, 128);
        let mut unpaired = 0;
        let mut r = OBJECTS;
        while self.m.w(r) != 0 {
            let n = self.m.w(r);
            let (x, y) = (self.m.w(r + 0x16), self.m.w(r + 0x18));
            match self.m.w(r + 4) {
                0 => {
                    let p = r + 0x36;
                    let (x, y) = (self.m.w(p), self.m.w(p + 2) - 12);
                    let id = self.swings;
                    #[cfg(not(feature = "classic"))]
                    self.swing_init(id, x, y, n - 4, p);
                    self.m.set(r + 6, id);
                    self.swings += 1;
                }
                k @ (1 | 7) => {
                    // The track of a movable cannon: its right end is found from equal graphics.
                    let (a, b) = if k == 1 { (0xc, 0x1c) } else { (0x10, 0x30) };
                    self.m.set(r + 6, x + a);
                    let mut p = r + 0x1e;
                    let d = self.m.w(p + 5);
                    loop {
                        p += 8;
                        if self.m.w(p + 5) != d {
                            break;
                        }
                    }
                    let end = self.m.w(p) - b;
                    self.m.set(r + 8, end);
                    self.m.set(r + 0xc, 0);
                    if k == 1 {
                        self.m.set(r + 0xa, 0);
                    }
                }
                2 if self.entrances < 4 => {
                    let e = ENTRANCES + self.entrances as u32 * 8;
                    self.entrances += 1;
                    let (dx, dy) = (self.m.w(r + 6), self.m.w(r + 8));
                    self.m.set(e, x + dx);
                    self.m.set(e + 2, y + dy);
                    self.m.setl(e + 4, r + PARTS);
                    let g = self.m.u(r + 0x1a) & 0xff;
                    self.hatch_frames = self.a.style.anims.get(g as usize).map_or(1, |a| a.frames.len() as i16);
                }
                4 | 9 => self.m.set(r + 6, 0),
                10 => {
                    self.m.set(r + 6, 1);
                    self.m.set(r + 0x10, 1);
                }
                12 => {
                    if self.m.w(r + 0xc) & 2 != 0 {
                        self.m.set(r + 6, 0);
                    } else if let Some(s) = self.free_switch() {
                        self.m.setl(s, r);
                        self.m.setb(r + 6, 0xff);
                    }
                }
                13 if self.pourers < 32 => {
                    let id = self.pourers;
                    self.m.set(r + 6, id);
                    self.m.set(r + 8, 0);
                    self.pourers += 1;
                }
                14 => {
                    if unpaired != 0 {
                        self.m.setl(r + 0xc, unpaired);
                        self.m.setl(unpaired + 0xc, r);
                        unpaired = 0;
                    } else {
                        unpaired = r;
                    }
                    self.m.add(r + 8, x);
                    self.m.add(r + 0xa, y);
                    self.m.set(r + 6, 0);
                }
                15 => {
                    if let Some(s) = self.free_switch() {
                        self.m.setl(s, r);
                        self.m.add(r + 8, x);
                        self.m.add(r + 0xa, y);
                        self.m.set(r + 0xc, 0);
                        self.m.setb(r + 6, 0xff);
                        self.m.set(POURS, 0);
                        self.m.set(POURS + 2, 1);
                        self.m.setl(POURS + 4, 0xfe44);
                    }
                }
                _ => {}
            }
            r = r.wrapping_add(self.m.u(r + 2) as u32);
        }
    }

    fn free_switch(&self) -> Option<u32> {
        (0..32).map(|i| SWITCHES + i * 4).find(|&a| self.m.l(a) == 0)
    }

    /// Runs all animations and lists the sprites to show (`$c7f0`).
    pub(crate) fn animate(&mut self) {
        self.sprites.clear();
        for left in (0..self.ticks).rev() {
            let mut r = OBJECTS;
            while self.m.w(r) != 0 {
                for i in 0..self.m.w(r) as i32 {
                    let p = self.part(r, i, 0);
                    self.animate_part(p, left == 0);
                }
                r = r.wrapping_add(self.m.u(r + 2) as u32);
            }
        }
    }

    fn animate_part(&mut self, p: u32, show: bool) {
        let (x, y, g, mut f) = (self.m.w(p), self.m.w(p + 2), self.m.u(p + 4), self.m.w(p + 6));
        if g == BITS_ONLY {
            return;
        }
        let n = self.part_frames(g);
        if g & SPRITE != 0 {
            if g & RUNS != 0 && !self.paused {
                f = if f + 1 == n { 0 } else { f + 1 };
                self.m.set(p + 6, f);
            }
            if show {
                let bank = if g & COMMON != 0 { Bank::Common } else { Bank::Style };
                self.sprites.push(Sprite { bank, x, y, anim: g & 0xff, frame: f });
            }
            return;
        }
        if g & RUNS != 0 {
            if !self.paused {
                f += 1;
            }
        } else if g & SHOW != 0 {
            self.m.set(p + 4, (g & !SHOW) as i16);
        } else {
            return;
        }
        if f == n {
            f = 0;
        }
        self.m.set(p + 6, f);
        let style = self.a.style.clone();
        let Some(a) = style.anims.get((g & 0xff) as usize) else { return };
        let Some(cells) = a.frames.get(f as usize) else { return };
        for (k, tile) in cells.iter().enumerate() {
            let at = ((y >> 3) as i32 + (k / a.w) as i32) * self.cols as i32 + (x >> 4) as i32 + (k % a.w) as i32;
            if let Ok(i) = usize::try_from(at) {
                self.cells.update(i, |c| (c | REDRAW) & 0xffff_fc00 | *tile as u32);
            }
        }
    }

    fn part_frames(&self, g: u16) -> i16 {
        let i = (g & 0xff) as usize;
        let n = match (g & SPRITE != 0, g & COMMON != 0) {
            (true, true) => self.a.common.anims.get(i).map(Vec::len),
            (true, false) => self.a.style.sprites.anims.get(i).map(Vec::len),
            _ => self.a.style.anims.get(i).map(|a| a.frames.len()),
        };
        n.unwrap_or(1) as i16
    }

    /// Moves the parts of an object by `step` frames and returns the last part's frame (`$cc86`,
    /// `$ccc0`). Past either end, frame 0 comes next.
    fn advance(&mut self, r: u32, step: i16, sprites_only: bool) -> i16 {
        let mut f = 0;
        for i in 0..self.m.w(r) as i32 {
            let p = self.part(r, i, 0);
            let g = self.m.u(p + 4);
            if g == BITS_ONLY {
                continue;
            }
            f = self.m.w(p + 6);
            if g & SPRITE == 0 {
                if sprites_only {
                    continue;
                }
                self.m.set(p + 4, (g | SHOW) as i16);
            }
            f += step;
            if f <= 0 || f == self.part_frames(g) {
                f = 0;
            }
            self.m.set(p + 6, f);
        }
        f
    }

    /// Timing of everything linked to the map, once a tick (`$c928`).
    pub(crate) fn run_objects(&mut self) {
        for i in 0..64 {
            let (r, kind) = (self.m.l(LINKS + i * 6), self.m.w(LINKS + i * 6 + 4));
            if r == 0 {
                continue;
            }
            if self.m.w(r + 0x1c) == self.m.w(r + 0x12) && self.m.w(r + 0x14) != 0 {
                self.sound(self.m.w(r + 0x14));
            }
            match kind {
                1 | 4 => {
                    if self.m.w(r + 0xc) == 0 {
                    } else if self.m.w(r + 0xa) == 0 {
                        self.hollow = false;
                        if self.advance(r, 1, true) == 0 {
                            self.m.set(r + 0xc, 0);
                        }
                    } else {
                        let left = self.m.add(r + 0xa, -1);
                        if kind == 1 {
                            let p = self.part(r, self.m.w(r) as i32 - 1, 0);
                            let (x, y) = (self.m.w(p) + 1, self.m.w(p + 2) + 14);
                            self.bobs.push(Bob { x, y, anim: 0x14, frame: left & 7 });
                        }
                    }
                }
                6 => {
                    if self.m.w(r + 6) != 0 {
                        self.hollow = false;
                        let f = self.advance(r, 1, false);
                        if f == 0 {
                            self.m.set(r + 6, 0);
                        } else if self.m.w(r + 0x14) == 0x25 && f == self.m.w(r + 0x12) {
                            self.sound(0x25);
                        }
                    }
                }
                7 => self.run_swinger(r),
                9 => {
                    if self.m.w(r + 6) != 0 {
                        self.hollow = false;
                        let f = self.advance(r, 1, false);
                        if self.m.w(r + 0xc) & 2 != 0 && f == 0 {
                            self.m.set(r + 6, 0);
                        }
                    }
                }
                11 | 12 => {
                    if self.m.w(r + 6) != 0 && self.advance(r, 1, false) == 0 {
                        self.m.set(r + 6, 0);
                    }
                }
                13 => self.run_pourer(r),
                _ => {}
            }
        }
    }

    /// Kind 7: runs up, moves to and fro between two frames for 20 ticks, runs down (`$cbb6`).
    fn run_swinger(&mut self, r: u32) {
        let (low, high) = (self.m.w(r + 0xa), self.m.w(r + 0xc));
        match self.m.w(r + 6) {
            2 => {
                self.hollow = false;
                self.m.set(r + 0x10, 1);
                let f = self.advance(r, 1, false);
                if f == 0 {
                    self.m.set(r + 6, 1);
                } else if f >= low {
                    self.m.set(r + 6, 3);
                    self.m.set(r + 8, 0x14);
                }
            }
            3 => {
                let dir = self.m.w(r + 0x10);
                let f = self.advance(r, dir, false);
                if self.m.add(r + 8, -1) == 0 {
                    self.m.set(r + 6, 4);
                } else if f < low || f > high {
                    self.m.set(r + 0x10, -dir);
                    self.advance(r, -dir, false);
                }
            }
            4 => {
                self.hollow = false;
                self.m.set(r + 0x10, 1);
                if self.advance(r, 1, false) == 0 {
                    self.m.set(r + 6, 1);
                }
            }
            5 => {
                self.hollow = true;
                self.m.set(r + 0x10, -1);
                let f = self.advance(r, -1, false);
                if f == 0 || f < low {
                    self.m.set(r + 6, 2);
                } else if f <= high {
                    self.m.set(r + 6, 3);
                    self.m.set(r + 8, 0x14);
                }
            }
            _ => {}
        }
    }

    /// Kind 13: adds two drops to its stream each tick while it is open (`$c9ee`).
    fn run_pourer(&mut self, r: u32) {
        let mut source = self.m.w(r + 0xc);
        if self.lems.is_empty() || self.m.b(r + 6) == 0 || source < 0 {
            return;
        }
        let mut s = POURS + source as u32 * POUR_SIZE;
        let mut n = self.m.w(s);
        if n == 0x4e {
            source = match (0..4).find(|&i| self.m.l(POURS + i * POUR_SIZE) == 0) {
                Some(i) => i as i16,
                None => return,
            };
            s = POURS + source as u32 * POUR_SIZE;
            n = 0;
            self.m.set(s, 0);
            self.m.set(s + 2, 1);
            self.m.setl(s + 4, 0xfe44);
            self.m.set(r + 0xc, source);
        }
        let (x, y) = (self.m.w(r + 8), self.m.w(r + 0xa));
        for k in 0..2 {
            let y = y - k as i16;
            if self.pour_blocked(x, y) {
                if n == 0 {
                    self.m.setl(s, 0);
                }
                return;
            }
            self.put_drop(s + 8 + (n as u32 + k) * 12, x, y, 1);
        }
        self.m.set(s, n + 2);
    }

    /// Holding or clicking the mouse button on a cannon, catapult or switch (`$c05a`).
    pub(crate) fn touch_object(&mut self, clicked: bool) {
        // The cell the mouse was over in the pass before (`$ad8` runs after the clicks).
        let c = usize::try_from(self.pointed).ok().and_then(|i| self.cells.get(i)).unwrap_or(0);
        if self.paused || self.a.classic() || c & 0x1800 != 0x1800 {
            return;
        }
        if self.mode == Mode::Fast {
            self.mode = Mode::Normal;
        }
        self.fast = false;
        self.ticks = 1;
        let link = LINKS + (c >> 22 & 63) * 6;
        let (r, kind) = (self.m.l(link), self.m.w(link + 4));
        let n = self.m.w(r) as i32;
        let end = self.part(r, n - 1, 0);
        let (step, limit, wheels) = match kind {
            0 => (-1, r + 6, 1),
            1 => (1, r + 8, 1),
            3 => (-1, r + 6, 2),
            4 => (1, r + 8, 2),
            14 if clicked => return self.release_swing(self.m.w(r + 6)),
            _ => return,
        };
        if self.m.w(limit) == self.m.w(end) {
            return;
        }
        for i in 1..=n - 2 - wheels {
            let p = self.part(r, i, 0);
            let f = (self.m.w(p + 6) + step) & 7;
            self.m.set(p + 6, f);
            let g = self.m.u(p + 4) | SHOW;
            self.m.set(p + 4, g as i16);
        }
        for i in n - wheels..n {
            let p = self.part(r, i, 0);
            self.m.add(p, step);
        }
    }

    /// Lets the lemmings on a swing go, one from each link (`$c278`).
    fn release_swing(&mut self, swing: i16) {
        self.sound(0x2f);
        let mut done = Vec::new();
        for i in 0..self.lems.len() {
            let mut l = self.lems[i];
            if l.state != 0x4f || l.v2c != swing || done.contains(&l.long28()) {
                continue;
            }
            let link = l.long28();
            done.push(link);
            self.enter(&mut l, 0x41);
            let (vx, vy) = (self.m.w(link + 8) >> 7, self.m.w(link + 0xa) >> 7);
            self.set_velocity(&mut l, vx, vy);
            self.lems[i] = l;
            self.sound(0x1c);
        }
    }
}
