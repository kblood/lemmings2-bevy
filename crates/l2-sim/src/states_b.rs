//! What each state does in a tick, `$63a0`-`$95bc`. See `states_a` for the meaning of the result.

use crate::{Sim, lem::*, motion::sign, projectile::SHOTS, terrain::{DRAW, ERASE}};

impl Sim {
    /// Leaves for a climbing skill if it has one: `$2a`, `$12`, `$29`, `$0c` by the bits given.
    fn skilled(&mut self, l: &mut Lem, bits: &[(u8, i16)]) -> bool {
        match bits.iter().find(|b| l.can(b.0)) {
            Some(&(_, state)) => self.go(l, state),
            None => false,
        }
    }

    /// `$6408`: position on the swing it holds.
    pub(crate) fn hang(&mut self, l: &mut Lem) {
        let link = l.long28();
        l.frame = (self.m.u(link + 0xc) >> 1) as i16;
        let t = 0x642e + l.frame as u16 as u32 * 4;
        l.nx = self.m.w(link) + 7 + self.m.w(t);
        l.ny = self.m.w(link + 2) + 12 + self.m.w(t + 2);
    }

    /// Next picture of a list that repeats its last entry; `v2e` counts.
    fn play(&mut self, l: &mut Lem, table: u32) {
        let n = l.v2e + 1;
        l.v2e = if self.m.sb(table, n) < 0 { n - 1 } else { n };
        l.frame = self.m.sb(table, l.v2e);
    }

    /// In the air after a jump: falls when it was long, else may catch a swing (`$7ebe`).
    fn glide_on(&mut self, l: &mut Lem) -> bool {
        if l.fall as u16 > 0x40 {
            return self.go(l, 0x41);
        }
        self.catch(l);
        true
    }

    /// Hit the ground or a wall (`$7ee2`).
    fn land_or_turn(&mut self, l: &mut Lem) -> bool {
        if self.finds_ground(l) { self.land(l) } else { self.turn_at_wall(l) }
    }

    fn turn_at_wall(&mut self, l: &mut Lem) -> bool {
        if self.skilled(l, &[(5, 0x2a), (3, 0x12), (4, 0x29)]) {
            return true;
        }
        l.nx -= l.dir;
        self.bounce(l, 1);
        true
    }

    /// `$8004`: a thrown lemming hits something.
    fn crash(&mut self, l: &mut Lem) -> bool {
        if self.finds_ground(l) {
            return self.land_hard(l);
        }
        l.nx -= l.dir;
        l.v2a >>= 1;
        self.bounce(l, 2);
        true
    }

    /// Runs a step while throwing something (`$9902`, `$4fac`): two steps, `false` when it stopped.
    fn run_along(&mut self, l: &mut Lem) -> bool {
        let state = l.state;
        let mut at = self.ptr(l.nx, l.ny);
        if self.run_step(l, &mut at) {
            return false;
        }
        let p = (l.nx, l.ny);
        self.contact(l);
        (l.nx, l.ny) = p;
        l.gone() || l.state != state || !self.run_step(l, &mut at)
    }

    /// Thrower ($7664) and spearer ($7840): from a stand or after a run-up.
    fn throws(&mut self, l: &mut Lem, stone: bool) -> bool {
        let p = SHOTS + l.v26 as u16 as u32 * 32;
        let left = l.dir < 0;
        let side = |right: i16, l: i16| if left { l } else { right };
        if !stone {
            self.m.set(p + 0x18, side(15, 1));
        }
        let mut f = l.frame + 1;
        let running = l.v2a == 0;
        if running && f == 0x19 {
            l.v28 -= 1;
            if l.v28 != 0 {
                f = 0x15;
            }
        }
        l.frame = f;
        let throw = if running { 0x1a } else { 13 };
        if f == throw {
            l.stat &= !stat::HOLDS;
            let ok = match (stone, running) {
                (true, _) => self.throw_ball(l.v26, l.nx - 4, l.ny - 6, if running { 6 } else { 5 } * l.dir, -5),
                (false, _) => self.throw_spinner(l.v26, l.nx - 1, l.ny - 8, if running { 7 } else { 6 } * l.dir, -4),
            };
            if !ok {
                self.enter(l, 0);
            }
            return true;
        }
        let held = self.m.w(p + 0x1a) == 1;
        if held && running {
            let dx = if stone { side(-1, -4) } else { side(1, -2) };
            self.m.set(p, l.nx + dx);
            self.m.set(p + 2, l.ny - 10);
        }
        if running && f < 0x1a {
            if !self.run_along(l) {
                self.drop_shot(l.v26);
                self.enter(l, 0);
            }
            return true;
        }
        if held && !running && f < 13 {
            let t = 0x780c + f as u32 * 4;
            let dx = self.m.w(t);
            let dx = if stone { side(dx + 2, -dx - 7) } else { side(dx + 4, -dx - 5) };
            self.m.set(p, l.nx + dx);
            self.m.set(p + 2, self.m.w(t + 2) - stone as i16 + l.ny);
        }
        if !self.here(l) {
            if held && !running && f < 13 {
                self.drop_shot(l.v26);
            }
            return self.go(l, 0x40);
        }
        if f >= if running { 0x28 } else { 0x15 } {
            self.enter(l, 0);
        }
        true
    }

