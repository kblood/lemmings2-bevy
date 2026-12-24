//! Movement bound to surfaces: magno boots, skis, roller skates, icy ground.

use crate::{Sim, lem::*};

/// Pixel offsets of the eight directions used below.
const UP: [(i16, i16); 8] = [(0, -1), (1, 0), (0, 1), (-1, 0), (1, -1), (1, 1), (-1, 1), (-1, -1)];
const ALONG: [(i16, i16); 16] = [
    (1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, 1), (-1, -1), (1, -1),
    (-1, 0), (0, -1), (1, 0), (0, 1), (-1, -1), (1, -1), (1, 1), (-1, 1),
];

/// Rounds towards 0, as the program does with bytes in sixteenths.
fn sixteenth(v: i8) -> i16 {
    v as i16 / 16
}

impl Sim {
    /// Magno boots (`$6820`): walks around everything. `v28`: orientation 0-7, `v2a`: frame offset, `v2c`-`v2e`:
    /// where it last made progress and for how long it has not.
    pub(crate) fn magnetic(&mut self, l: &mut Lem) -> bool {
        const FOOT: u32 = 0x68c6;
        let foot = |s: &Sim, f: i16| {
            let t = FOOT + ((f as u16 >> 1) & 0xfc) as u32;
            (s.m.w(t), s.m.w(t + 2))
        };
        let (fx, fy) = foot(self, l.frame);
        l.frame = (l.frame + 1) & 7;
        l.nx -= fx;
        l.ny -= fy;
        let drop = |s: &mut Sim, l: &mut Lem| {
            let (fx, fy) = foot(s, l.frame);
            l.nx += fx;
            l.ny += fy;
            if s.m.b(0x6c6c + if l.dir < 0 { 8 } else { 0 } + hi(l.v28) as u8 as u32) != 0 {
                l.dir = -l.dir;
            }
            l.frame = 0;
            s.go(l, 0x40)
        };
        if !self.bit(l.ptr, l.bit) {
            return drop(self, l);
        }
        let way = ((l.v28 & 7) + if l.dir < 0 { 8 } else { 0 }) as usize;
        let turn = 0x6876 + way as u32 * 4;
        let turns = [0, 1, 2, 3].map(|i| self.m.b(turn + i) as i16);
        if self.m.b(0x68b6 + (l.frame & 7) as u32 + if l.v28 & 4 != 0 { 8 } else { 0 }) != 0 {
            if (l.nx - l.v2c) & 0xfc == 0 && (l.ny as i8).wrapping_sub(hi(l.v2e)) as u8 & 0xfc == 0 {
                let n = lo(l.v2e).wrapping_add(1);
                if n == 15 {
                    return drop(self, l);
                }
                set_lo(&mut l.v2e, n);
            } else {
                l.v2c = l.nx;
                l.v2e = (l.ny as i8 as i16) << 8;
            }
            let (along, up) = (ALONG[way], UP[way & 7]);
            let down = (-up.0, -up.1);
            let start = (l.nx, l.ny);
            // Moves by a list of steps; the end point and whether it is solid.
            let steps = |s: &Sim, list: &[(i16, i16)]| {
                let p = list.iter().fold(start, |p, d| (p.0 + d.0, p.1 + d.1));
                (p, s.solid(p.0, p.1))
            };
            let (p1, _) = steps(self, &[along]);
            // The new place, or the orientation shown while turning on the spot.
            let mut turning = None;
            let at = if self.solid(p1.0 + up.0, p1.1 + up.1) {
                if steps(self, &[along, up, up]).1 {
                    let (p, hit) = steps(self, &[along]);
                    l.v28 = turns[3];
                    turning = Some(turns[2]);
                    if hit { p } else { start }
                } else if steps(self, &[along, up, up, along]).1 && !steps(self, &[along, up, up, along, up]).1 {
                    set_lo(&mut l.v28, turns[2] as i8);
                    l.v2a = (l.v28 << 3) << 8 | (l.v2a & 0xff);
                    start
                } else {
                    steps(self, &[up, along]).0
                }
            } else if self.solid(p1.0, p1.1) {
                p1
            } else if !steps(self, &[along, down]).1 {
                set_lo(&mut l.v28, turns[1] as i8);
                turning = Some(turns[0]);
                start
            } else if !steps(self, &[along, down, along]).1 {
                set_lo(&mut l.v28, turns[0] as i8);
                l.v2a = (l.v28 << 3) << 8 | (l.v2a & 0xff);
                start
            } else {
                steps(self, &[along, down]).0
            };
            (l.nx, l.ny) = at;
            (l.ptr, l.bit) = self.ptr(at.0, at.1);
            if let Some(o) = turning {
                l.frame |= o << 3;
                let (fx, fy) = foot(self, l.frame);
                l.nx += fx;
                l.ny += fy;
                l.v2a = (l.v28 << 3) << 8 | (l.v2a & 0xff);
                return true;
            }
        }
        l.frame += hi(l.v2a) as u8 as i16;
        let (fx, fy) = foot(self, l.frame);
        l.nx += fx;
        l.ny += fy;
        true
    }

