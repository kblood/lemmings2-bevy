//! Projectiles (`$ce160`, 6 x 32 bytes), their ropes (`$ce27a`) and splashes (`$ce220`).
//!
//! Record: 0 x, 2 y, 4/6 position x8 or target, 8/a velocity, c/e counters or signs, 10/12 tip,
//! 14/16 line error and speed, 18 direction 0-31, 1a movement (0 free, 1 held, 2/3 straight, 4 falling),
//! 1c state shown, 1e type (0 spinning, 1 thrown, 2 bomb, 3 spear or arrow, 4 roped, 5 other).

use crate::{Bob, Sim, lem::*, motion::divu, terrain::{DRAW, ERASE}};
use crate::prelude::*;

pub(crate) const SHOTS: u32 = 0xce160;
const SPLASHES: u32 = 0xce220;
const LINE: u32 = 0xce250;
const ROPES: u32 = 0xce27a;
const ROPE_SIZE: u32 = 0x112;

impl Sim {
    fn shot(i: i16) -> u32 {
        SHOTS + i as u32 * 32
    }

    pub(crate) fn free_shot(&self) -> Option<i16> {
        (0..6).find(|&i| self.m.w(Sim::shot(i) + 0x1a) == 0)
    }

    pub(crate) fn drop_shot(&mut self, i: i16) {
        self.m.set(Sim::shot(i) + 0x1a, 0);
    }

    /// Whether one of type 5 is under way (`$397a`).
    pub(crate) fn special_shot(&self) -> bool {
        (0..6).map(Sim::shot).any(|p| self.m.w(p + 0x1a) != 0 && self.m.w(p + 0x1e) == 5)
    }

    /// Direction 0-31 of a velocity (`$321a`).
    pub(crate) fn angle(&self, vx: i16, vy: i16, table: u32) -> i16 {
        let q = |v: i16| if v == 0 { 0 } else if v < 0 { (v >> 3).max(-8) } else { ((v >> 3) + 1).min(8) };
        let (x, y) = (q(vx), q(vy));
        let (a, b) = (x.abs(), y.abs());
        let d = match (x < 0, y < 0) {
            (false, false) => self.m.sb(table, b * 9 + a) & 0xff,
            (true, false) => (self.m.sb(table, a * 9 + b) & 0xff) + 8,
            (false, true) => (self.m.sb(table, a * 9 + b) & 0xff) + 0x18,
            (true, true) => (self.m.sb(table, b * 9 + a) & 0xff) + 0x10,
        };
        if d < 0x20 { d } else { 0 }
    }

    /// Point at a direction from another (`$36ce`).
    pub(crate) fn around(&self, x: i16, y: i16, dir: i16, table: u32) -> (i16, i16) {
        let t = table + (dir as u32 & 7) * 4;
        let (a, b) = (self.m.w(t), self.m.w(t + 2));
        let (dx, dy) = match dir {
            ..8 => (a, b),
            8..16 => (-b, a),
            16..24 => (-a, -b),
            _ => (b, -a),
        };
        (x + dx, y + dy)
    }

    /// Whether the line to `target` meets the ground; the last free point goes to `free` (`$3714`).
    /// Returns the end point and whether it was stopped.
    pub(crate) fn sweep(&mut self, mut x: i16, mut y: i16) -> (i16, i16, bool) {
        let (tx, ty) = self.target;
        let (mut dx, mut dy, mut sx, mut sy) = (tx - x, ty - y, 1, 1);
        if dx < 0 {
            (dx, sx) = (-dx, -1);
        }
        if dy < 0 {
            (dy, sy) = (-dy, -1);
        }
        let flat = dy <= dx;
        let (long, short) = if flat { (dx, dy) } else { (dy, dx) };
        let mut e = long >> 1;
        for _ in 0..long {
            if flat { x += sx } else { y += sy }
            e -= short;
            if e < 0 {
                if flat { y += sy } else { x += sx }
                e += long;
            }
            let low = self.solid(x, y);
            if low || self.solid(x, y - 1) {
                if !low {
                    y -= 1;
                }
                let back = e - long + short >= 0;
                self.free = match flat {
                    true => (x - sx, if back { y - sy } else { y }),
                    false => (if back { x - sx } else { x }, y - sy),
                };
                return (x, y, true);
            }
        }
        self.free = (x, y);
        (x, y, false)
    }