    /// Swept along by a cannon or a catapult ($64ae).
    fn catapult(&mut self, l: &mut Lem) -> bool {
        let part = l.long2c();
        let sit = |s: &Sim, l: &mut Lem| {
            let t = 0x65b2 + l.frame as u32 * 4;
            l.nx = s.m.w(part) + 8 + s.m.w(t);
            l.ny = s.m.w(part + 2) + 0x18 + s.m.w(t + 2);
        };
        match l.frame {
            ..0x2c => {
                l.frame += 1;
                sit(self, l);
            }
            0x2c => {
                l.stat |= stat::HIDDEN;
                if self.m.w(part + 6) != 5 {
                    sit(self, l);
                    return true;
                }
                l.frame = 0x2d;
                l.stat &= !stat::HIDDEN;
                l.ny -= 11;
                l.nx += 2;
                self.set_throw(l, 0);
                self.sound(0x17);
                self.sound(1);
            }
            f => match self.fly_on(l, 9) {
                Some(h) if h >= 0 => {
                    self.enter(l, 0x41);
                    return self.crash(l);
                }
                Some(_) => {
                    (l.nx, l.ny) = self.free;
                    (l.v28, l.v2a) = (0, 0);
                    self.enter(l, 0x41);
                }
                None if f == 0x2d => {
                    if l.v2a <= 0 {
                        l.frame = 0x2e;
                    }
                }
                None if f + 1 == 0x35 => self.enter(l, 0x41),
                None => l.frame = f + 1,
            },
        }
        true
    }

    /// Super lem ($80de): flies to the mouse; how it stands is in the projectile it owns.
    fn super_flight(&mut self, l: &mut Lem) -> bool {
        l.hot_x = -9;
        l.hot_y = -16;
        let p = SHOTS + l.v26 as u16 as u32 * 32;
        const HOW: u32 = 0x1a;
        let end = |s: &mut Sim, l: &mut Lem, state: i16| {
            l.stat &= !stat::HOLDS;
            s.m.set(p + HOW, 0);
            s.go(l, state)
        };
        // Bumped into something: thrown by the speed it had.
        let bump = |s: &mut Sim, l: &mut Lem| {
            (l.nx, l.ny) = s.free;
            l.stat &= !stat::HOLDS;
            s.m.set(p + HOW, 0);
            // Rounded away from 0.
            let eighth = |v: i16| -(-v >> 3);
            let vx = s.m.w(p + 8);
            l.dir = if vx < 0 { -1 } else { 1 };
            let vx = if vx < 0 { vx >> 3 } else { eighth(vx) };
            if s.liquid(l.nx, l.ny - 1) == 1 {
                s.splash(l.nx, l.ny - 1);
                l.ny -= 1;
                return s.go(l, 0x5d);
            }
            let vy = s.m.w(p + 10);
            if vy < 0 {
                for _ in 0..9 {
                    l.ny += 1;
                    if s.here(l) {
                        return s.go(l, 0x42);
                    }
                }
            }
            s.set_velocity(l, vx, if vy < 0 { vy >> 3 } else { eighth(vy) });
            s.go(l, 0x41)
        };
        let mut how = self.m.w(p + HOW);
        if how == 1 {
            if !self.here(l) {
                return end(self, l, 0x40);
            }
            if l.frame < 0x13 {
                l.frame += 1;
                return true;
            }
            l.ny -= 7;
        }
        if (1..=3).contains(&how) {
            self.m.set(p, l.nx);
            self.m.set(p + 2, l.ny);
            let (dx, dy) = (self.mouse.0 - l.nx, self.mouse.1 - l.ny);
            self.m.set(p + 8, dx);
            self.m.set(p + 10, dy);
            if dx.abs() < 8 && dy.abs() < 8 {
                if how == 1 {
                    l.ny += 7;
                    how = 9;
                    l.frame = 12;
                } else {
                    let (vx, vy) = (-self.m.w(p + 4), -self.m.w(p + 6));
                    self.m.set(p + 8, vx);
                    self.m.set(p + 10, vy);
                    l.dir = if vx < 0 { -1 } else { 1 };
                    how = 4;
                }
                self.m.set(p + HOW, how);
            } else {
                self.m.set(p + 0x16, 7);
                self.m.set(p + 0xc, sign(dx));
                self.m.set(p + 0xe, sign(dy));
                let (a, b) = (dx.abs(), dy.abs());
                self.m.set(p + HOW, if a > b { 2 } else { 3 });
                self.m.set(p + 0x14, a.max(b) >> 1);
                let dir = self.angle(dx, dy, 0x4034);
                self.m.set(p + 0x18, dir);
                l.frame = dir + 0x14;
                let (x, y) = (l.nx, l.ny);
                (l.nx, l.ny) = self.fly_owned(l.v26);
                self.m.set(p + 4, x - l.nx);
                self.m.set(p + 6, y - l.ny);
            }
        }
        if how == 4 && l.frame == 0x2c {
            how = 5;
            self.m.set(p + HOW, 5);
            l.frame = 0x33;
            l.ny += 8;
        } else if how == 4 {
            let t = 0x8496 + (l.frame - 0x14) as i32 as u32 * 4;
            l.frame += if (0x1c..0x2c).contains(&l.frame) { 1 } else { -1 };
            if l.frame < 0x14 {
                l.frame = 0x33;
            }
            l.nx += self.m.w(t);
            let vy = self.m.w(t + 2);
            self.m.set(p + 10, vy);
            l.ny += vy;
        }
        if (1..=4).contains(&how) {
            // The outstretched arm is what hits things.
            let to = self.around(l.nx, l.ny, l.frame - 0x14, 0x40e6);
            let at = (l.nx, l.ny);
            (l.nx, l.ny) = (self.m.w(p + 0x10), self.m.w(p + 0x12) - 1);
            self.m.set(p + 0x10, to.0);
            self.m.set(p + 0x12, to.1);
            self.target = to;
            if self.travel_low(l) {
                return bump(self, l);
            }
            (l.nx, l.ny) = at;
            l.hot_x = -7;
            l.hot_y = -8;
            return true;
        }
        if how == 5 {
            l.frame += 1;
            if l.frame < 0x40 {
                l.ny -= self.m.w(0x8516 + (l.frame - 0x34) as i32 as u32 * 2);
                if self.solid(l.nx, l.ny - 9) {
                    return bump(self, l);
                }
                return true;
            }
            how = 6;
            l.frame = 0x3f;
        }
        if how == 6 {
            self.m.set(p + HOW, 6);
            self.target = (l.nx, l.ny + 3);
            l.ny -= 1;
            if !self.travel_low(l) {
                l.frame = if l.frame + 1 > 0x4f { 0x40 } else { l.frame + 1 };
                return true;
            }
            how = 7;
            l.frame = 0x4f;
        }
        if how == 7 {
            self.m.set(p + HOW, 7);
            if l.frame + 1 < 0x54 {
                l.frame += 1;
                return true;
            }
            how = 8;
            l.frame = 11;
        }
        if how == 8 {
            self.m.set(p + HOW, 8);
            if l.frame + 1 < 0x14 {
                l.frame += 1;
                return true;
            }
            how = 9;
            l.frame = 12;
        }
        if how == 9 {
            self.m.set(p + HOW, 9);
            if l.frame == 0 {
                return end(self, l, 0);
            }
            l.frame -= 1;
        }
        true
    }

