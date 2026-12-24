//! Helpers shared by many states: terrain probes, thrown movement, wind of the fan, dotted paths.

use crate::{Sim, lem::*, mem::Mem};

/// Quotient of `divu`; on overflow or division by 0 the register keeps its low word (the original
/// would crash on 0).
pub(crate) fn divu(n: u32, d: u16) -> u16 {
    if d == 0 { n as u16 } else { u16::try_from(n / d as u32).unwrap_or(n as u16) }
}

pub(crate) fn sign(v: i16) -> i16 {
    if v < 0 { -1 } else { 1 }
}

/// Force of the fan on a point, before each state's own scaling.
pub(crate) struct Wind {
    x: u16,
    y: u16,
    left: bool,
    up: bool,
}

impl Wind {
    pub(crate) fn side(&self) -> u16 {
        self.x
    }

    fn scaled(&self, shift: u32) -> (i16, i16) {
        let f = |v: u16, neg: bool| {
            let v = (v as i16 >> shift) & 0x3ff;
            if neg { -v } else { v }
        };
        (f(self.x, self.left), f(self.y, self.up))
    }
}

fn decay(v: i16) -> i16 {
    v - (v >> 2)
}

fn step(v: i16) -> i16 {
    (if v < 0 { v + 0x80 } else { v }) >> 8
}

impl Mem {
    /// Signed byte of a table.
    pub(crate) fn sb(&self, table: u32, i: i16) -> i16 {
        self.b(table.wrapping_add(i as i32 as u32)) as i8 as i16
    }
}

impl Sim {
    /// Whether any of `n` pixels upwards from `y + dy` is solid (`$48ac`, `$48c6`).
    pub(crate) fn column(&self, x: i16, y: i16, dy: i16, n: i16) -> bool {
        (0..n).any(|i| self.solid(x, y + dy - i))
    }

    /// Surface of the water at a point: the topmost water pixel within 8 above it (`$47a4`).
    pub(crate) fn surface(&self, x: i16, y: i16) -> Option<i16> {
        let n = (0..9).take_while(|&i| self.cell(x, y - i) & 0x1800 == 0x1000).count() as i16;
        (1..9).contains(&n).then_some(y - n + 1)
    }

    /// Kind of the liquid at a point: 0 = deadly, 1 = water, 2 = ice; -1 = none (`$99aa`).
    pub(crate) fn liquid(&self, x: i16, y: i16) -> i16 {
        let c = self.cell(x, y);
        if c & 0x1800 == 0x1000 { (c >> 22 & 63) as i16 } else { -1 }
    }

    /// Starts a thrown movement (`$2aa6`).
    pub(crate) fn set_velocity(&self, l: &mut Lem, vx: i16, vy: i16) {
        l.v28 = vx.clamp(-8, 8);
        l.v2a = vy.clamp(-8, 8);
        l.v2c = 7 << 8 | self.m.sb(0x4012, l.v2a.abs()) & 0xff;
        l.fall = 0;
    }

    /// One of the prepared throws (`$2a64`).
    pub(crate) fn set_throw(&self, l: &mut Lem, i: i16) {
        let t = 0x2a8c + i as u32 * 6;
        (l.v28, l.v2a, l.v2c) = (self.m.w(t), self.m.w(t + 2), self.m.w(t + 4));
    }

    /// One tick of thrown movement (`$2b14`).
    pub(crate) fn fly(&self, l: &mut Lem) {
        l.nx += l.v28;
        if l.v28.abs() > 1 {
            let n = hi(l.v2c).wrapping_sub(1);
            set_hi(&mut l.v2c, if n < 0 { 7 } else { n });
            if n < 0 {
                l.v28 -= sign(l.v28);
            }
        }
        l.fall = if l.v2a < 0 { 0 } else { l.fall + l.v2a };
        l.ny += l.v2a;
        let n = lo(l.v2c).wrapping_sub(1);
        set_lo(&mut l.v2c, n);
        if n < 0 {
            l.v2a = (l.v2a + 1).min(8);
            set_lo(&mut l.v2c, self.m.sb(0x4012, l.v2a.abs()) as i8);
        }
    }

    /// Landing: walks on, is stunned or dies by the height fallen (`$2a32`). Ends the step.
    pub(crate) fn land(&mut self, l: &mut Lem) -> bool {
        self.enter(l, if l.fall as u16 <= 0x40 { 0 } else if l.fall as u16 <= 0x63 { 0x42 } else { 0x5e });
        true
    }

    /// `$2a46`: landing without the first case.
    pub(crate) fn land_hard(&mut self, l: &mut Lem) -> bool {
        self.enter(l, if l.fall as u16 <= 0x63 { 0x42 } else { 0x5e });
        true
    }

    pub(crate) fn go(&mut self, l: &mut Lem, state: i16) -> bool {
        self.enter(l, state);
        true
    }

    /// A target passed through the ground shortens the fall (`$4984`).
    pub(crate) fn clamp_fall(&self, l: &mut Lem) {
        if l.ny < self.target.1 {
            l.fall = (l.fall - (self.target.1 - l.ny)).max(0);
        }
    }

    // ---- the fan ----------------------------------------------------------------------------

    /// `$d5f4`: distance and its square.
    pub(crate) fn distance(dx: i16, dy: i16) -> (u16, u32) {
        let s = (dx as i32 * dx as i32).wrapping_add(dy as i32 * dy as i32) as u32;
        (s.isqrt() as u16, s)
    }