    /// Moves a diamond of radius `r` along a line; the last free point if it meets the ground (`$3822`).
    fn sweep_wide(&mut self, mut x: i16, mut y: i16, tx: i16, ty: i16, r: i16) -> Option<(i16, i16)> {
        self.seg = r;
        let (mut dx, mut dy, mut sx, mut sy) = (tx - x, ty - y, 1, 1);
        if dx < 0 {
            (dx, sx) = (-dx, -1);
        }
        if dy < 0 {
            (dy, sy) = (-dy, -1);
        }
        let flat = dy <= dx;
        let (long, short) = if flat { (dx, dy) } else { (dy, dx) };
        let mut e = long >> 1;
        for _ in 0..long {
            if flat { x += sx } else { y += sy }
            e -= short;
            if e < 0 {
                if flat { y += sy } else { x += sx }
                e += long;
            }
            if [(r, 0), (2 * r, r), (r, 2 * r), (0, r)].iter().any(|&(a, b)| self.solid(x + a, y + b)) {
                // The program steps back as if the line were flat in both cases.
                return Some((x - sx, if e - dx + dy >= 0 { y - sy } else { y }));
            }
        }
        None
    }

    /// Aims a straight shot; false when too close or its tip is in the ground (`$30ca`).
    pub(crate) fn launch(&mut self, p: u32, x: i16, y: i16, tx: i16, ty: i16) -> bool {
        self.m.set(p, x);
        self.m.set(p + 2, y);
        let (mut dx, mut dy) = (tx - x, ty - y);
        if dx.abs() < 0x10 && dy.abs() < 0x10 {
            return false;
        }
        let (dist, _) = Sim::distance(dx, dy);
        let square = (dy as i32 * dy as i32) as u32;
        let slope = divu(square & 0xffff_0000 | (dy.unsigned_abs() as u32) << 8 & 0xffff, dist);
        let angle = self.m.sb(0x38206, slope as i16) as u16 >> 2;
        let reach = self.m.sb(0x401c, angle as i16);
        let mut speed = dist as i16;
        if speed > self.seg {
            let cut = |v: i16| (((v as i32) << self.shift) / speed as i32) as i16;
            (dx, dy) = (cut(dx), cut(dy));
            speed = self.seg;
        }
        self.seg = speed;
        self.m.set(p + 0x16, speed >> 3);
        dx = (dx as i32 * reach as i32) as i16 >> self.shift;
        dy = (dy as i32 * reach as i32) as i16 >> self.shift;
        for (o, v) in [(4, x + dx), (6, y + dy), (8, dx), (0xa, dy)] {
            self.m.set(p + o, v);
        }
        self.m.set(p + 0xc, if dx < 0 { -1 } else { 1 });
        self.m.set(p + 0xe, if dy < 0 { -1 } else { 1 });
        let flat = dx.abs() > dy.abs();
        self.m.set(p + 0x1a, if flat { 2 } else { 3 });
        self.m.set(p + 0x14, dx.abs().max(dy.abs()) >> 1);
        let dir = self.angle(dx, dy, 0x4034);
        self.m.set(p + 0x18, dir);
        let tip = self.around(x, y, dir, 0x4086);
        if self.solid(tip.0, tip.1) {
            self.m.set(p + 0x1a, 0);
            return false;
        }
        self.m.set(p + 0x10, tip.0);
        self.m.set(p + 0x12, tip.1);
        true
    }