    /// A step of a digger that walks: into the wall, or falls ($85c8, $8874). `Some(true)`: ground or
    /// a wall here, `Some(false)`: ground just below; `None`: fell.
    fn dig_step(&mut self, l: &mut Lem) -> Option<bool> {
        l.nx += l.dir;
        if self.here(l) || self.solid(l.nx, l.ny - 1) {
            return Some(true);
        }
        for i in 1..=2 {
            if self.solid(l.nx, l.ny + i) {
                l.ny += i;
                return Some(false);
            }
        }
        self.enter(l, 0x40);
        None
    }

    /// Draws a step or a stone and shows it at once.
    fn place(&mut self, x: i16, y: i16, anim: i16, frame: i16) {
        self.bob(x, y, anim, frame);
        self.queue(x, y, anim, frame, DRAW);
    }

    /// Rock climber ($8f8c), fitting itself to the wall. `v28`: lean, -1 to 2.
    fn climb_rock(&mut self, l: &mut Lem) -> bool {
        l.frame += 1;
        if matches!(l.frame, 0x10 | 0x20 | 0x30 | 0x40) {
            l.frame -= 0x10;
        }
        let f = l.frame & 7;
        if f & 1 == 0 || (0x20..0x30).contains(&l.frame) && f & 3 != 3 {
            return true;
        }
        l.ny -= 9;
        let (y, d) = (l.ny, l.dir);
        let wall = |s: &Sim, k: i16| s.solid(l.nx + k * d, y);
        let (at, behind) = (wall(self, 0), wall(self, -1));
        let lean = if behind {
            if !wall(self, -2) {
                Some((-1, 1))
            } else if !wall(self, -3) {
                Some((-2, 2))
            } else {
                None
            }
        } else if at {
            Some((0, 0))
        } else if wall(self, 1) {
            Some((1, -1))
        } else {
            l.ny += 1;
            return self.go(l, 0x7d);
        };
        let Some((dx, lean)) = lean else {
            l.nx -= 2 * d;
            l.ny += 10;
            return self.go(l, 0x84);
        };
        l.nx += dx * d;
        let sum = lean + l.v28;
        if sum > 2 {
            l.ny += 10;
            return self.go(l, 0x84);
        }
        if sum < -1 {
            l.ny += 1;
            return self.go(l, 0x7d);
        }
        l.v28 = lean;
        l.ny += 8;
        l.hot_x = if d < 0 { -5 } else { -10 };
        l.frame = (l.frame & 15) + if sum < 0 { 3 } else { sum } * 16;
        true
    }