    /// Distance to the ground line from a point: up negative, down positive (`$6fa4`).
    fn slope(&self, x: i16, y: i16) -> i16 {
        if self.solid(x, y) {
            -(1..=10).find(|&k| !self.solid(x, y - k)).unwrap_or(11)
        } else {
            (1..=11).find(|&k| self.solid(x, y + k)).unwrap_or(12) - 1
        }
    }

    /// Speeds in sixteenths of a pixel stay within 2-5 along, 5 up or down (`$4294`).
    fn limit_speed(l: &mut Lem) {
        let (vx, vy) = (hi(l.v28), lo(l.v28));
        let vx = if vx < 0 { vx.clamp(-0x50, -0x20) } else { vx.clamp(0x20, 0x50) };
        l.v28 = (vx as i16) << 8 | vy.clamp(-0x50, 0x50) as u8 as i16;
    }

    /// Skier (`$6dee`, `skis`) and roller (`$7240`): rides over the ground, faster downhill. `v28`: speed as
    /// two bytes, `v2a`-`v2c`: the last four slopes, `v2e` low: already moving this tick.
    pub(crate) fn ride(&mut self, l: &mut Lem, skis: bool) {
        let me = if skis { 0x1e } else { 0xd };
        l.ny -= 1;
        let start_y = l.ny;
        Sim::limit_speed(l);
        let (speed, vy) = (hi(l.v28).unsigned_abs() as i16 >> 4, sixteenth(lo(l.v28)));
        let mut speed_left = speed;
        while speed_left > 0 {
            speed_left -= 1;
            let before = (l.nx, l.ny);
            l.nx += l.dir;
            let d = self.slope(l.nx, l.ny);
            l.ny += d;
            let past = [d as i8, hi(l.v2a), lo(l.v2a), hi(l.v2c)];
            l.v2a = (past[0] as i16) << 8 | past[1] as u8 as i16;
            l.v2c = (past[2] as i16) << 8 | past[3] as u8 as i16;
            let wall = past.iter().take(speed as usize - 1).any(|&p| vy - 5 > p as i16);
            let drops = past[0].wrapping_add(past[1])
                > past[2].wrapping_add(past[3]).wrapping_add(if speed >= 4 { 1 } else { 2 });
            if wall {
                (l.nx, l.ny) = before;
                if speed >= if skis { 3 } else { 4 } {
                    l.ny += 1;
                    self.enter(l, 0x42);
                } else {
                    (l.v2a, l.v2c) = (0, 0);
                    l.dir = -l.dir;
                    l.v28 = (hi(l.v28).wrapping_neg() as i16) << 8 | lo(l.v28).wrapping_neg() as u8 as i16;
                    self.show_ride(l, skis);
                }
                set_lo(&mut l.v2e, 0);
                return;
            }
            if drops {
                (l.nx, l.ny) = before;
                let (vx, vy) = (sixteenth(hi(l.v28)), sixteenth(lo(l.v28)));
                self.set_velocity(l, (speed_left * l.dir).clamp(-5, 5), 0);
                if lo(l.v2e) == 0 {
                    set_lo(&mut l.v2e, -1);
                    l.ny -= 1;
                    self.ride_fall(l, skis);
                }
                l.v28 = if (l.dir < 0) != (vx < 0) { -vx } else { vx };
                l.v2a = vy;
                self.enter(l, if skis { 0x87 } else { 0x88 });
                if !skis {
                    self.roll(l, l.v28.abs(), l.v2a.abs());
                    l.ny += 1;
                }
                set_lo(&mut l.v2e, 0);
                return;
            }
            let at = (l.nx, l.ny);
            l.ny += skis as i16;
            self.flat = d == 0;
            self.contact(l);
            self.flat = false;
            (l.nx, l.ny) = at;
            if l.gone() || l.state != me {
                l.ny += skis as i16;
                set_lo(&mut l.v2e, 0);
                return;
            }
        }
        let dy = (l.ny - start_y).clamp(-5, 5);
        let mut vx = hi(l.v28);
        if dy == 0 || !skis && dy == -1 {
            let (goal, by) = if skis { (0x20i8, 1) } else { (0x30, 2) };
            let goal = if vx < 0 { -goal } else { goal };
            // Towards the cruising speed; the kinds differ in how fast they speed up.
            vx += match (vx.cmp(&goal), vx < 0) {
                (std::cmp::Ordering::Equal, _) => 0,
                (std::cmp::Ordering::Less, true) => 1,
                (std::cmp::Ordering::Greater, true) => -by,
                (std::cmp::Ordering::Less, false) => by,
                (std::cmp::Ordering::Greater, false) => -1,
            };
        } else {
            let d = if dy < 0 { dy + if skis { 1 } else { 2 } } else { dy };
            vx = vx.wrapping_add((d * l.dir) as i8);
        }
        l.v28 = (vx as i16) << 8 | (dy << 4) & 0xff;
        if vx.unsigned_abs() >> 4 < 2 {
            l.ny += 1;
            self.enter(l, 0);
        } else {
            self.show_ride(l, skis);
        }
        set_lo(&mut l.v2e, 0);
    }

