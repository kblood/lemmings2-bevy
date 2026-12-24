//! Movement shared by the states: stepping along the ground, sliding to a target, hit tests.

use crate::{Bob, Sim, lem::*, projectile::SHOTS, terrain::*};

impl Sim {
    pub(crate) fn here(&self, l: &Lem) -> bool {
        self.solid(l.nx, l.ny)
    }

    pub(crate) fn bob(&mut self, x: i16, y: i16, anim: i16, frame: i16) {
        self.bobs.push(Bob { x, y, anim, frame });
    }

    /// Removes terrain with mask `n` at a point relative to the sprite.
    pub(crate) fn dig(&mut self, l: &Lem, dx: i16, dy: i16, n: i16, frame: i16) {
        self.queue(l.nx + l.hot_x + dx, l.ny + l.hot_y + dy, -n, frame, ERASE);
    }

    /// One pixel sideways, for the terrain pointer.
    pub(crate) fn beside(&self, (p, b): (i32, u16), dir: i16) -> (i32, u16) {
        match (dir < 0, b) {
            (true, 0x8000) => (p - 1, 1),
            (true, _) => (p, b << 1),
            (false, 1) => (p + 1, 0x8000),
            (false, _) => (p, b >> 1),
        }
    }

    fn above(&self, (p, b): (i32, u16), up: i32) -> bool {
        self.bit(p - up * self.cols as i32, b)
    }

    /// Steps sideways and follows the ground, 4 pixels up or 3 down at most. `Err(true)`: a wall,
    /// `Err(false)`: no ground.
    fn follow_ground(&self, l: &mut Lem, at: &mut (i32, u16)) -> Result<(), bool> {
        l.nx += l.dir;
        *at = self.beside(*at, l.dir);
        let up = if self.above(*at, 1) {
            match (2..=5).find(|&k| !self.above(*at, k)) {
                Some(k) => k - 1,
                None => return Err(true),
            }
        } else {
            match (0..=3).find(|&k| self.above(*at, -k)) {
                Some(k) => -k,
                None => return Err(false),
            }
        };
        l.ny -= up as i16;
        at.0 -= up * self.cols as i32;
        Ok(())
    }

    /// `$4d64`.
    pub(crate) fn step_walk(&mut self, l: &mut Lem) -> bool {
        l.frame = (l.frame + 1) & 7;
        let mut at = (l.ptr, l.bit);
        match self.follow_ground(l, &mut at) {
            Ok(()) => l.turned = 0,
            Err(false) => {
                l.ny += 3;
                at.0 += 3 * self.cols as i32;
                if l.can(4) {
                    return self.go(l, 0x29);
                }
                self.enter(l, 0x40);
                l.turned = 0;
            }
            Err(true) => {
                if l.can(5) {
                    return self.go(l, 0x2a);
                }
                if l.can(3) {
                    return self.go(l, 0x12);
                }
                if l.turned != 0 {
                    l.nx += l.dir;
                    return self.go(l, 0x6b);
                }
                l.dir = -l.dir;
                l.nx += l.dir;
                at = self.beside(at, l.dir);
                l.turned = 0xff;
            }
        }
        (l.ptr, l.bit) = at;
        true
    }

    /// Half a step of the runner (`$4fac`); true when it changed what it does.
    pub(crate) fn run_step(&mut self, l: &mut Lem, at: &mut (i32, u16)) -> bool {
        match self.follow_ground(l, at) {
            Ok(()) => {
                l.turned = 0;
                return false;
            }
            Err(false) => {
                l.ny += 3;
                at.0 += 3 * self.cols as i32;
                if l.can(4) {
                    self.enter(l, 0x29);
                } else {
                    self.load_anim(l, 1);
                    l.frame = 1;
                    l.v2e = 4;
                    l.ny -= 4;
                    self.set_velocity(l, if l.dir < 0 { -2 } else { 2 }, 0);
                    // The original keeps what $2aa6 leaves in its registers as the terrain pointer,
                    // which a climber dropping from a ceiling uses again: it lands at once.
                    *at = (0x4012 - SOLID_AT as i32 >> 1, l.v28 as u16);
                }
            }
            Err(true) => {
                if l.can(5) {
                    self.enter(l, 0x2a);
                } else if l.can(3) {
                    self.enter(l, 0x12);
                } else if l.turned != 0 {
                    self.enter(l, 0x6b);
                } else {
                    l.turned = 0xff;
                    l.dir = -l.dir;
                }
            }
        }
        true
    }

