//! What each state does in a tick, `$4d64`-`$6380`. True: the new position counts and the lemming
//! touches things there (`$4c3e`); false: it stays where it was (`$4c4a`).

use crate::{Sim, lem::*, terrain::{DRAW, ERASE}};

impl Sim {
    fn dies(&mut self, l: &mut Lem) -> bool {
        self.enter(l, -1);
        false
    }

    /// Falls when there is nothing underfoot.
    fn next_frame(&mut self, l: &mut Lem, last: i16) -> bool {
        if !self.here(l) {
            return self.go(l, 0x40);
        }
        l.frame += 1;
        if l.frame == last {
            l.frame = 0;
        }
        true
    }

    /// Where the wind would take it, as the target of the move.
    fn plan(&mut self, l: &mut Lem, wind: impl FnOnce(&mut Sim, &mut Lem)) {
        let at = (l.nx, l.ny);
        wind(self, l);
        self.target = (l.nx, l.ny);
        (l.nx, l.ny) = at;
    }

    /// The fall step ($4ed4), extracted so thin can keep it.
    pub(crate) fn fall_step(&mut self, l: &mut Lem) -> bool {
        l.frame = (l.frame + 1) & 3;
        // The pointer is only stored when it keeps falling.
        let mut p = l.ptr;
        for _ in 0..3 {
            l.fall += 1;
            l.ny += 1;
            p += self.cols as i32;
            if self.bit(p, l.bit) {
                return self.land(l);
            }
        }
        if l.fall >= 0x10 {
            if l.can(6) {
                return self.go(l, 0x28);
            }
            if l.can(2) {
                return self.go(l, 0x16);
            }
        }
        l.ptr = p;
        self.catch(l);
        true
    }

    /// Under thin only the states that walk-only can reach: walking (0) and
    /// falling (0x40). The rest of the match lives in the full build.
    #[cfg(feature = "thin")]
    pub(crate) fn state_a(&mut self, l: &mut Lem) -> bool {
        match l.state {
            0 => return self.step_walk(l),
            0x40 => return self.fall_step(l),
            _ => {}
        }
        true
    }