    /// Shimmier ($9308); `v2a`, `v2c`: where its hands hold, `v28`: steps to pull up.
    fn shimmy(&mut self, l: &mut Lem) -> bool {
        if l.frame < 5 {
            self.play(l, if l.can(0) { 0x95b0 } else { 0x95a8 });
            return match self.fly_low(l, 9) {
                None => self.glide_on(l),
                Some(h) if h >= 0 => self.land_or_turn(l),
                Some(_) => {
                    l.ny += 1 + self.solid(l.nx, l.ny - 8) as i16;
                    l.v28 = 0;
                    l.hot_y = -9;
                    l.frame = 15;
                    (l.v2a, l.v2c) = (l.nx, l.ny - 10);
                    true
                }
            };
        }
        if !self.solid(l.v2a, l.v2c) {
            return self.go(l, 0x40);
        }
        let blocked = |s: &mut Sim, l: &mut Lem| {
            if l.can(4) {
                return s.go(l, 0x29);
            }
            l.nx -= 2 * l.dir;
            s.go(l, 0x84)
        };
        let step = (l.frame - 5) % 10;
        let mut hooks = step == 9;
        match step {
            2..=5 => {
                l.nx += l.dir;
                if self.column(l.nx, l.ny, 0, 7) {
                    if self.solid(l.nx - l.dir, l.ny) {
                        l.nx -= l.dir;
                        return self.go(l, 0);
                    }
                    return blocked(self, l);
                }
                let free = |s: &Sim, k: i16| !s.solid(l.nx, l.ny - k);
                match (7..=9).rev().find(|&k| free(self, k)) {
                    None => return blocked(self, l),
                    Some(_) if step != 5 => {}
                    Some(9) => match (10..=12).find(|&k| !free(self, k)) {
                        Some(k) => l.v28 = k - 9,
                        None => {
                            l.nx -= 4 * l.dir;
                            if l.can(5) || l.can(3) {
                                l.ny -= 1;
                                return self.go(l, 0x85);
                            }
                            l.dir = -l.dir;
                            return self.go(l, 0x84);
                        }
                    },
                    Some(8) => l.v28 = 0,
                    Some(_) => {
                        l.ny += 2;
                        hooks = true;
                    }
                }
            }
            6 => {
                l.v28 -= 1;
                if l.v28 < 0 {
                    l.ny += 1;
                    hooks = true;
                }
            }
            7 | 8 => {
                l.v28 -= 1;
                if l.v28 < 0 {
                    hooks = true;
                } else {
                    l.ny -= 1;
                }
            }
            _ => {}
        }
        if hooks {
            l.frame = if l.frame >= 15 { 4 } else { 14 };
            l.v28 = -1;
            (l.v2a, l.v2c) = (l.nx, l.ny - 10);
        }
        l.frame = if l.frame + 1 > 0x18 { 5 } else { l.frame + 1 };
        true
    }

    /// Roper ($8dbe). `v28`: 0 unpacks, 1 aims, 2 throws, 3 waits for the rope to hold.
    fn roper(&mut self, l: &mut Lem) -> bool {
        let aim = |s: &Sim, l: &mut Lem| {
            let a = s.angle(s.mouse.0 - l.nx, s.mouse.1 + 8 - l.ny, 0x4034) & !1;
            l.frame = s.m.w(0x8f6c + a as u32) + 0x1d;
            l.hot_y = if matches!(l.frame, 0x1d | 0x27) { -8 } else { -10 };
        };
        let done = |s: &mut Sim, l: &mut Lem| {
            s.aiming = None;
            s.aim_lock = false;
            l.stat &= !stat::AIMS;
        };
        match l.v28 {
            1 if self.aiming.is_none() => {
                l.v28 = 2;
                self.sound(2);
                self.aim_lock = false;
                l.stat &= !stat::AIMS;
                l.frame += 11;
            }
            1 if l.v2c == 0 => {
                done(self, l);
                l.nx -= l.dir;
                self.enter(l, 0);
            }
            1 if !self.here(l) => {
                done(self, l);
                self.enter(l, 0x40);
            }
            1 => aim(self, l),
            2 if l.frame + 11 > 0x3d => {
                l.v28 = 3;
                l.frame = if l.v2a == 0 { 0 } else { 9 };
            }
            2 => l.frame += 11,
            3 => {
                if matches!(self.m.w(SHOTS + l.v26 as u16 as u32 * 32 + 0x1c), 0 | 5) {
                    l.nx -= l.dir;
                    self.enter(l, 0);
                }
            }
            _ if l.frame + 1 == 9 => {
                self.place(l.nx - 2, l.ny - 3, 12, 0);
                l.frame = 0x12;
                l.left = 0;
            }
            _ if l.frame + 1 >= 0x1d => {
                l.v28 = 1;
                self.aiming = Some(l.id);
                aim(self, l);
                l.left = 0;
                l.hot_x = -8;
            }
            _ => l.frame += 1,
        }
        true
    }