    /// Picture for the speed and the slope (`$6f42`, `$739a`).
    fn show_ride(&mut self, l: &mut Lem, skis: bool) {
        Sim::limit_speed(l);
        l.ny += 1;
        let (vx, vy) = (hi(l.v28).unsigned_abs() as i16 >> 4, sixteenth(lo(l.v28)));
        if !skis {
            if l.frame <= 2 {
                l.frame += 1;
            } else {
                self.roll(l, vx, vy.abs());
            }
            return;
        }
        let tilt = hi(l.v2e);
        if vx < 3 && tilt == 0 {
            l.frame = if l.frame + 1 < 16 { l.frame + 1 } else { 0 };
        } else {
            // Slow with a tilt set: only clears it first.
            let tilt = if vx < 3 { 0 } else { tilt };
            let base = (vx.max(3) - 3) * 3 + 0x11;
            let new = if tilt != 0 { 0 } else { -vy.signum() as i8 };
            l.frame = base + if tilt != 0 { tilt as i16 } else { new as i16 };
            set_hi(&mut l.v2e, new);
        }
        let i = self.m.sb(0x4270, vx + vy * 6);
        self.path(l.nx - 7 * l.dir, l.ny - 8, 0x38e9e, i, l.dir, 0, 0);
    }

    fn roll(&self, l: &mut Lem, vx: i16, vy: i16) {
        l.frame += self.m.w(0x43cc + vx.max(vy) as u16 as u32 * 2);
        if l.frame >= 0x13 {
            l.frame -= 0x10;
        }
    }