    /// Whether steel lies at one of `n` points of a table (`$9948`), with its sound.
    pub(crate) fn steel(&mut self, l: &Lem, table: u32, n: u32) -> bool {
        let hit = (0..n).any(|i| {
            let (dx, dy) = (self.m.w(table + i * 4), self.m.w(table + i * 4 + 2));
            let c = self.cell(l.nx + if l.dir < 0 { -dx } else { dx }, l.ny + dy);
            c & (NOT_SOLID | STEEL) == STEEL
        });
        if hit {
            self.sound(6);
        }
        hit
    }

    /// Free pixels below, or -1 (`$965a`).
    pub(crate) fn height(&self, x: i16, y: i16, n: i16) -> i16 {
        for i in 0..n {
            if self.solid(x, y + i) {
                return i;
            }
            if y + i + 1 >= self.bottom {
                break;
            }
        }
        -1
    }

    /// Whether any point of a list of offsets is solid (`$9620`).
    pub(crate) fn any_solid(&self, x: i16, y: i16, mut table: u32) -> bool {
        while self.m.l(table) != 0 {
            let (px, py) = (x + self.m.w(table), y + self.m.w(table + 2));
            if py >= 0 && py < self.bottom && px >= 0 && px < self.right && self.solid(px, py) {
                return true;
            }
            table += 4;
        }
        false
    }

    /// Moves to the target, first sideways, bouncing off terrain (`$9686`; with a head `$96ee`).
    pub(crate) fn drift(&mut self, l: &mut Lem, head: i16) {
        let hit = |s: &Sim, x, y| s.solid(x, y) || head != 0 && s.solid(x, y - head);
        while l.nx != self.target.0 {
            let d = if self.target.0 < l.nx { -1 } else { 1 };
            if hit(self, l.nx + d, l.ny) {
                l.v28 = -l.v28;
                break;
            }
            l.nx += d;
        }
        while l.ny != self.target.1 {
            let d = if self.target.1 < l.ny { -1 } else { 1 };
            if hit(self, l.nx, l.ny + d) {
                l.v2a = -l.v2a;
                break;
            }
            l.ny += d;
        }
    }

    /// Moves to the target a pixel at a time, down or up before sideways; `free` keeps the last free
    /// point (`$97e0`). `Some(1)`: hit above or below, `Some(-1)`: the head hit, else hit sideways.
    pub(crate) fn travel(&mut self, l: &mut Lem, head: i16) -> Option<i16> {
        while (l.nx, l.ny) != self.target {
            self.free = (l.nx, l.ny);
            if l.ny != self.target.1 {
                l.ny += if l.ny < self.target.1 { 1 } else { -1 };
                if self.here(l) {
                    return Some(1);
                }
            }
            if l.nx != self.target.0 {
                l.nx += if l.nx < self.target.0 { 1 } else { -1 };
                if self.here(l) {
                    return Some(head);
                }
            }
            if self.solid(l.nx, l.ny - head) {
                return Some(-1);
            }
        }
        None
    }

    /// The same without a head (`$977e`).
    pub(crate) fn travel_low(&mut self, l: &mut Lem) -> bool {
        while (l.nx, l.ny) != self.target {
            self.free = (l.nx, l.ny);
            if l.ny != self.target.1 {
                l.ny += if l.ny < self.target.1 { 1 } else { -1 };
                if self.here(l) {
                    return true;
                }
            }
            if l.nx != self.target.0 {
                l.nx += if l.nx < self.target.0 { 1 } else { -1 };
                if self.here(l) {
                    return true;
                }
            }
        }
        false
    }

    /// Whether the tip of a shot is inside the balloon (`$fd52`).
    pub(crate) fn pricked(&self, x: i16, y: i16) -> bool {
        (0..6).map(|i| SHOTS + i * 32).any(|p| {
            self.m.w(p + 0x1a) != 0
                && (x - 5..=x + 9).contains(&self.m.w(p + 0x10))
                && (y - 0x1e..=y - 0xe).contains(&self.m.w(p + 0x12))
        })
    }

    /// Catches a swing in reach (`$9602`).
    pub(crate) fn catch(&mut self, l: &mut Lem) {
        if let Some((link, swing)) = self.find_swing(l.nx, l.ny, l.address()) {
            l.set_long28(link);
            l.v2c = swing;
            self.hang(l);
            self.enter(l, 0x4f);
        }
    }

    /// `$529c`: makes a hole and throws the others about.
    pub(crate) fn explode(&mut self, l: &mut Lem) {
        self.queue(l.nx - 11, l.ny - 15, -2, 0, ERASE);
        self.bob(l.nx - 17, l.ny - 20, 0xa, 0);
        self.lems[l.id] = *l;
        self.blast(l.nx, l.ny);
        let at = (l.nx, l.ny);
        *l = self.lems[l.id];
        (l.nx, l.ny) = at;
        self.sound(9);
    }
}