    pub(crate) fn state_b(&mut self, l: &mut Lem) -> bool {
        // Pictures shown once, then on to another state.
        let once: Option<(i16, i16, bool)> = match l.state {
            0x6c => Some((0x15, 0, false)),
            0x7b => Some((8, 0, true)),
            0x7c => Some((10, 0, true)),
            0x7d => Some((8, 0, true)),
            0x7e => Some((0x11, -1, false)),
            0x7f => Some((15, -1, false)),
            0x80 => Some((11, -1, false)),
            9 => Some((3, 0x86, true)),
            _ => None,
        };
        if let Some((n, next, stands)) = once {
            if stands && !self.here(l) {
                return self.go(l, 0x40);
            }
            l.frame += 1;
            if l.frame >= n {
                self.enter(l, next);
            }
            return true;
        }
        match l.state {
            // $63a0. The program tests a terrain word whose address it never loads here, and the two
            // directions test it the opposite way; nothing seems to lead to this state. Unverified.
            0x4e => {
                l.nx += l.dir;
                let ahead = self.beside((l.ptr, l.bit), l.dir);
                let above = self.bit(ahead.0 - self.cols as i32, ahead.1);
                if self.bit(ahead.0, ahead.1) != (l.dir < 0) || above {
                    return self.go(l, 0);
                }
                l.frame = (l.frame + 1) & 3;
                let n = hi(l.v28).wrapping_sub(1);
                set_hi(&mut l.v28, n);
                if n == 0 {
                    self.enter(l, 0);
                }
            }
            0x4f => self.hang(l),
            // Leaves through the exit ($67f8).
            0x50..=0x5b => {
                if l.frame + 1 == l.v28 {
                    l.stat |= stat::GONE;
                    self.saved += 1;
                    return false;
                }
                l.frame += 1;
            }
            0x5c => return self.catapult(l),
            // Swims for its life ($7cc0).
            0x5d => {
                if l.frame + 1 >= 16 {
                    self.enter(l, -1);
                    return false;
                }
                l.frame += 1;
                l.nx += l.dir;
                if self.liquid(l.nx + 4 * l.dir, l.ny) != 1 {
                    l.dir = -l.dir;
                }
            }
            0x5e => {
                l.frame += 1;
                if l.frame >= 16 {
                    self.enter(l, -1);
                    return false;
                }
            }
            0x5f => {
                l.frame = (l.frame + 1) & 7;
                if l.frame == 0 {
                    self.enter(l, -1);
                }
            }
            // Shot out of something ($6666).
            0x6e => {
                l.frame += 1;
                let (part, t) = (l.long2c(), 0x66c2 + l.frame as u32 * 4);
                l.nx = self.m.w(part) + 8 + self.m.w(t);
                l.ny = self.m.w(part + 2) + 12 - self.m.w(t + 2);
                if l.frame == 0x39 {
                    self.enter(l, 0x41);
                    self.set_throw(l, 0);
                    l.v28 = -l.v28;
                    self.sound(1);
                }
            }
            // Killed by a trap ($67aa).
            0x70..=0x7a => {
                if l.frame + 1 == l.v28 {
                    self.enter(l, -1);
                } else {
                    l.frame += 1;
                    if l.frame == 15 {
                        self.sound(0x17);
                    }
                }
            }
            // Lever or the like ($6d74).
            0x82 => {
                l.frame = (l.frame + 1) & 3;
                if l.frame == 0 {
                    self.m.set(l.long28() + 2, 0);
                    l.nx += l.dir;
                    self.enter(l, 0);
                }
            }
            // Teleporter ($6d98): vanishes, then the same backwards at the other end.
            0x81 => {
                if hi(l.v2c) == 0 {
                    if l.frame + 1 == 0x18 {
                        (l.nx, l.ny) = (l.v28, l.v2a);
                        set_hi(&mut l.v2c, -1);
                        self.sound(0x2c);
                    } else {
                        l.frame += 1;
                    }
                } else if l.frame - 1 != 9 {
                    l.frame -= 1;
                } else {
                    l.nx += l.dir;
                    l.x = l.nx;
                    self.enter(l, l.v2e);
                }
            }
            0x19 => return self.magnetic(l),
            0x1e => self.ride(l, true),
            0xd => self.ride(l, false),
            0x87 => self.ride_fall(l, true),
            0x88 => self.ride_fall(l, false),
            0x10 => return self.throws(l, true),
            0x1b => return self.throws(l, false),
            // Mortar ($79f6): swings back and forth until it throws.
            0x21 => {
                if !self.here(l) {
                    return self.go(l, 0x40);
                }
                l.frame += if l.v28 < 0 { -1 } else { 1 };
                if l.frame < 0 {
                    return self.go(l, 0);
                }
                if l.frame == 13 {
                    l.frame = 9;
                    l.v28 = -l.v28;
                }
                let x = l.nx + if l.dir < 0 { -2 } else { 1 };
                if l.frame == 12 && !self.throw_bomb(x, l.ny - 1, 5 * l.dir, -5) {
                    self.enter(l, 0);
                }
            }
            // Bazooker ($7a5e).
            0x1a => {
                if !self.here(l) {
                    return self.go(l, 0x40);
                }
                l.frame += 1;
                let x = l.nx + if l.dir < 0 { 1 } else { -2 };
                if l.frame >= 0x1b || l.frame == 10 && !self.throw_bomb(x, l.ny - 6, 8 * l.dir, -3) {
                    self.enter(l, 0);
                }
            }
            // Swimmer ($7ab0).
            0xc => {
                l.frame = (l.frame + 1) & 15;
                l.nx += l.dir;
                let d = 4 * l.dir;
                if self.liquid(l.nx + d, l.ny) == 1 {
                    if self.solid(l.nx + d, l.ny - 1) {
                        l.nx += d;
                        l.ny -= 1;
                        l.v28 = 1;
                        self.enter(l, 0x83);
                    }
                } else if !self.solid(l.nx + d, l.ny - 9) {
                    l.nx += d;
                    l.ny -= 9;
                    l.v28 = 0;
                    self.enter(l, 0x83);
                } else {
                    l.nx += d;
                    if !self.skilled(l, &[(5, 0x2a), (3, 0x12)]) {
                        l.nx -= d;
                        l.dir = -l.dir;
                    }
                }
            }
            // Out of the water ($7b5a).
            0x83 => {
                l.frame += 1;
                if l.v28 != 0 && l.frame == 3 || l.frame >= 13 {
                    return self.go(l, 0);
                }
                l.hot_y = self.m.sb(0x7b98, l.frame - 1) - if l.v28 != 0 { 8 } else { 0 };
            }
            0xb => return self.kayak(l),
            // Slips on ice ($7d06).
            0x6f => {
                if !self.here(l) {
                    return self.go(l, 0x40);
                }
                l.frame += 1;
                if l.frame >= 8 {
                    l.v28 -= 1;
                    if l.v28 == 0 {
                        if l.v2a != l.dir {
                            l.nx -= l.dir;
                        }
                        return self.go(l, 0x6d);
                    }
                    l.frame = 0;
                }
                self.slide(l, 1);
            }
            // Gets up from the ice ($7d4c).
            0x6d => {
                if !self.here(l) {
                    return self.go(l, 0x40);
                }
                let again = match l.frame {
                    4 => 4,
                    9 => 6,
                    _ => 0,
                };
                if again != 0 {
                    l.v28 -= 1;
                }
                if again == 0 || l.v28 == 0 {
                    l.frame += 1;
                    if again != 0 {
                        l.v28 = again;
                    }
                }
                if l.frame >= 14 {
                    if !l.can(7) {
                        l.dir = -l.dir;
                    }
                    self.enter(l, 0x6f);
                }
            }
            // Skater ($8c8e).
            0xa => {
                if !self.here(l) {
                    return self.go(l, 0x40);
                }
                l.v28 = if l.v28 + 1 >= 0x20 { 0 } else { l.v28 + 1 };
                l.frame = self.m.sb(0x8cc6, l.v28 * 2);
                self.slide(l, self.m.sb(0x8cc6, l.v28 * 2 + 1));
            }
            // Diver ($7db8).
            0x23 => {
                self.play(l, if l.can(0) { 0x7e48 } else { 0x7e38 });
                if !l.can(0) && l.frame <= 2 {
                    return true;
                }
                if self.fly_on(l, 0).is_some() {
                    (l.nx, l.ny) = self.free;
                    l.ny += 1;
                    if self.here(l) {
                        return self.land_hard(l);
                    }
                    l.v28 = -l.v28 >> 2;
                    l.v2a >>= 1;
                    self.enter(l, 0x41);
                }
            }
            // Jumps ($7e56, $917c).
            1 => {
                self.play(l, if l.can(0) { 0x7ed8 } else { 0x7ed0 });
                return match self.fly_low(l, 9) {
                    None => self.glide_on(l),
                    Some(h) if h >= 0 => self.land_or_turn(l),
                    Some(_) => self.bump_head(l),
                };
            }
            0x86 => {
                self.play(l, 0x9254);
                match self.fly_on(l, 9) {
                    None => return self.glide_on(l),
                    Some(h) if h < 0 => return self.bump_head(l),
                    _ => {}
                }
                let stuck = self.solid(l.nx, l.ny - 1) && self.solid(l.nx, l.ny - 2) && self.solid(l.nx - l.dir, l.ny - 1);
                if stuck {
                    return self.land_hard(l);
                }
                if !self.finds_ground(l) {
                    return self.turn_at_wall(l);
                }
                if l.fall as u16 > 0x40 {
                    return self.land_hard(l);
                }
                self.enter(l, 9);
            }
            // Thrown or falling fast ($7fb0).
            0x41 => {
                l.frame = (l.frame + 1) & 7;
                match self.fly_on(l, 9) {
                    None => {
                        if l.v2a >= 0 && l.v28.abs() < 2 {
                            self.skilled(l, &[(2, 0x16), (6, 0x28)]);
                        }
                    }
                    Some(h) if h >= 0 => return self.crash(l),
                    Some(_) => {
                        (l.nx, l.ny) = self.free;
                        if (l.nx, l.ny + 1) == self.target {
                            l.ny += 1;
                            return self.go(l, 0x40);
                        }
                        l.v28 = 0;
                        l.v2a = if l.v2a < 0 { 0 } else { l.v2a >> 1 };
                    }
                }
            }
            0x25 => return self.super_flight(l),
            // Club basher ($852e).
            0xf => {
                l.frame = if l.frame + 1 >= 0x20 { 0 } else { l.frame + 1 };
                let left = l.dir < 0;
                match l.frame {
                    3..=9 => {
                        let i = l.frame - 3;
                        if self.steel(l, 0x870c + i as u32 * 8, 2) {
                            return self.go(l, 0);
                        }
                        let dx = self.m.sb(0x8744, i * 2) * l.dir;
                        let y = l.ny + self.m.sb(0x8744, i * 2 + 1) - 0x18;
                        self.queue(l.nx + dx - 8, y, -7, i + if left { 7 } else { 0 }, ERASE);
                    }
                    18..=21 | 24 | 25 | 28 | 29 => {
                        let step = self.dig_step(l);
                        if step.is_none() {
                            return true;
                        }
                        let x = l.nx + if left { -13 } else { 10 };
                        if l.frame == 18 && !(0..4).any(|i| self.solid(x + i, l.ny - 5)) {
                            return self.go(l, 0);
                        }
                    }
                    _ => {}
                }
                let dx = self.m.sb(0x8752, l.frame * 2) * l.dir;
                let y = l.ny + self.m.sb(0x8752, l.frame * 2 + 1) - 10;
                self.bob(l.nx + dx - 8, y, 9, l.frame + if left { 0x20 } else { 0 });
            }
            // Fencer ($8792).
            0x1c => {
                l.frame = (l.frame + 1) & 15;
                let left = l.dir < 0;
                match l.frame {
                    8 => {
                        if self.steel(l, 0x88d2, 2) {
                            return self.go(l, 0);
                        }
                        let x = l.nx - if left { 12 } else { 3 };
                        self.queue(x, l.ny - 16, -5, left as i16, ERASE);
                    }
                    11 => {
                        let x = l.nx + if left { -12 } else { 10 };
                        if !(0..3).any(|i| self.solid(x + i, l.ny - 3)) {
                            self.enter(l, 0);
                        }
                    }
                    4 | 7 | 12 | 15 => {
                        if self.dig_step(l) == Some(true) {
                            match (1..=4).find(|&k| !self.solid(l.nx, l.ny - k)) {
                                Some(k) => l.ny -= k - 1,
                                None => {
                                    l.nx -= l.dir;
                                    l.dir = -l.dir;
                                    self.enter(l, 0);
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            // Stomper ($88da).
            0x1d => {
                l.frame = if l.frame + 1 >= 8 { 0 } else { l.frame + 1 };
                l.hot_y -= self.m.sb(0x8954, l.frame);
                if l.frame == 7 {
                    if self.steel(l, 0x894c, 2) {
                        return self.go(l, 0);
                    }
                    self.queue(l.nx - 8, l.ny - 6, -4, 0, ERASE);
                    l.ny += 2;
                    if !self.here(l) {
                        self.enter(l, 0x40);
                    }
                }
            }
            // Stacker ($895c).
            0x1f => {
                l.frame = if l.frame + 1 >= 0x20 { 0 } else { l.frame + 1 };
                match l.frame & 15 {
                    7 => {
                        if l.v2e <= 3 {
                            self.sound(0x10);
                        }
                        self.place(l.nx - if l.dir < 0 { 8 } else { 7 }, l.ny - 6, 3, l.frame >> 4);
                    }
                    0 => {
                        l.v2e -= 1;
                        if l.v2e == 0 {
                            return self.go(l, 0x7b);
                        }
                        if self.solid(l.nx, l.ny - 10) {
                            return self.go(l, 0);
                        }
                        l.hot_y = -11;
                    }
                    11 => {
                        l.ny -= 2;
                        l.hot_y = -9;
                    }
                    12 => {
                        l.dir = -l.dir;
                        l.hot_x = if l.dir < 0 { -8 } else { -7 };
                        l.nx -= l.dir;
                    }
                    _ => {}
                }
            }
            // Platformer ($8a8c).
            0x22 => {
                l.frame += 1;
                if l.frame >= 0x26 {
                    l.v2e -= 1;
                    if l.v2e == 0 {
                        return self.go(l, 0x7c);
                    }
                    l.frame = 0x16;
                }
                let (x, left) = (l.nx + l.dir, l.dir < 0);
                match l.frame {
                    10 => {
                        self.place(x - if left { 9 } else { 5 }, l.ny - 8, 4, 0);
                        if self.solid(x + 5 * l.dir, l.ny - 2) {
                            self.enter(l, 0);
                        }
                    }
                    28 => {
                        if l.v2e <= 3 {
                            self.sound(0x10);
                        }
                        self.place(x - if left { 8 } else { 6 }, l.ny - 6, 4, 0);
                        if self.solid(x + 4 * l.dir, l.ny) {
                            self.enter(l, 0);
                        }
                    }
                    14 => {
                        l.nx = x;
                        l.ny -= 1;
                    }
                    15 => l.ny -= 1,
                    16 | 18 | 19 | 20 | 29 | 31 | 33 | 35 => {
                        l.nx = x;
                        if self.solid(x - left as i16, l.ny - 1) {
                            self.enter(l, 0x7c);
                        }
                    }
                    _ => {}
                }
            }
            0x2a => return self.climb_rock(l),
            // Slider ($8d42).
            0x29 => {
                l.frame = if l.frame + 1 >= 12 { 10 } else { l.frame + 1 };
                l.hot_y = self.m.sb(0x8db2, l.frame);
                let n = match l.frame {
                    ..9 => return true,
                    9 => 6,
                    _ => 2,
                };
                for _ in 0..n {
                    l.ny += 1;
                    if self.here(l) {
                        return self.go(l, 0);
                    }
                }
                if !self.solid(l.nx - l.dir, l.ny - 6) {
                    l.nx -= l.dir;
                    l.ny += 2;
                    self.enter(l, 0x84);
                }
            }
            0x2d => return self.roper(l),
            // Pulls itself up ($925c).
            0x85 => {
                if !self.solid(l.nx, l.ny - 9) {
                    return self.go(l, 0x40);
                }
                l.frame += 1;
                if l.frame >= 5 {
                    // The last picture is not stored.
                    l.frame -= 1;
                    l.dir = -l.dir;
                    if !self.skilled(l, &[(5, 0x2a)]) {
                        l.ny -= 1;
                        self.skilled(l, &[(3, 0x12)]);
                    }
                }
            }
            // Slides down a wall ($9298).
            0x84 => {
                let up = |s: &Sim, l: &Lem, dy| s.column(l.nx, l.ny, dy, 4);
                let mut ground = up(self, l, 0);
                if !ground {
                    let mut lets_go = up(self, l, -4) || !self.solid(l.nx, l.ny - 10);
                    if !lets_go {
                        let f = l.frame + 1;
                        if f >= 8 {
                            l.v28 -= 1;
                            lets_go = l.v28 == 0;
                        }
                        if !lets_go {
                            l.frame = if f >= 8 { 1 } else { f };
                            return true;
                        }
                    }
                    l.nx += l.dir;
                    l.dir = -l.dir;
                    l.ny += 3;
                    ground = up(self, l, 0);
                    if !ground {
                        return self.go(l, 0x40);
                    }
                }
                l.ny -= 1;
                l.dir = -l.dir;
                self.enter(l, 0);
            }
            0x2c => return self.shimmy(l),
            _ => {}
        }
        true
    }

    /// Kayak ($7ba4): gets in, paddles, gets out. `v2a` negative: getting out.
    fn kayak(&mut self, l: &mut Lem) -> bool {
        let ahead = if l.dir < 0 { -5 } else { 4 };
        if l.v2a >= 0 {
            l.frame += 1;
            if l.frame < 0x18 {
                return true;
            }
            if l.frame >= 0x28 {
                l.frame = 0x18;
            }
            let mut stops = None;
            for _ in 0..2 {
                l.nx += l.dir;
                if self.liquid(l.nx + ahead, l.ny) != 1 {
                    stops = Some(0);
                } else if self.solid(l.nx + ahead, l.ny - 1) {
                    stops = Some(1);
                }
                if stops.is_some() {
                    break;
                }
            }
            let Some(n) = stops else { return true };
            l.v28 = n;
            l.v2a = -l.v2a;
            l.frame = 0x18;
        }
        l.frame -= 1;
        if l.frame >= 0 {
            return true;
        }
        l.frame = 0;
        if l.v28 != 0 {
            l.nx += 4 * l.dir;
            l.ny -= 1;
            return self.go(l, 0x83);
        }
        l.nx += ahead;
        if !self.solid(l.nx, l.ny - 9) {
            l.ny -= 9;
            return self.go(l, 0x83);
        }
        if self.skilled(l, &[(5, 0x2a), (3, 0x12)]) {
            return true;
        }
        l.nx -= ahead;
        if self.skilled(l, &[(1, 0xc)]) {
            return true;
        }
        l.state = 0;
        self.go(l, 0x5d)
    }
}
