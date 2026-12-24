//! Entering a state (`$a00a`): loads its animation and starting values. Also used to assign skills.

use crate::{Sim, lem::*, mem::*, terrain::MUSIC};

const ANIMS: u32 = 0xb54c;

impl Sim {
    /// Starting values common to all states, from the table of 20 bytes each (`$a24e`).
    pub(crate) fn load_anim(&mut self, l: &mut Lem, n: i16) {
        self.old_state = l.state;
        let t = ANIMS + n as u32 * 20;
        l.frame = self.m.w(t);
        l.hot_x = self.m.w(t + 2);
        l.hot_y = self.m.w(t + 4);
        l.height = self.m.w(t + 6);
        l.size = self.m.w(t + 8);
        l.plane = self.m.w(t + 10);
        l.left = self.m.w(t + 12);
        l.state = self.m.w(t + 14);
        l.stat &= !stat::COLOURFUL;
    }

    /// Clean-up after the state it was in (`$a27a`).
    pub(crate) fn leave(&mut self, l: &mut Lem) {
        self.lems[l.id] = *l;
        match self.old_state {
            0x33 => {
                // $d02c: marks the remaining blockers again.
                self.clear_steer();
                for i in 0..self.lems.len() {
                    if self.lems[i].state == 0x33 {
                        self.mark_steer(self.lems[i].x, self.lems[i].y);
                    }
                }
            }
            0x60..=0x6a => {
                self.cells.iter_mut().for_each(|c| *c &= !MUSIC);
                self.clear_steer();
                for i in 0..self.lems.len() {
                    if (0x60..=0x6a).contains(&self.lems[i].state) {
                        self.mark_music(self.lems[i].x, self.lems[i].y);
                    }
                }
            }
            _ => {
                if l.stat & stat::HOLDS != 0 {
                    l.stat &= !stat::HOLDS;
                    self.drop_shot(l.v26);
                } else if l.stat & stat::AIMS != 0 {
                    l.stat &= !stat::AIMS;
                    self.aiming = None;
                    self.aim_lock = false;
                }
            }
        }
        self.lems[l.id] = *l;
    }

    /// `$d0c0`: only used in the Classic style.
    pub(crate) fn clear_steer(&mut self) {
        if self.a.classic() {
            self.m.clear(STEER, 0x3d80);
        }
    }

    /// `$cf24`: false when another blocker is too near.
    fn mark_steer(&mut self, x: i16, y: i16) -> bool {
        let (cx, cy) = ((x - 4) as u16 >> 2, (y - 6) as u16 >> 2);
        let at = |i: u32, j: u32| STEER + (cy as u32 + j) * STEER_ROW + cx as u32 + i;
        if (0..9).any(|k| (1..=3).contains(&self.m.b(at(k % 3, k / 3)))) {
            return false;
        }
        for j in 0..3 {
            for (i, v) in [1, 3, 2].into_iter().enumerate() {
                self.m.setb(at(i as u32, j), v);
            }
        }
        true
    }

    /// Cells within hearing of an attractor (`$ceb2`).
    fn mark_music(&mut self, x: i16, y: i16) {
        let (cx, cy) = ((x as u16 >> 4) as i32 - 8, (y as u16 >> 3) as i32 - 5);
        for j in 0..11 {
            let row = self.m.u(0x37e6c + j as u32 * 2);
            for i in 0..16 {
                let (c, r) = (cx + i, cy + j);
                if row & 0x8000 >> i != 0 && (0..self.cols as i32).contains(&c) && (0..self.rows as i32).contains(&r) {
                    self.cells[r as usize * self.cols + c as usize] |= MUSIC;
                }
            }
        }
    }

    pub(crate) fn enter(&mut self, l: &mut Lem, state: i16) {
        self.start_state(l, state, self.flat);
    }

    fn follow(&self, l: &mut Lem, x: i16, y: i16) {
        (l.ptr, l.bit) = self.ptr(x, y);
    }

    /// Hot spot by direction: (right, left).
    fn hot(l: &mut Lem, right: i16, left: i16) {
        l.hot_x = if l.dir < 0 { left } else { right };
    }