    /// The thrower lets go at the mouse position (`$3ab6`).
    pub(crate) fn launch_spear(&mut self, x: i16, y: i16) -> bool {
        let Some(i) = self.free_shot() else { return false };
        if !self.held {
            return false;
        }
        let p = Sim::shot(i);
        self.m.set(p + 0x1a, 1);
        self.m.set(p + 0x1e, 3);
        (self.seg, self.shift) = (0x40, 6);
        let ok = self.launch(p, x, y, self.mouse.0, self.mouse.1);
        if !ok {
            self.m.set(p + 0x1a, 0);
            self.m.set(p + 0x1e, 0);
        }
        ok
    }

    /// The same with a rope (`$39fa`).
    pub(crate) fn launch_rope(&mut self, l: &mut Lem, x: i16, y: i16) -> bool {
        let Some(i) = self.free_shot() else { return false };
        if !self.held {
            return false;
        }
        let p = Sim::shot(i);
        let rope = (0..4).map(|k| ROPES + k * ROPE_SIZE).find(|&r| self.m.w(r + 0x104) == 0);
        if let Some(r) = rope {
            l.v26 = i;
            self.m.set(p + 0x1a, 1);
            self.m.set(p + 0x1e, 4);
            (self.seg, self.shift) = (0x40, 6);
            // Near targets are moved away in the same direction ($3a70).
            let (mut tx, mut ty) = self.mouse;
            let mut far = (tx - x).abs().max((ty - y).abs());
            if (0x10..0x40).contains(&far) {
                let mut n = 0;
                while far < 0x40 {
                    far *= 2;
                    n += 1;
                }
                tx = ((tx - x) << n) + x;
                ty = ((ty - y) << n) + y;
            }
            if self.launch(p, x, y, tx, ty) {
                if tx < x {
                    l.v2a = 1;
                }
                self.m.clear(r, 0x100);
                self.m.setl(r + 0x10e, r);
                self.m.setl(r + 0x10a, p);
                self.m.set(r + 0x100, x);
                self.m.set(r + 0x102, y);
                self.m.set(r + 0x104, 1);
                self.m.set(r + 0x106, 0);
                self.m.set(r + 0x108, self.seg);
                return true;
            }
        }
        l.v26 = 0;
        self.m.set(p + 0x1a, 0);
        self.m.set(p + 0x1e, 0);
        false
    }

    /// Position and velocity of a falling shot (`$3582`).
    fn throw(&mut self, p: u32, x: i16, y: i16, vx: i16, vy: i16) {
        for (o, v) in [(0, x), (4, x << 3), (2, y), (6, y << 3), (8, vx << 3), (0xa, vy << 3), (0xc, self.seg)] {
            self.m.set(p + o, v);
        }
        self.m.setb(p + 0xf, self.m.sb(0x4012, vy.abs()) as u8);
    }

    /// `$3b0c`: type 1. False when there is no room for it.
    pub(crate) fn throw_ball(&mut self, i: i16, x: i16, y: i16, vx: i16, vy: i16) -> bool {
        let p = Sim::shot(i);
        self.seg = 9;
        self.throw(p, x, y, vx, vy);
        // The line from a point to itself is never blocked; the test is without effect.
        self.sweep_wide(x, y, x, y, 2);
        self.m.set(p + 0x1a, 4);
        true
    }

    /// `$3b5c`: type 0.
    pub(crate) fn throw_spinner(&mut self, i: i16, x: i16, y: i16, vx: i16, vy: i16) -> bool {
        let p = Sim::shot(i);
        let tip = self.throw_with_tip(p, x, y, vx, vy, 0x40a6);
        if self.solid(tip.0, tip.1) {
            self.m.set(p + 0x1a, 0);
            return false;
        }
        self.m.set(p + 0x1a, 4);
        self.m.set(p + 0x10, tip.0);
        self.m.set(p + 0x12, tip.1);
        true
    }