    #[cfg(not(feature = "thin"))]
    pub(crate) fn state_a(&mut self, l: &mut Lem) -> bool {
        match l.state {
            0 => return self.step_walk(l),
            // Falling ($4ed4).
            0x40 => return self.fall_step(l),
            // Runner ($4f62): two steps, touching things after the first as well.
            2 => {
                l.frame = (l.frame + 1) & 7;
                let mut at = (l.ptr, l.bit);
                if !self.run_step(l, &mut at) {
                    let p = (l.nx, l.ny);
                    self.contact(l);
                    (l.nx, l.ny) = p;
                    if l.gone() {
                        return false;
                    }
                    if l.state != 2 {
                        return true;
                    }
                    self.run_step(l, &mut at);
                }
                (l.ptr, l.bit) = at;
            }
            // Climber ($50f8).
            0x12 => {
                l.frame = (l.frame + 1) & 7;
                if l.frame > 3 {
                    l.ny -= 1;
                    if self.solid(l.nx - l.dir, l.ny - 8) {
                        l.dir = -l.dir;
                        l.nx += 2 * l.dir;
                        self.enter(l, 0x40);
                    }
                } else if !self.solid(l.nx, l.ny - 7 - l.frame) {
                    l.ny -= 6 + l.frame;
                    self.enter(l, 0x7d);
                }
            }
            // Floater ($5164).
            0x16 => {
                let t = 0x9fcau32.wrapping_add(l.v28 as i32 as u32);
                l.frame = self.m.w(t);
                let n = self.m.w(t + 2);
                if l.v28 == 0x3c {
                    l.v28 = 0x1c;
                }
                l.v28 += 4;
                if !(1..=3).contains(&n) {
                    l.ny += n;
                    return true;
                }
                for _ in 0..n {
                    if self.here(l) {
                        return self.go(l, 0);
                    }
                    l.ny += 1;
                }
            }
            // Filler, sand and glue pourer ($51d4): two pixels a tick until the source is full.
            3 | 0x2f | 0x30 => {
                if l.frame == 4 {
                    let s = l.long28();
                    let (n, dir) = (self.m.w(s), self.m.w(s + 2));
                    if n != 0x4e {
                        let (x, y) = (l.nx + dir * 4, l.ny - 8);
                        let to = s + 8 + n as u16 as u32 * 12;
                        if dir == 0 {
                            self.m.setl(s, 0);
                        } else {
                            let mut room = !self.solid(x, y);
                            if room {
                                self.put_drop(to, x, y, dir);
                                room = !self.solid(x, y - 1);
                            }
                            if room {
                                self.put_drop(to + 12, x, y - 1, dir);
                                self.m.set(s, n + 2);
                                return true;
                            }
                            if n == 0 {
                                self.m.setl(s, 0);
                            }
                        }
                    }
                }
                l.frame += 1;
                if l.frame >= 11 {
                    self.enter(l, 0);
                }
            }
            // Bomber ($5282).
            7 => {
                l.frame += 1;
                if l.frame == 10 {
                    self.explode(l);
                }
            }
            // Scooper ($52f8).
            8 => {
                l.frame = if l.frame + 1 == 0x14 { 0 } else { l.frame + 1 };
                let f = l.frame;
                if f < 0x11 && !self.here(l) {
                    return self.go(l, 0x40);
                }
                let t = 0x53a4 + f as u32 * 4;
                l.nx += self.m.w(t) * l.dir;
                l.ny += self.m.w(t + 2);
                if (1..=6).contains(&f) {
                    self.dig(l, 0, 0, 1, f - 1 + if l.dir < 0 { 6 } else { 0 });
                    if self.steel(l, 0x53f4, 3) {
                        self.enter(l, 0);
                    }
                }
            }
            // Jet pack ($5400).
            0x2b => {
                let h = self.height(l.nx, l.ny, 12);
                self.lift = if h < 0 { -300 } else { (0x11 - h) << 6 };
                self.plan(l, |s, l| s.wind_float(l));
                if self.target.1 < 0 {
                    return self.dies(l);
                }
                l.frame = match self.target.0 - l.nx {
                    0 => 4,
                    1.. if l.frame == 2 || l.frame < 2 => (l.frame + 1).min(2),
                    1.. => 1,
                    _ if l.frame == 6 => 6,
                    _ if l.frame >= 3 => l.frame + 1,
                    _ => 4,
                };
                self.drift(l, 10);
                l.v2c -= 1;
                if l.v2c == 0 {
                    return self.go(l, 0x40);
                }
                l.v2e = (l.v2e + 1) & 7;
                self.bob(l.nx - if l.dir < 0 { 4 } else { 7 }, l.ny - 2, 0x15, l.v2e);
            }
            // Magic carpet ($54e4).
            0xe => {
                if l.frame < 0x10 {
                    l.frame += 1;
                    if l.frame == 0x10 {
                        l.ny -= 1;
                    }
                    return true;
                }
                l.frame = if l.frame + 1 == 0x1c { 0x10 } else { l.frame + 1 };
                let h = self.height(l.nx, l.ny, 8);
                self.lift = if h < 0 { -150 } else { (8 - h) << 6 };
                self.plan(l, |s, l| {
                    s.wind_lift(l);
                    l.nx += 2 * l.dir;
                });
                if self.target.1 < 0 {
                    return self.dies(l);
                }
                let at = (l.nx, l.ny);
                self.drift(l, 10);
                if at == (l.nx, l.ny) {
                    self.enter(l, 0x40);
                }
            }
            // Icarus wings ($557a).
            0x31 => {
                l.frame = (l.frame + 1) & 15;
                self.plan(l, |s, l| s.wind_glide(l));
                if self.target.1 < 0 {
                    return self.dies(l);
                }
                if self.travel(l, 12).is_some() {
                    l.nx -= l.dir;
                    self.enter(l, 0x40);
                }
            }
            // Hang glider ($55bc).
            0x32 => {
                self.plan(l, |s, l| {
                    s.wind_sink(l);
                    l.nx += 2 * l.dir;
                });
                match self.travel(l, 7) {
                    None => {}
                    Some(-1) => self.enter(l, 0x40),
                    Some(_) => {
                        l.nx -= l.dir;
                        self.enter(l, 0);
                    }
                }
            }
            // Parachuter ($5600).
            0x28 => {
                l.frame = (l.frame + 1) & 15;
                self.plan(l, |s, l| s.wind_drop(l));
                if self.travel_low(l) {
                    (l.nx, l.ny) = self.free;
                    self.enter(l, 0);
                } else {
                    self.bob(l.nx - 8, l.ny - 0x14, 0x13, l.frame);
                }
            }
            // Surfer ($566c).
            0x26 => {
                if l.frame < 11 {
                    l.frame += 1;
                    return true;
                }
                let x = l.nx;
                self.wind_side(l);
                if x == l.nx {
                    let n = hi(l.v2c).wrapping_sub(1);
                    set_hi(&mut l.v2c, n);
                    if n == 0 {
                        return self.go(l, 0x5d);
                    }
                    l.frame = if l.frame + 1 == 0x14 { 11 } else { l.frame + 1 };
                } else {
                    l.frame = 11;
                    set_hi(&mut l.v2c, 0x2d);
                    if self.solid(l.nx + 10 * l.dir, l.ny) {
                        l.ny -= 1;
                        self.enter(l, 1);
                    }
                }
            }
            // Twister ($56ea).
            0x2e => {
                l.frame = (l.frame + 1) & 15;
                let at = (l.nx, l.ny);
                self.wind_push(l, 5, 4);
                self.dig(l, 0, 0, 11, 0);
                if !(0..6).any(|i| self.solid(l.nx, l.ny + i)) {
                    return self.go(l, 0x40);
                }
                if self.steel(l, 0x5778, 4) {
                    (l.nx, l.ny) = at;
                    self.enter(l, 0);
                }
            }
            0x20 => return self.vault(l),
            // Miner ($5aa0).
            0x15 => {
                l.frame = if l.frame + 1 == 0x18 { 0 } else { l.frame + 1 };
                match l.frame {
                    0 => l.ny += 1,
                    1 | 2 => {
                        let i = l.frame - 1;
                        let f = i + if l.dir < 0 { 2 } else { 0 };
                        self.dig(l, 0, -2, 3, f);
                        if !self.steel(l, 0x5b50, 3) {
                            return false;
                        }
                        self.enter(l, 0);
                    }
                    f @ (3 | 15) => {
                        l.ny += (f == 3) as i16;
                        l.nx += 2 * l.dir;
                        if !self.here(l) {
                            self.enter(l, 0x40);
                        }
                    }
                    _ => return false,
                }
            }
            // Basher ($5b5c).
            0x14 => {
                l.frame = (l.frame + 1) & 31;
                let f = l.frame & 15;
                if f >= 11 {
                    l.nx += l.dir;
                    for _ in 0..3 {
                        if self.here(l) {
                            return true;
                        }
                        l.ny += 1;
                    }
                    return self.go(l, 0x40);
                }
                if !(2..=5).contains(&f) {
                    return true;
                }
                self.dig(l, l.dir, -6, 6, f - 2 + if l.dir < 0 { 4 } else { 0 });
                if !self.steel(l, 0x5c46, 3) && (l.frame != 5 || (8..11).any(|i| self.solid(l.nx + i * l.dir, l.ny - 6))) {
                    return false;
                }
                self.enter(l, 0);
            }
            // Digger ($5c52).
            0x11 => {
                l.frame = (l.frame + 1) & 15;
                if l.frame & 7 != 0 {
                    return false;
                }
                self.queue(l.nx + l.hot_x, l.ny - 2, -8, 0, ERASE);
                if self.steel(l, 0x5cd6, 3) {
                    return self.go(l, 0);
                }
                l.ny += 1;
                if !(-2..3).any(|i| self.solid(l.nx + i, l.ny)) {
                    self.enter(l, 0x40);
                }
            }
            // Builder ($5ce2).
            0x13 => {
                l.frame = (l.frame + 1) & 15;
                match l.frame {
                    0 => {
                        l.nx += l.dir;
                        l.ny -= 1;
                        let mut wall = self.solid(l.nx, l.ny - 1);
                        if !wall {
                            l.nx += l.dir;
                            wall = self.solid(l.nx, l.ny - 1);
                        }
                        if !wall {
                            l.v28 -= 1;
                            if l.v28 == 0 {
                                return self.go(l, 0x7b);
                            }
                            wall = self.solid(l.nx + 2 * l.dir, l.ny - 9);
                        }
                        if wall {
                            l.dir = -l.dir;
                            self.enter(l, 0);
                        }
                    }
                    9 => {
                        let x = l.nx + l.hot_x - if l.dir < 0 { 4 } else { 0 };
                        self.queue(x, l.ny - 1, 0xd, 0, DRAW);
                    }
                    10 if l.v28 <= 3 => self.sound(0x10),
                    _ => {}
                }
            }
            // Blocker ($5db4).
            0x33 => {
                l.frame = (l.frame + 1) & 15;
                if !self.here(l) {
                    self.enter(l, 0);
                }
            }
            // Exploder ($5dd4).
            0x18 => {
                if l.frame < 15 {
                    l.frame += 1;
                    for _ in 0..3 {
                        if self.here(l) {
                            break;
                        }
                        l.ny += 1;
                    }
                    return true;
                }
                if l.frame == 15 {
                    self.queue(l.nx - 8, l.ny - 14, -9, 0, ERASE);
                    self.bob(l.nx - 13, l.ny - 14, 0xa, 0);
                    self.sound(9);
                }
                l.stat |= stat::HIDDEN;
                if l.frame + 1 >= 0x45 {
                    self.enter(l, -1);
                } else {
                    l.frame += 1;
                }
            }
            // Laser blaster ($5e86).
            0x17 => {
                l.frame = (l.frame + 1) & 1;
                if !self.here(l) {
                    return self.go(l, 0x40);
                }
                let (x, y) = (l.nx + l.hot_x + 2 * l.dir, l.ny - 0x11);
                if l.v28 == 0 {
                    let mut n = 0;
                    while n < 12 && ![(6, 0), (9, 0), (9, 7), (6, 7)].iter().any(|&(a, b)| self.solid(x + a, y - 8 * n + b)) {
                        n += 1;
                        if y - 8 * n < 0 {
                            n -= 1;
                            break;
                        }
                    }
                    if n == l.v2a {
                        return self.go(l, 0);
                    }
                    l.v2a = n;
                }
                l.v28 = (l.v28 + 1) & 15;
                for i in 0..=l.v2a {
                    self.queue(x, y - 8 * i, -10, 0, ERASE);
                    self.bob(x, y - 8 * i, 0x10, l.v28 & 3);
                }
            }
            // Flame thrower ($5f9c).
            0x24 => {
                if !self.here(l) {
                    return self.go(l, 0x40);
                }
                l.v28 = (l.v28 + 1) & 15;
                if l.v28 == 0 {
                    return self.go(l, 0);
                }
                let left = l.dir < 0;
                let (x, y) = (l.nx - if left { 0x20 } else { 0 }, l.ny - 12);
                self.queue(x, y, -12, left as i16, ERASE);
                self.bob(x, y, 0x11, (l.v28 & 3) + if left { 4 } else { 0 });
            }
            // Stunned ($6034).
            0x42 => {
                if !self.here(l) {
                    return self.go(l, 0x40);
                }
                l.frame += 1;
                if l.frame == 0x16 {
                    let n = hi(l.v28).wrapping_sub(1);
                    set_hi(&mut l.v28, n);
                    if n != 0 {
                        l.frame = 8;
                    }
                }
                if l.frame == 0x23 {
                    self.enter(l, 0);
                }
            }
            // Planter ($6074).
            0x27 => {
                if l.frame + 1 == 0x1e {
                    return self.go(l, 0);
                }
                l.frame += 1;
                if l.frame >= 0x16 {
                    self.queue(l.nx - 0x10 + 3 * l.dir, l.ny - 8, 0x12, l.frame - 0x16, DRAW);
                }
            }
            // Balloon ($60ce).
            4 => {
                l.frame = if l.frame + 1 == 0x11 { 9 } else { l.frame + 1 };
                if l.frame > 7 {
                    self.plan(l, |s, l| {
                        s.wind_push(l, 0x14, 0);
                        l.ny -= 1;
                    });
                    if self.target.1 < 0 {
                        return self.dies(l);
                    }
                    self.drift(l, 0);
                    if self.any_solid(l.nx, l.ny, 0x61d8) || self.pricked(l.nx, l.ny) {
                        self.enter(l, 0x40);
                        self.sound(3);
                        self.bob(l.nx - 0x20, l.ny - 0x40, 1, 0);
                        return true;
                    }
                }
                let t = 0x6194 + l.frame as u32 * 4;
                self.bob(l.nx - 7, l.ny - self.m.w(t + 2), 0, self.m.w(t));
            }
            // Archer ($61fc): aims at the mouse until the player clicks.
            5 => {
                let done = |s: &mut Sim, l: &mut Lem| {
                    s.aiming = None;
                    s.aim_lock = false;
                    l.stat &= !stat::AIMS;
                };
                match hi(l.v28) {
                    0 => {
                        l.frame += 1;
                        if l.frame == 0x10 {
                            set_hi(&mut l.v28, 1);
                            self.aiming = Some(l.id);
                            l.frame = self.aim_frame(l);
                            l.left = 0;
                            l.hot_x = -8;
                        }
                    }
                    1 => {
                        if self.aiming.is_none() {
                            l.v28 = 0x20a;
                            self.sound(2);
                            self.aim_lock = false;
                            l.stat &= !stat::AIMS;
                        } else if l.v2a == 0 {
                            done(self, l);
                            self.enter(l, 0);
                        } else if !self.here(l) {
                            self.enter(l, 0x40);
                            done(self, l);
                        } else {
                            l.frame = self.aim_frame(l);
                        }
                    }
                    _ => {
                        if l.frame + 13 < 0x47 {
                            l.frame += 13;
                        } else {
                            let n = lo(l.v28).wrapping_sub(1);
                            set_lo(&mut l.v28, n);
                            if n == 0 {
                                self.enter(l, 0);
                            }
                        }
                    }
                }
            }
            // Attractor and the like ($6314).
            6 | 0x60..=0x6a => return self.next_frame(l, l.v28),
            // Dancing to it ($633e).
            0x43..=0x4d => {
                if self.cell(l.nx, l.ny) & crate::terrain::MUSIC == 0 {
                    return self.go(l, 0);
                }
                return self.next_frame(l, l.v28);
            }
            // Out of a wall it stood in ($6380).
            0x6b => {
                l.frame = (l.frame + 1) & 7;
                l.ny -= 1;
                if !self.here(l) {
                    l.ny += 1;
                    self.enter(l, 0);
                }
            }
            _ => {}
        }
        true
    }

