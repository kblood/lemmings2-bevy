//! What a lemming touches after its step: the edge of the map, exits, traps, water (`$99f2`).

use crate::{Sim, lem::*, mem::*};

/// States that ignore the terrain switch of kind 2 cells are listed in the program at `$447c`.
const ICE_IMMUNE: u32 = 0x447c;

impl Sim {
    pub(crate) fn contact(&mut self, l: &mut Lem) {
        let (x, y) = (l.nx, l.ny);
        if x <= self.limit_left || y <= self.limit_top || x >= self.right || y >= self.bottom {
            self.enter(l, -1);
            return self.sound(0xb);
        }
        if l.state == 0x5e || l.state == 0x42 {
            return;
        }
        if self.a.classic() {
            // Blockers turn the others round ($9f4e).
            let at = STEER + (y as u16 as u32 >> 2) * STEER_ROW + (x as u16 as u32 >> 2);
            match self.m.b(at) {
                1 => l.dir = -1,
                2 => l.dir = 1,
                _ => {}
            }
        }
        let c = self.cell(x, y);
        if c & crate::terrain::MUSIC != 0 && l.state == 0 {
            l.v28 += 1;
            if (self.random() & 0x7f) as i16 - l.v28 <= 0 {
                return self.enter(l, 0x43);
            }
        }
        if c & 0x1800 == 0 || !self.exact(c, x, y) {
            return;
        }
        let link = c >> 22 & 63;
        match c & 0x1800 {
            0x1000 => self.touch_liquid(l, link),
            0x800 => {
                if matches!(l.state, 0x5f | 0x7e..=0x80) {
                    return;
                }
                let r = self.m.l(LINKS + link * 6);
                let kind = self.m.w(LINKS + link * 6 + 4);
                if r != 0 {
                    self.touch_kind(l, r, kind);
                }
            }
            _ => {}
        }
    }

    /// Some cells react only near one of their pixels (`$9aaa`).
    fn exact(&self, c: u32, x: i16, y: i16) -> bool {
        let near = match c >> 20 & 3 {
            0 => return true,
            1 => 0,
            2 => 2,
            _ => 4,
        };
        let (px, py) = ((c >> 13 & 15) as i16 + (x & !15), (c >> 17 & 7) as i16 + (y & !7));
        (x - px).abs() <= near && (y - py).abs() <= near
    }

    fn touch_liquid(&mut self, l: &mut Lem, link: u32) {
        match link {
            0 => {
                if !(0x50..=0x5b).contains(&l.state) {
                    self.enter(l, 0x50);
                }
            }
            1 => {
                // $43de
                if l.state == 0xb || l.state == 0x26 {
                    return;
                }
                let swim = if l.can(1) { 0xc } else { 0x5d };
                if l.state != swim {
                    self.splash(l.nx, l.ny);
                    self.enter(l, swim);
                }
            }
            2 => {
                // $4424
                if core::mem::take(&mut self.basher) {
                    return;
                }
                if (0..34).any(|i| self.m.w(ICE_IMMUNE + i * 2) == l.state) {
                    return;
                }
                let slide = if l.can(7) { 0xa } else { 0x6f };
                if l.state != slide {
                    self.enter(l, slide);
                }
            }
            _ => {}
        }
    }

    fn touch_kind(&mut self, l: &mut Lem, r: u32, kind: i16) {
        let a = r + 6;
        match kind {
            2 | 5 => {
                // A trap that waits for a lemming on one spot of its last (or last but one) part.
                let (state, back, dx, dy, wait) = if kind == 2 { (0x5c, 1, 8, 0x18, 0x2e) } else { (0x6e, 2, 0x18, 8, 0x34) };
                if l.state == state || (0x43..=0x4d).contains(&l.state) {
                    return;
                }
                let p = r + 0x16 + (self.m.w(r) - back) as u32 * 8;
                if self.m.w(p) + dx != l.nx || self.m.w(p + 2) + dy != l.ny || self.m.w(a + 6) != 0 {
                    return;
                }
                self.enter(l, state);
                if !self.ok {
                    return;
                }
                if kind == 5 {
                    l.nx -= 1;
                }
                l.set_long28(a);
                l.set_long2c(p);
                self.m.setb(a + 6, 0xff);
                self.m.set(a + 4, wait);
            }
            6 => {
                if self.m.w(a) == 0 {
                    self.m.setb(a, 0xff);
                    l.stat |= stat::TAKEN;
                    self.enter(l, -1);
                }
            }
            7 => match self.m.w(a) {
                4 => self.m.set(a, 5),
                1 => self.m.set(a, 2),
                3 => {
                    self.m.set(a + 2, 0x14);
                    self.enter(l, self.m.w(a + 8));
                }
                _ => {}
            },
            8 => {
                let f = self.m.w(r + 0x1c);
                let state = self.m.w(a + 4);
                if l.state != state && f >= self.m.w(a) && f <= self.m.w(a + 2) {
                    self.enter(l, state);
                }
            }
            9 => {
                if l.state == 0x19 {
                    return;
                }
                let how = self.m.w(a + 6);
                if how & 2 != 0 {
                    if self.m.w(a) != 0 {
                        return;
                    }
                    self.m.setb(a, 0xff);
                } else if self.m.w(a) == 0 {
                    return;
                }
                let vx = self.m.w(a + 2);
                self.set_velocity(l, if how & 1 == 0 && l.dir < 0 { -vx } else { vx }, self.m.w(a + 4));
                self.enter(l, 0x41);
            }
            10 => self.press_switch(l, a),
            11 => {
                // A trampoline ($9dcc).
                if self.m.w(a) != 0 {
                    return;
                }
                match l.state {
                    1 | 9 | 0x41 => {}
                    0x40 => {
                        self.enter(l, 1);
                        self.set_velocity(l, l.dir * 2, 3);
                    }
                    _ => return,
                }
                self.m.setb(a, 0xff);
                let (n, vy) = match l.nx & 15 {
                    0 | 1 | 14 | 15 => (1, -4),
                    2..=4 | 11..=13 => (2, -5),
                    _ => (2, -6),
                };
                self.set_velocity(l, l.v28 + l.dir * n, vy);
            }
            12 => {
                // Teleporter ($9d82).
                if l.state == 0x81 || self.m.w(a) != 0 {
                    return;
                }
                self.enter(l, 0x81);
                if !self.ok {
                    return;
                }
                let b = self.m.l(a + 6) + 6;
                self.m.setb(a, 0xff);
                self.m.setb(b, 0xff);
                (l.v28, l.v2a) = (self.m.w(b + 2), self.m.w(b + 4));
                self.sound(0x2c);
            }
            _ => {}
        }
    }

    fn press_switch(&mut self, l: &mut Lem, a: u32) {
        if self.m.w(a + 2) != 0 {
            return;
        }
        self.enter(l, 0x82);
        if !self.ok {
            return;
        }
        self.m.setb(a + 2, 0xff);
        l.set_long28(a);
        let r = self.m.l(SWITCHES + self.m.u(a) as u32 * 4);
        if r == 0 {
            return;
        }
        let on = !self.m.w(r + 6);
        self.m.set(r + 6, on);
        let g = self.m.w(r + if on != 0 { 0x10 } else { 0xe });
        self.m.set(r + 0x1a, g);
        self.m.set(r + 0x1c, 0);
        self.sound(0x2a);
    }
}