    /// `$3bd8`: type 2.
    pub(crate) fn throw_bomb(&mut self, x: i16, y: i16, vx: i16, vy: i16) -> bool {
        let Some(i) = self.free_shot() else { return false };
        let p = Sim::shot(i);
        self.m.set(p + 0x1a, 4);
        self.m.set(p + 0x1e, 2);
        let tip = self.throw_with_tip(p, x, y, vx, vy, 0x40c6);
        self.m.set(p + 0x10, tip.0);
        self.m.set(p + 0x12, tip.1);
        true
    }

    fn throw_with_tip(&mut self, p: u32, x: i16, y: i16, vx: i16, vy: i16, table: u32) -> (i16, i16) {
        self.seg = 9;
        self.throw(p, x, y, vx, vy);
        let dir = self.angle(vx << 3, vy << 3, 0x4034);
        self.m.set(p + 0x18, dir);
        self.around(x, y, dir, table)
    }

    /// Moves all projectiles and ropes, once a tick (`$3c44`).
    pub(crate) fn run_shots(&mut self) {
        for i in 0..6 {
            let p = Sim::shot(i);
            let how = self.m.w(p + 0x1a);
            if how == 0 {
                self.m.set(p + 0x1c, 0);
                continue;
            }
            if self.m.w(p + 0x1c) != 5 {
                self.m.set(p + 0x1c, how);
            }
            if how == 1 {
                continue;
            }
            match self.m.w(p + 0x1e) {
                0 => self.run_spinner(p),
                1 => self.run_ball(p),
                2 => self.run_bomb(p),
                3 => self.run_spear(p, 2),
                4 => self.run_spear(p, 0xb),
                _ => {}
            }
        }
        self.run_ropes();
    }

    fn stop(&mut self, p: u32) {
        self.m.set(p + 0x1a, 0);
        self.m.set(p + 0x1c, 0);
    }

    fn at(&self, p: u32) -> (i16, i16) {
        (self.m.w(p), self.m.w(p + 2))
    }

    /// Falls into water with a splash (`$48e2`).
    fn sinks(&mut self, x: i16, y: i16) -> bool {
        let wet = self.liquid(x, y) == 1;
        if wet {
            self.splash(x, y);
        }
        wet
    }

    /// Whether it is still under way and on the map.
    fn alive(&self, p: u32) -> bool {
        self.m.w(p + 0x1a) != 0 && self.m.w(p + 0x1c) != 5
    }

    fn check_bounds(&mut self, p: u32, x: i16, y: i16) {
        if x >= self.right + 8 || x <= self.limit_left - 8 || y >= self.bottom + 8 {
            self.stop(p);
        } else {
            let shown = if y <= self.limit_top - 8 { 5 } else { self.m.w(p + 0x1a) };
            self.m.set(p + 0x1c, shown);
        }
    }

    fn run_spear(&mut self, p: u32, anim: i16) {
        if self.m.w(p + 0x1a) == 4 {
            self.seg = 0x13;
            self.fall_shot(p);
            if !self.alive(p) {
                return;
            }
            self.turn(p);
        } else {
            self.fly_straight(p);
            if self.m.w(p + 0x1a) == 0 {
                return;
            }
            // At its aim it starts to fall ($33ee).
            let (x, y) = self.at(p);
            let (tx, ty) = (self.m.w(p + 4), self.m.w(p + 6));
            let past = |neg: bool, v: i16, t: i16| if neg { v <= t } else { v >= t };
            if past(self.m.w(p + 0xc) < 0, x, tx) && past(self.m.w(p + 0xe) < 0, y, ty) {
                self.seg = 0x13;
                let (vx, vy) = (self.m.w(p + 8) >> 3, self.m.w(p + 0xa) >> 3);
                self.throw(p, x, y, vx, vy);
                self.m.set(p + 0x1a, 4);
            }
            if self.m.w(p + 0x1c) == 5 {
                return;
            }
        }
        let (x, y) = self.at(p);
        if self.sinks(x, y) {
            return self.stop(p);
        }
        if let Some((x, y)) = self.strike(p, 0x4086) {
            let dir = self.m.w(p + 0x18);
            self.plant(x, y, anim, dir);
        }
    }