    /// The same in the air (`$7062`, `$748a`).
    pub(crate) fn ride_fall(&mut self, l: &mut Lem, skis: bool) {
        let hit = self.fly_low(l, 9);
        if hit.is_none_or(|h| h >= 0 && !self.finds_ground(l)) {
            if hit.is_some() {
                l.nx -= l.dir;
                self.bounce(l, 1);
            }
            if skis {
                l.frame = (l.v28.abs().max(3) - 3) * 3 + 0x10;
                l.ny += 1;
                self.path(l.nx - 7 * l.dir, l.ny - 8, 0x38e9e, 5, l.dir, 0, 0);
            } else {
                self.roll(l, l.v28.abs(), l.v2a.abs());
                l.ny += 1;
            }
        } else if hit == Some(-1) {
            self.bump_head(l);
        } else {
            (l.nx, l.ny) = self.free;
            l.ny += 1;
            if l.fall as u16 > 0x40 {
                self.enter(l, if l.fall as u16 > 0x63 { 0x5e } else { 0x42 });
            } else {
                l.v28 += if l.dir < 0 { -1 } else { 1 };
                let vx = l.v28 << 4;
                l.v28 = ((self.target.0 - self.free.0) << 4) << 8;
                if lo(l.v2e) == 0 {
                    set_lo(&mut l.v2e, -1);
                    (l.v2a, l.v2c) = (0, 0);
                    self.ride(l, skis);
                }
                l.v28 = (if (l.dir < 0) != (vx < 0) { -vx } else { vx }) << 8;
                self.enter(l, if skis { 0x1e } else { 0xd });
            }
        }
        set_lo(&mut l.v2e, 0);
    }

    /// One tick of flight; what it hit, as `travel` says (`$7f7a`).
    pub(crate) fn fly_on(&mut self, l: &mut Lem, head: i16) -> Option<i16> {
        let at = (l.nx, l.ny);
        self.fly(l);
        self.target = (l.nx, l.ny);
        (l.nx, l.ny) = at;
        self.hit_test(l, head)
    }

    /// The same, one pixel above the ground line (`$7f94`).
    pub(crate) fn fly_low(&mut self, l: &mut Lem, head: i16) -> Option<i16> {
        let at = (l.nx, l.ny);
        self.fly(l);
        self.target = (l.nx, l.ny);
        (l.nx, l.ny) = (at.0, at.1 - 1);
        self.hit_test(l, head)
    }

    fn hit_test(&mut self, l: &mut Lem, head: i16) -> Option<i16> {
        let hit = self.travel(l, head);
        if hit.is_some() {
            self.clamp_fall(l);
        }
        hit
    }

    /// After a hit: whether it can stand there, moving it out of the ground (`$7ee2` and copies).
    /// False: it hit a wall, and is still in it.
    pub(crate) fn finds_ground(&mut self, l: &mut Lem) -> bool {
        if !self.solid(l.nx, l.ny - 1) {
        } else if !self.solid(l.nx, l.ny - 2) {
            l.ny -= 1;
        } else if self.solid(l.nx - l.dir, l.ny - 1) {
            (l.nx, l.ny) = self.free;
        } else if self.solid(l.nx - l.dir, l.ny) {
            l.nx -= l.dir;
        } else {
            return false;
        }
        true
    }

    /// Turns back from a wall, losing speed.
    pub(crate) fn bounce(&self, l: &mut Lem, shift: u32) {
        l.dir = -l.dir;
        // The order of halving and negating matters for odd speeds.
        l.v28 = if l.dir < 0 { -l.v28 >> shift } else { -(l.v28 >> shift) };
    }

    /// `$7e9a`: falls straight down.
    pub(crate) fn bump_head(&mut self, l: &mut Lem) -> bool {
        (l.nx, l.ny) = self.free;
        l.v28 = 0;
        l.v2a = if l.v2a < 0 { 0 } else { l.v2a >> 1 };
        self.go(l, 0x41)
    }

    /// Slides `n` pixels over ice; stops where it ends (`$8d06`).
    pub(crate) fn slide(&mut self, l: &mut Lem, n: i16) {
        for _ in 0..n {
            l.nx += l.dir;
            let ice = self.liquid(l.nx, l.ny) == 2;
            let step = ice && self.solid(l.nx, l.ny - 1);
            if !ice || step {
                l.ny -= step as i16;
                l.nx -= l.dir;
                self.basher = true;
                self.enter(l, 0);
                return;
            }
        }
    }
}