    /// `$62e0`.
    fn aim_frame(&self, l: &Lem) -> i16 {
        let a = self.angle(self.mouse.0 - l.nx, self.mouse.1 + 8 - l.ny, 0x4034) & !1;
        self.m.w(0x9faa + a as u32) + 0x20
    }

    /// Pole vaulter ($5788): a run-up, then along a curve while the pole stands.
    fn vault(&mut self, l: &mut Lem) -> bool {
        let row = |v: i16| 0x58d8u32 + v as u16 as u32;
        let t = row(l.v28);
        if l.v28 < 0xc0 {
            let mut at = (l.ptr, l.bit);
            if self.run_step(l, &mut at) || self.run_step(l, &mut at) {
                return self.go(l, 0);
            }
            (l.ptr, l.bit) = at;
            if l.v28 == 0x98 && !self.solid(l.nx + 0x44 * l.dir, l.ny) {
                return self.go(l, 0x6c);
            }
        }
        l.v28 += 8;
        l.frame = self.m.w(t);
        self.target = (l.nx + self.m.w(t + 2) * l.dir, l.ny - self.m.w(t + 4));
        let mut flies = self.travel(l, 10).is_some();
        if !flies {
            if l.v28 < 0xb0 {
                (l.v2a, l.v2c) = (l.nx, l.ny - 0x47);
            }
            let n = if l.v28 < 0x80 { l.v28 >> 1 } else { 0 };
            let stopped = self.path(l.v2a, l.v2c, 0x386e6, self.m.w(t + 6), l.dir, 0xffff, n as u8);
            flies = l.v28 >= 0x1b8;
            if let Some(rest) = stopped {
                if l.v28 < 0xc8 {
                    return self.go(l, 0x6c);
                }
                flies |= l.v28 != 0x1b0 || rest > 0x10;
            }
            if !flies {
                return true;
            }
        }
        self.enter(l, 0x41);
        let t = row(l.v28);
        let mut vx = self.m.w(t + 2);
        if vx == 0 && l.v28 <= 0xe0 {
            vx = 2;
        }
        self.set_velocity(l, vx * l.dir, -self.m.w(t + 4));
        true
    }
}