    fn turn(&mut self, p: u32) {
        let d = self.angle(self.m.w(p + 8), self.m.w(p + 0xa), 0x4034);
        self.m.set(p + 0x18, d);
    }

    /// Moves the tip to its new place; where it sticks when that is in the ground (`$3448`).
    fn strike(&mut self, p: u32, table: u32) -> Option<(i16, i16)> {
        let ((x, y), dir) = (self.at(p), self.m.w(p + 0x18));
        self.target = self.around(x, y, dir, table);
        let (x, y, hit) = self.sweep(self.m.w(p + 0x10), self.m.w(p + 0x12));
        if !hit {
            self.m.set(p + 0x10, x);
            self.m.set(p + 0x12, y);
            return None;
        }
        self.m.set(p + 0x1a, 0);
        if table == 0x40c6 {
            return Some(self.free);
        }
        let (x, y) = self.around(self.free.0, self.free.1, (dir + 0x10) & 0x1f, table);
        self.m.set(p, x);
        self.m.set(p + 2, y);
        Some((x - 7, y - 7))
    }

    /// Becomes part of the terrain (`$3ee4` and others).
    pub(crate) fn plant(&mut self, x: i16, y: i16, anim: i16, frame: i16) {
        self.bobs.push(Bob { x, y, anim, frame });
        self.queue(x, y, anim, frame, DRAW);
    }

    /// `$34c0`.
    fn fly_straight(&mut self, p: u32) {
        let (mut x, mut y) = self.at(p);
        let (sx, sy) = (self.m.w(p + 0xc), self.m.w(p + 0xe));
        let (vx, vy) = (self.m.w(p + 8).abs(), self.m.w(p + 0xa).abs());
        let mut e = self.m.w(p + 0x14);
        let flat = self.m.w(p + 0x1a) == 2;
        for _ in 0..=self.m.w(p + 0x16) as u16 {
            if flat {
                x += sx;
                e -= vy;
                if e < 0 {
                    y += sy;
                    e += vx;
                }
            } else {
                y += sy;
                e -= vx;
                if e < 0 {
                    x += sx;
                    e += vy;
                }
            }
        }
        if self.m.w(p + 0x1e) != 5 {
            self.check_bounds(p, x, y);
        }
        self.m.set(p, x);
        self.m.set(p + 2, y);
        self.m.set(p + 0x14, e);
    }

    /// Straight flight for the state that owns the shot; its position afterwards.
    pub(crate) fn fly_owned(&mut self, i: i16) -> (i16, i16) {
        self.fly_straight(Sim::shot(i));
        self.at(Sim::shot(i))
    }

    /// `$35c2`: position and velocity in eighths of a pixel.
    fn fall_shot(&mut self, p: u32) {
        let (mut x, mut y) = (self.m.w(p + 4), self.m.w(p + 6));
        let (mut vx, mut vy) = (self.m.w(p + 8), self.m.w(p + 0xa));
        let (mut cx, mut cy) = (self.m.w(p + 0xc), self.m.w(p + 0xe));
        x += vx;
        if !(-8..=8).contains(&vx) {
            let n = lo(cx).wrapping_sub(1);
            set_lo(&mut cx, n);
            if n < 0 {
                vx -= if vx > 0 { 8 } else { -8 };
                cx = self.seg;
            }
        }
        y += vy;
        let n = lo(cy).wrapping_sub(1);
        set_lo(&mut cy, n);
        if n < 0 {
            vy = (vy + 8).min(0x40);
            set_lo(&mut cy, self.m.sb(0x4012, vy.abs() >> 3) as i8);
            cy += vx.abs() >> 4;
        }
        self.check_bounds(p, x >> 3, y >> 3);
        for (o, v) in [(4, x), (6, y), (0, x >> 3), (2, y >> 3), (8, vx), (0xa, vy), (0xc, cx), (0xe, cy)] {
            self.m.set(p + o, v);
        }
    }

