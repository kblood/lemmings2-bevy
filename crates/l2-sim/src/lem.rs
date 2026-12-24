//! A lemming, with the original's fields (48 bytes at `$d1704`).

pub const LEMMINGS_AT: u32 = 0xd1704;

/// `Lem::stat` bits.
pub mod stat {
    /// Dead, out or not there.
    pub const GONE: u8 = 1;
    /// Its sprites have three planes instead of two.
    pub const COLOURFUL: u8 = 2;
    pub const HIDDEN: u8 = 4;
    /// Owns the projectile in `v26`.
    pub const HOLDS: u8 = 8;
    /// Holds the player's aim.
    pub const AIMS: u8 = 16;
    /// Taken by a trap: shown once more, then gone.
    pub const TAKEN: u8 = 32;
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lem {
    pub id: usize,
    pub frame: i16,
    /// Offset of the sprite from the position.
    pub hot_x: i16,
    pub hot_y: i16,
    pub height: i16,
    pub size: i16,
    pub plane: i16,
    /// Four times the number of the first left-facing frame.
    pub left: i16,
    pub state: i16,
    pub x: i16,
    pub y: i16,
    pub dir: i16,
    pub stat: u8,
    /// Permanent skills: 0 runner, 1 swimmer, 2 `$16`, 3 `$12`, 4 `$29`, 5 `$2a`, 6 `$28`, 7 `$0a`
    /// (the states they lead to).
    pub abil: u8,
    pub turned: u8,
    pub fuse: u8,
    /// Word and bit of the terrain pixel the walker and the faller follow.
    pub ptr: i32,
    pub bit: u16,
    /// How far it has fallen.
    pub fall: i16,
    pub v26: i16,
    /// Meaning depends on the state: velocities, counters, record addresses.
    pub v28: i16,
    pub v2a: i16,
    pub v2c: i16,
    pub v2e: i16,
    /// Position during a step; stored in `x`, `y` when the step ends normally.
    pub nx: i16,
    pub ny: i16,
}

pub fn hi(v: i16) -> i8 {
    (v >> 8) as i8
}
pub fn lo(v: i16) -> i8 {
    v as i8
}
pub fn set_hi(v: &mut i16, b: i8) {
    *v = (b as i16) << 8 | (*v & 0xff);
}
pub fn set_lo(v: &mut i16, b: i8) {
    *v = (*v & !0xff) | b as u8 as i16;
}

impl Lem {
    pub fn gone(&self) -> bool {
        self.stat & stat::GONE != 0
    }
    pub fn long28(&self) -> u32 {
        (self.v28 as u16 as u32) << 16 | self.v2a as u16 as u32
    }
    pub fn set_long28(&mut self, v: u32) {
        (self.v28, self.v2a) = ((v >> 16) as i16, v as i16);
    }
    pub fn long2c(&self) -> u32 {
        (self.v2c as u16 as u32) << 16 | self.v2e as u16 as u32
    }
    pub fn set_long2c(&mut self, v: u32) {
        (self.v2c, self.v2e) = ((v >> 16) as i16, v as i16);
    }
    /// The lemming's address in the original, as other records store it.
    pub fn address(&self) -> u32 {
        LEMMINGS_AT + self.id as u32 * 48
    }
    pub fn can(&self, bit: u8) -> bool {
        self.abil & 1 << bit != 0
    }
}