    /// Gives a permanent skill; not when it has it already.
    fn grant(&mut self, l: &mut Lem, bit: u8) {
        if l.can(bit) {
            self.ok = false;
        }
        l.abil |= 1 << bit;
    }

    fn walk(&mut self, l: &mut Lem) {
        self.load_anim(l, if l.can(0) { 2 } else { 0 });
        l.turned = 0;
        self.follow(l, l.nx, l.ny);
        l.v28 = 0;
        self.leave(l);
    }

    /// `assigned`: chosen by the player, which only grants the skill for some states.
    pub(crate) fn start_state(&mut self, l: &mut Lem, s: i16, assigned: bool) {
        self.ok = true;
        self.own_sound = false;
        if s >= 0 && !matches!(s, 0x5d | 0x18 | 0x80) && l.state == 0x19 && l.frame > 7 {
            self.ok = false;
            return;
        }
        // Most states: load the animation, optionally as a three-plane sprite, and leave the old one.
        let rich = matches!(
            s,
            3 | 5 | 7 | 8 | 0xe | 0x11 | 0x13 | 0x14 | 0x15 | 0x16 | 0x19 | 0x1a | 0x1c | 0x1e | 0x1f | 0x21 | 0x22 | 0x25 | 0x26
                | 0x27 | 0x28 | 0x2b | 0x2d | 0x2f | 0x30 | 0x31 | 0x32 | 0x5f | 0x60..=0x6a | 0x7c | 0x7e | 0x81 | 0x87 | 0xb
        );
        let style = self.a.index;
        macro_rules! load {
            ($n:expr) => {{
                self.load_anim(l, $n);
                if rich {
                    l.stat |= stat::COLOURFUL;
                }
            }};
        }
        match s {
            -1 => {
                self.old_state = l.state;
                if l.stat & stat::TAKEN == 0 {
                    l.stat |= stat::GONE;
                }
                self.alive -= 1;
            }
            0 => return self.walk(l),
            1 => {
                if self.column(l.x, l.y, -1, 9) {
                    self.ok = false;
                    return;
                }
                l.v2e = -1;
                load!(1);
                l.y -= if self.old_state == 0x1f { 2 } else { 1 };
                let v = if self.old_state == 2 { 4 } else { 3 };
                self.set_velocity(l, if l.dir < 0 { -v } else { v }, -v);
                self.fx = 0x31;
                self.own_sound = true;
            }
            2 => {
                if assigned {
                    if l.can(0) {
                        self.ok = false;
                        return;
                    }
                    l.abil |= 1;
                    if l.state != 0 {
                        return;
                    }
                }
                load!(2);
                (l.nx, l.ny) = (l.x, l.y);
                l.abil |= 1;
                self.follow(l, l.nx, l.ny);
            }
            3 | 0x2f | 0x30 => {
                let rules = if s == 3 { 0xfe44 } else if s == 0x2f { 0xff44 } else { 0x10044 };
                let Some(p) = self.new_source(l.dir, rules) else {
                    self.ok = false;
                    return;
                };
                l.set_long28(p);
                load!(s);
            }
            4 | 0x2e => {
                (l.v28, l.v2a) = (0, 0);
                load!(s);
            }
            5 => {
                load!(5);
                set_hi(&mut l.v28, 0);
                if l.dir < 0 {
                    l.hot_x -= 5;
                    l.left = 0x40;
                }
                self.leave(l);
                l.stat |= stat::AIMS;
                self.aim_lock = true;
                l.v2a = 6;
                return;
            }
            6 | 0x60..=0x6a => {
                let i = style as i16 - 1;
                load!(0x60 + i);
                l.stat |= stat::COLOURFUL;
                self.fx = self.m.w(0x386d0u32.wrapping_add((i * 2) as i32 as u32));
                self.own_sound = true;
                l.v28 = self.m.w(0xc000u32.wrapping_add((i * 2) as i32 as u32));
                self.mark_music(l.x, l.y);
            }
            7 | 0x11 | 0x14 | 0x15 | 0x1a | 0x27 | 0x7e => load!(s),
            8 => {
                load!(8);
                if l.dir < 0 {
                    l.hot_x -= 3;
                }
            }
            9 => {
                if l.state == 0x86 {
                    load!(9);
                } else if self.column(l.x, l.y, -1, 9) {
                    self.ok = false;
                    return;
                } else {
                    self.start_glide(l, assigned);
                }
            }
            0xa => {
                if assigned {
                    return self.grant(l, 7);
                }
                let Some(y) = self.surface(l.nx, l.ny) else { return self.walk(l) };
                l.ny = y;
                l.y = y;
                load!(0xa);
                l.v28 = -1;
            }
            0xb => {
                (l.nx, l.ny) = (l.x, l.y);
                let Some(y) = self.surface(l.nx, l.ny) else { return self.walk(l) };
                l.ny = y;
                load!(0xb);
                l.v2a = 1;
            }
            0xc => {
                if assigned {
                    return self.grant(l, 1);
                }
                let Some(y) = self.surface(l.nx, l.ny) else { return self.walk(l) };
                l.ny = y;
                l.y = y;
                load!(0xc);
            }
            0xd => {
                load!(0xd);
                set_lo(&mut l.v2e, 0);
                if self.old_state != 0x88 {
                    (l.v28, l.v2a, l.v2c) = (if l.dir < 0 { -0x40 } else { 0x40 } << 8, 0, 0);
                }
            }
            0xe | 0x26 => {
                load!(s);
                (l.v28, l.v2a) = (0, 0);
                if s == 0x26 {
                    set_hi(&mut l.v2c, 0x2d);
                    self.own_sound = true;
                    self.fx = 0x32;
                }
            }
            0x10 | 0x1b => {
                let Some(i) = self.free_shot() else {
                    self.ok = false;
                    return;
                };
                let p = crate::projectile::SHOTS + i as u32 * 32;
                l.v26 = i;
                self.m.set(p + 0x1a, 1);
                self.m.set(p + 0x1e, (s == 0x10) as i16);
                if s == 0x10 {
                    self.m.set(p + 0x18, 0);
                    self.m.set(p + 0x16, l.dir);
                }
                load!(s);
                l.v2a = 1;
                if l.can(0) {
                    (l.v2a, l.frame, l.v28) = (0, 0x15, 3);
                }
                self.leave(l);
                l.stat |= stat::HOLDS;
                return;
            }
            0x12 if assigned => return self.grant(l, 3),
            0x16 => {
                if assigned {
                    return self.grant(l, 2);
                }
                load!(0x16);
                l.v28 = 0;
            }
            0x18 => {
                if assigned {
                    if l.fuse != 0 {
                        self.ok = false;
                    } else {
                        l.fuse = 0x4b;
                    }
                    return;
                }
                load!(0x18);
            }
            0x13 => {
                load!(0x13);
                l.v28 = 0xc;
            }
            0x17 => {
                load!(0x17);
                (l.v28, l.v2a) = (0, -1);
            }
            0x19 => {
                load!(0x19);
                set_hi(&mut l.v2a, 0);
                (l.v28, l.frame) = (0, 0);
                (l.nx, l.ny) = (l.x, l.y);
                self.follow(l, l.nx, l.ny);
            }
            0x1c => {
                load!(0x1c);
                l.frame = 7;
                Sim::hot(l, -3, -12);
            }
            0x1e => {
                load!(0x1e);
                Sim::hot(l, -7, -8);
                set_lo(&mut l.v2e, 0);
                if self.old_state != 0x87 {
                    (l.v28, l.v2a, l.v2c) = (if l.dir < 0 { -0x20 } else { 0x20 } << 8, 0, 0);
                }
            }
            0x1f => {
                load!(0x1f);
                Sim::hot(l, -7, -8);
                if l.dir < 0 {
                    l.frame = 0x10;
                }
                l.hot_y = -11;
                l.v2e = 12;
            }
            0x20 => {
                load!(0x20);
                l.v28 = 0;
                (l.nx, l.ny) = (l.x, l.y);
                self.follow(l, l.nx, l.ny);
            }
            0x21 => {
                l.v28 = 1;
                load!(0x21);
            }
            0x22 => {
                load!(0x22);
                Sim::hot(l, -9, -6);
                l.v2e = 11;
                if self.old_state == 0x7c {
                    (l.v2e, l.frame) = (12, 0x15);
                }
            }
            0x23 => {
                l.v2e = 0;
                load!(0x23);
                let v = if self.old_state == 2 { 3 } else { 2 };
                Sim::hot(l, -7, -8);
                l.x += if l.dir < 0 { -3 } else { 3 };
                self.set_velocity(l, if l.dir < 0 { -v } else { v }, if v == 3 { -3 } else { -2 });
            }
            0x24 => {
                load!(0x24);
                l.v28 = 0;
            }
            0x25 => {
                let free = self.free_shot();
                let (Some(i), false) = (free, self.special_shot()) else {
                    self.ok = false;
                    return;
                };
                let p = crate::projectile::SHOTS + i as u32 * 32;
                l.v26 = i;
                for (o, v) in [(0x1a, 1), (0x1e, 5), (0x10, l.x), (0x12, l.y)] {
                    self.m.set(p + o, v);
                }
                load!(0x25);
                self.leave(l);
                l.stat |= stat::HOLDS;
                self.fx = 0x29;
                self.own_sound = true;
                return;
            }
            0x28 => {
                if assigned {
                    return self.grant(l, 6);
                }
                load!(0x28);
                (l.v28, l.v2a) = (l.dir << 10, 0);
            }
            0x29 => {
                if assigned {
                    return self.grant(l, 4);
                }
                load!(0x29);
                if matches!(self.old_state, 0x86 | 1 | 0x2c) {
                    l.frame = 9;
                    l.nx -= l.dir;
                    l.dir = -l.dir;
                    l.hot_y = -9;
                }
                Sim::hot(l, -6, -9);
            }
            0x2a => {
                if assigned {
                    return self.grant(l, 5);
                }
                let blocked = self.column(l.nx - l.dir, l.ny, -1, 6);
                if blocked {
                    l.nx -= l.dir;
                    l.dir = -l.dir;
                    return;
                }
                load!(0x2a);
                l.v28 = 0;
                Sim::hot(l, -10, -5);
            }
            0x2b => {
                load!(0x2b);
                (l.v28, l.v2a, l.v2c, l.v2e) = (0, 0, 0x96, 0);
            }
            0x2c => {
                if l.state == 0x84 {
                    load!(0x2c);
                    l.frame = 15;
                    (l.v2a, l.v2c) = (l.x, l.y - 10);
                    l.hot_y = -9;
                    l.dir = -l.dir;
                    Sim::hot(l, -8, -7);
                } else {
                    if self.column(l.x, l.y, -1, 10) {
                        self.ok = false;
                        return;
                    }
                    load!(0x2c);
                    l.v2e = -1;
                    l.y -= if self.old_state == 0x1f { 2 } else { 1 };
                    let v = if self.old_state == 2 { 4 } else { 3 };
                    (l.hot_x, l.hot_y) = (-8, -10);
                    self.set_velocity(l, if l.dir < 0 { -v } else { v }, -v);
                }
            }
            0x2d => {
                load!(0x2d);
                (l.v28, l.v2a, l.v2c) = (0, 0, 6);
                l.hot_x = -8;
                l.left = 0x24;
                self.leave(l);
                l.stat |= stat::AIMS;
                self.aim_lock = true;
                return;
            }
            0x31 => {
                load!(0x31);
                (l.v28, l.v2a, l.v2c) = (0, 0, 8);
            }
            0x32 => {
                load!(0x32);
                (l.v28, l.v2a) = (l.dir << 8, -0x5dc);
            }
            0x33 => {
                if !self.mark_steer(l.x, l.y) {
                    self.ok = false;
                    return;
                }
                load!(0x33);
            }
            0xf | 0x12 | 0x1d | 0x4e | 0x4f | 0x41 | 0x6b | 0x6c | 0x7f | 0x80 | 0x82 => load!(s),
            0x40 => {
                load!(0x40);
                self.follow(l, l.nx, l.ny);
                l.fall = 3;
            }
            0x42 => {
                set_hi(&mut l.v28, 1);
                load!(0x42);
                self.sound(0xe);
            }
            0x43..=0x4d => {
                let i = style as i16 - 1;
                load!(0x43 + i);
                l.v28 = self.m.w(0xc016u32.wrapping_add((i * 2) as i32 as u32));
            }
            0x50..=0x5b => {
                load!(0x50 + style as i16);
                l.v28 = self.m.w(0xc02c + style as u32 * 2);
                self.sound(0xa);
            }
            0x5c | 0x6e => {
                load!(s);
                l.dir = if s == 0x5c { 1 } else { -1 };
            }
            0x5d | 0x6d | 0x6f => {
                let Some(y) = self.surface(l.nx, l.ny) else { return self.walk(l) };
                l.ny = y;
                if s != 0x6d {
                    l.y = y;
                }
                load!(s);
                match s {
                    0x5d => self.sound(0x11),
                    0x6d => l.v28 = 6,
                    _ => {
                        if self.old_state != 0x6d {
                            l.v2a = l.dir;
                        }
                        l.v28 = 2;
                        Sim::hot(l, -8, -7);
                    }
                }
            }
            0x5e => {
                load!(0x5e);
                self.sound(0xf);
            }
            0x5f => {
                load!(0x5f);
                self.sound(0x33);
            }
            0x70..=0x7a => {
                let i = style as i16 - 1;
                load!(0x70 + i);
                l.v28 = self.m.w(0xc044u32.wrapping_add((i * 2) as i32 as u32));
            }
            0x7b => {
                load!(0x7b);
                Sim::hot(l, -9, -8);
                if l.dir < 0 {
                    l.nx += 1;
                }
            }
            0x7c => {
                load!(0x7c);
                Sim::hot(l, -9, -7);
            }
            0x7d => {
                let mut free = 0;
                while free < 4 && !self.solid(l.nx, l.ny) {
                    l.ny += 1;
                    free += 1;
                }
                // When falling, `fall` and the terrain pointer stay as they were.
                load!(if free == 4 { 0x40 } else { 0x7d });
            }
            0x81 => {
                l.v2e = l.state;
                load!(0x81);
                set_hi(&mut l.v2c, 0);
            }
            0x83 => {
                load!(0x83);
                if l.v28 != 0 {
                    l.hot_y = -11;
                    Sim::hot(l, -8, -7);
                } else {
                    l.hot_y = -3;
                    Sim::hot(l, -10, -5);
                }
            }
            0x84 | 0x85 => {
                if s == 0x85 {
                    // Room above for climbing on? ($af80)
                    let x = l.nx;
                    if let Some(k) = (0..5).find(|&k| !self.solid(x + k * l.dir, l.ny - 9)) {
                        l.nx = x + k * l.dir - l.dir;
                        load!(0x85);
                        Sim::hot(l, -7, -8);
                        return self.leave(l);
                    }
                    l.ny -= 1;
                }
                let inside = self.solid(l.nx, l.ny);
                if inside || self.solid(l.nx, l.ny + 1) {
                    l.ny -= inside as i16;
                    l.dir = -l.dir;
                    return self.walk(l);
                }
                load!(0x84);
                l.v28 = 2;
                Sim::hot(l, -8, -7);
            }
            0x86 => self.start_glide(l, assigned),
            0x87 | 0x88 => {
                load!(s);
                if s == 0x87 {
                    Sim::hot(l, -7, -8);
                }
                set_lo(&mut l.v2e, 0);
                (l.v28, l.v2a) = (l.v28.clamp(-5, 5), l.v2a.clamp(-5, 5));
                self.set_velocity(l, l.v28, l.v2a);
            }
            _ => return,
        }
        self.leave(l);
    }

    /// `$af20`.
    fn start_glide(&mut self, l: &mut Lem, assigned: bool) {
        self.load_anim(l, 0x86);
        l.v2e = -1;
        if assigned {
            if self.solid(l.x + l.dir, l.y - 1) {
                l.x -= l.dir;
            }
        } else if self.solid(l.nx + l.dir, l.ny - 1) {
            l.nx -= l.dir;
        }
        self.set_velocity(l, 2 * l.dir, -3);
    }
}