    fn run_ball(&mut self, p: u32) {
        let spin = (self.m.w(p + 0x18) + self.m.w(p + 0x16)) & 3;
        self.m.set(p + 0x18, spin);
        let (x, y) = self.at(p);
        self.seg = 9;
        self.fall_shot(p);
        if !self.alive(p) {
            return;
        }
        let (nx, ny) = self.at(p);
        if self.sinks(nx, ny) {
            return self.stop(p);
        }
        if let Some((x, y)) = self.sweep_wide(x, y, nx, ny, 2) {
            self.m.set(p + 0x1a, 0);
            self.plant(x, y, 7, spin);
        }
    }

    fn run_spinner(&mut self, p: u32) {
        self.seg = 9;
        self.fall_shot(p);
        self.turn(p);
        if !self.alive(p) {
            return;
        }
        let (x, y) = self.at(p);
        if self.sinks(x, y) {
            return self.stop(p);
        }
        if let Some((x, y)) = self.strike(p, 0x40a6) {
            let dir = self.m.w(p + 0x18) & 15;
            self.plant(x, y, 6, dir);
        }
    }

    fn run_bomb(&mut self, p: u32) {
        self.seg = 9;
        self.fall_shot(p);
        self.turn(p);
        if !self.alive(p) {
            return;
        }
        let (x, y) = self.at(p);
        if self.sinks(x, y) {
            return self.stop(p);
        }
        if let Some((x, y)) = self.strike(p, 0x40c6) {
            // $3e9a
            self.queue(x - 11, y - 13, -2, 0, ERASE);
            self.bobs.push(Bob { x: x - 15, y: y - 17, anim: 0xa, frame: 0 });
            self.blast(x, y);
        }
    }

    /// An explosion throws the lemmings around it (`$44bc`).
    pub(crate) fn blast(&mut self, x: i16, y: i16) {
        for i in 0..self.lems.len() {
            let mut l = self.lems[i];
            let (dx, dy) = (l.x - x, l.y - y);
            if l.state == 0x19 || !(-0x2f..0x30).contains(&dx) || !(-0x2f..0x30).contains(&dy) {
                continue;
            }
            let vx = match dx {
                0 => 0,
                1.. => 6 - (dx >> 3),
                _ => (-dx >> 3) - 6,
            };
            if dx != 0 {
                l.dir = if dx > 0 { 1 } else { -1 };
            }
            self.set_velocity(&mut l, vx, if vx == 0 { -5 } else { 1 - vx.abs() });
            self.load_anim(&mut l, 0x41);
            self.leave(&mut l);
            self.lems[i] = l;
        }
    }

    // ---- ropes ------------------------------------------------------------------------------

    /// Rope: up to 64 points, 100/102 last end, 104 used, 106 points, 108 longest, 10a shot, 10e next
    /// point (`$459c`).
    fn run_ropes(&mut self) {
        for i in 0..4 {
            let r = ROPES + i * ROPE_SIZE;
            if self.m.w(r + 0x104) == 0 {
                continue;
            }
            let p = self.m.l(r + 0x10a);
            if matches!(self.m.w(p + 0x1c), 0 | 5) {
                self.m.set(r + 0x104, 0);
                continue;
            }
            let (x, y) = (self.m.w(r + 0x100), self.m.w(r + 0x102));
            let (tx, ty) = self.at(p);
            self.m.set(r + 0x100, tx);
            self.m.set(r + 0x102, ty);
            let new = self.line_points(x, y, tx, ty).max(1);
            let (mut to, mut n) = (self.m.l(r + 0x10e), self.m.w(r + 0x106));
            let mut full = false;
            for k in 0..new {
                let v = self.m.l(LINE + k * 4);
                self.m.setl(to, v);
                to += 4;
                n += 1;
                if n >= self.m.w(r + 0x108) {
                    full = true;
                    break;
                }
            }
            if !full {
                self.m.setl(r + 0x10e, to);
                self.m.set(r + 0x106, n);
                let points: Vec<_> = (0..n as u32).map(|k| (self.m.w(r + k * 4), self.m.w(r + k * 4 + 2))).collect();
                if self.left == 1 {
                    // Drawn by single steps in the direction from point to point (`$469e`). They are not
                    // always neighbours: an empty line adds an old point. The same point again is a step down.
                    let (mut x, mut y) = points[0];
                    self.paths.push(self.dots.len());
                    self.dots.push((x, y));
                    for w in points.windows(2) {
                        let (dx, dy) = ((w[1].0 - w[0].0).signum(), (w[1].1 - w[0].1).signum());
                        (x, y) = (x + dx, y + if (dx, dy) == (0, 0) { 1 } else { dy });
                        self.dots.push((x, y));
                    }
                }
                if self.m.w(p + 0x1a) != 0 {
                    continue;
                }
                points.iter().for_each(|&(x, y)| self.set_pixel(x, y));
            }
            self.m.set(p + 0x1c, 0);
            self.m.set(r + 0x104, 0);
        }
    }