    pub(crate) fn wind(&self, x: i16, y: i16) -> Wind {
        let (dx, dy) = (x - self.mouse.0, y - self.mouse.1);
        let (dist, square) = Sim::distance(dx, dy);
        let (dist, square) = (dist.wrapping_add(1), square.wrapping_add(1));
        let force = divu(self.fan_force, square as u16) as u32;
        let angle = self.m.sb(0x38206, divu((dy.unsigned_abs() as u32) << 8, dist) as i16) as i32 * 2;
        let part = |table: u32| (force * self.m.u(table.wrapping_add(angle as u32)) as u32 >> 6) as u16;
        Wind { x: part(0x37f36), y: part(0x37e82), left: dx < 0, up: dy < 0 }
    }

    /// `$d120`.
    pub(crate) fn wind_lift(&mut self, l: &mut Lem) {
        let (_, y) = self.wind(l.nx, l.ny - 2).scaled(1);
        self.rise(l, y + l.v2a - self.lift);
    }

    /// `$d184`.
    pub(crate) fn wind_sink(&mut self, l: &mut Lem) {
        let (_, y) = self.wind(l.nx, l.ny - 2).scaled(3);
        self.rise(l, y + l.v2a + 0x96);
    }

    fn rise(&mut self, l: &mut Lem, v: i16) {
        l.v2a = decay(if v < 0 { v + 0x80 } else { v });
        l.ny += l.v2a >> 8;
    }

    /// `$d1e8`.
    pub(crate) fn wind_float(&mut self, l: &mut Lem) {
        let (x, y) = self.wind(l.nx, l.ny - 5).scaled(2);
        let bias = |v: i16| if v < 0 { v + 0x80 } else { v };
        l.v28 = decay(bias(x + l.v28));
        l.v2a = decay(bias(y + l.v2a - self.lift));
        l.nx += l.v28 >> 8;
        l.ny += l.v2a >> 8;
    }

    /// `$d278`, `$d3fa`: both axes, with the state's height and strength.
    pub(crate) fn wind_push(&mut self, l: &mut Lem, up: i16, shift: u32) -> (i16, i16) {
        let (x, y) = self.wind(l.nx, l.ny - up).scaled(shift);
        l.v28 = decay(x + l.v28);
        l.v2a = decay(y + l.v2a);
        let (dx, dy) = (step(l.v28), step(l.v2a));
        l.nx += dx;
        l.ny += dy;
        (dx, dy)
    }

    /// `$d304`: sideways only, turning the lemming.
    pub(crate) fn wind_side(&mut self, l: &mut Lem) {
        let (x, _) = self.wind(l.nx, l.ny - 8).scaled(2);
        l.v28 = decay(x + l.v28);
        let dx = step(l.v28);
        if dx != 0 {
            l.dir = sign(dx);
        }
        l.nx += dx;
    }

    /// `$d37a`: sideways, falling one pixel more.
    pub(crate) fn wind_drop(&mut self, l: &mut Lem) {
        let w = self.wind(l.nx, l.ny - 0x10);
        let x = (w.x as i16 & 0x3ff) >> 1;
        l.v28 = decay(l.v28 + if w.left { -x } else { x });
        l.v2a = decay(l.v2a);
        l.nx += step(l.v28);
        l.ny += step(l.v2a) + 1;
    }

    /// `$d486`: flies on by itself, climbing while `v2c` lasts.
    pub(crate) fn wind_glide(&mut self, l: &mut Lem) {
        let (dx, _) = self.wind_push(l, 6, 1);
        if dx != 0 {
            l.dir = sign(dx);
        }
        l.nx += l.dir;
        l.v2c -= 1;
        if l.v2c >= 0 {
            l.ny -= 1;
        }
    }

    // ---- dotted paths -----------------------------------------------------------------------

    /// Draws a path of single pixels from a table of directions (`$1c0a`), on the last tick of a pass.
    /// `mask` selects which pixels of a terrain word can stop it. Returns the pixels left when stopped.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn path(&mut self, x: i16, y: i16, table: u32, i: i16, dir: i16, mask: u16, count: u8) -> Option<u8> {
        if self.left != 1 {
            return None;
        }
        let mut a = table.wrapping_add(self.m.w(table.wrapping_add(i as i32 as u32 * 2)) as i32 as u32);
        let mut n = if count == 0 { self.m.b(a) } else { count };
        let dx = self.m.sb(a, 1);
        let (mut x, mut y) = (x + if dir < 0 { -dx } else { dx }, y + self.m.sb(a, 2));
        a += 3;
        let mut low = false;
        // The address is carried along, so a path that leaves the map sideways reads the row above or below.
        let (mut p, mut b) = self.ptr(x, y);
        self.paths.push(self.dots.len());
        loop {
            self.dots.push((x, y));
            if self.word(p) & mask & b != 0 {
                return Some(n);
            }
            n = n.wrapping_sub(1);
            if n == 0 {
                return None;
            }
            let v = self.m.b(a);
            let mut code = if low { v & 15 } else { v >> 4 };
            a += low as u32;
            low = !low;
            if dir < 0 {
                code = (code + 8) & 15;
            }
            // 0-7 clockwise from up, 8-15 counterclockwise from up.
            let c = if code < 8 { code } else { (16 - code) & 7 };
            let dy = [-1, -1, 0, 1, 1, 1, 0, -1][c as usize];
            let dx = [0, 1, 1, 1, 0, -1, -1, -1][c as usize];
            (x, y) = (x + dx, y + dy);
            p += dy as i32 * self.cols as i32;
            if dx != 0 {
                (p, b) = self.beside((p, b), dx);
            }
        }
    }
}