    /// Lists the points of a line without its start (`$472e`). None for an empty line: the caller then
    /// takes whatever the list held before.
    fn line_points(&mut self, mut x: i16, mut y: i16, tx: i16, ty: i16) -> u32 {
        let (dx, dy) = ((tx - x).abs(), (ty - y).abs());
        let (sx, sy) = (if tx < x { -1 } else { 1 }, if ty < y { -1 } else { 1 });
        let flat = dy <= dx;
        let (long, short) = if flat { (dx, dy) } else { (dy, dx) };
        let mut e = long >> 1;
        for k in 0..long as u32 {
            if flat { x += sx } else { y += sy }
            e -= short;
            if e < 0 {
                if flat { y += sy } else { x += sx }
                e += long;
            }
            self.m.set(LINE + k * 4, x);
            self.m.set(LINE + k * 4 + 2, y);
        }
        long as u32
    }

    // ---- splashes ---------------------------------------------------------------------------

    /// `$490a`.
    pub(crate) fn splash(&mut self, x: i16, y: i16) {
        let Some(y) = self.surface(x, y) else { return };
        if let Some(s) = (0..6).map(|i| SPLASHES + i * 8).find(|&s| self.m.w(s + 6) == 0) {
            for (o, v) in [(0, x - 7), (2, y - 0x14), (4, 0), (6, 1)] {
                self.m.set(s + o, v);
            }
        }
    }

    /// `$494e`.
    pub(crate) fn run_splashes(&mut self) {
        for s in (0..6).map(|i| SPLASHES + i * 8) {
            if self.m.w(s + 6) != 0 && self.m.add(s + 4, 1) > 7 {
                self.m.set(s + 6, 0);
            }
        }
    }

    /// Sprites of everything above, once a pass (`$28ae`).
    pub(crate) fn show_shots(&mut self) {
        for p in (0..6).map(Sim::shot) {
            if self.m.w(p + 0x1a) == 0 || self.m.w(p + 0x1c) == 5 {
                continue;
            }
            let ((x, y), f) = (self.at(p), self.m.w(p + 0x18));
            self.bobs.push(match self.m.w(p + 0x1e) {
                0 => Bob { x: x - 7, y: y - 7, anim: 6, frame: f & 15 },
                1 => Bob { x, y, anim: 7, frame: f },
                2 => Bob { x: x - 1, y: y - 1, anim: 8, frame: self.m.w((0x29f2 + f as i32 * 2) as u32) },
                3 => Bob { x: x - 7, y: y - 7, anim: 2, frame: f },
                4 => Bob { x: x - 7, y: y - 7, anim: 0xb, frame: f },
                _ => continue,
            });
        }
        for s in (0..6).map(|i| SPLASHES + i * 8) {
            if self.m.w(s + 6) != 0 {
                self.bobs.push(Bob { x: self.m.w(s), y: self.m.w(s + 2), anim: 0xe, frame: self.m.w(s + 4) });
            }
        }
    }
}
