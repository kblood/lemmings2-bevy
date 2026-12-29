//! Readers for the files of an Amiga copy of Lemmings 2.
//!
//! Everything is read at run time from the user's own folder; the crate holds format knowledge only.
//! The files are treated as untrusted: every access is checked and a bad file gives an [`Error`].
//! Formats: `LEVEL-FORMAT.md`, `FORMATS-GRAPHICS.md` and `FORMATS-AUDIO.md` in the parent folder.
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

#[doc(hidden)]
pub mod prelude {
#[cfg(feature = "std")]
pub use std::{collections::BTreeSet, format, string::{String, ToString}, sync::Arc, vec, vec::Vec};
#[cfg(not(feature = "std"))]
pub use alloc::{collections::BTreeSet, format, rc::Rc as Arc, string::{String, ToString}, vec, vec::Vec};
}


pub mod anim;
pub mod gfx;
pub mod lz;
pub mod iff;
pub mod level;
pub mod mmd;
pub mod program;
pub mod rnc;
pub mod sfx;
pub mod source;
pub mod style;

use core::fmt;
use crate::prelude::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
#[cfg(feature = "std")]
impl std::error::Error for Error {}

pub type Result<T> = core::result::Result<T, Error>;

pub(crate) fn err<T>(msg: impl Into<String>) -> Result<T> {
    Err(Error(msg.into()))
}

/// Tribe names in the order of the program's style numbers; also the folder names.
pub const STYLES: [&str; 12] = [
    "classic", "beach", "cavelem", "circus", "egyptian", "highland", "medieval", "outdoor", "polar", "shadow", "space",
    "sports",
];

/// Skill names; the index is the skill id and also the state number it starts.
pub const SKILLS: [&str; 52] = [
    "-", "Jumper", "Runner", "Filler", "Ballooner", "Archer", "Attractor", "Bomber", "Scooper", "Hopper", "Skater",
    "Kayaker", "Swimmer", "Roller", "Magic Carpet", "Club Basher", "Thrower", "Digger", "Climber", "Builder", "Basher",
    "Miner", "Floater", "Laser Blaster", "Exploder", "Magno Boots", "Bazooker", "Spearer", "Fencer", "Stomper",
    "Skier", "Stacker", "Pole Vaulter", "Mortar", "Platformer", "Diver", "Flame Thrower", "Super Lem", "Surfer",
    "Planter", "Parachuter", "Slider", "Rock Climber", "Jet Pack", "Shimmier", "Roper", "Twister", "Sand Pourer",
    "Glue Pourer", "Icarus Wings", "Hang Glider", "Blocker",
];

/// Checked big-endian and little-endian access.
pub fn bytes(d: &[u8], at: usize, n: usize) -> Result<&[u8]> {
    match at.checked_add(n).and_then(|e| d.get(at..e)) {
        Some(s) => Ok(s),
        None => err(format!("read of {n} bytes at {at:#x} past the end ({:#x})", d.len())),
    }
}
pub fn u8_at(d: &[u8], at: usize) -> Result<u8> {
    Ok(bytes(d, at, 1)?[0])
}
pub fn be16(d: &[u8], at: usize) -> Result<u16> {
    let b = bytes(d, at, 2)?;
    Ok(u16::from_be_bytes([b[0], b[1]]))
}
pub fn be32(d: &[u8], at: usize) -> Result<u32> {
    let b = bytes(d, at, 4)?;
    Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}
pub fn le16(d: &[u8], at: usize) -> Result<u16> {
    let b = bytes(d, at, 2)?;
    Ok(u16::from_le_bytes([b[0], b[1]]))
}
pub(crate) fn bes16(d: &[u8], at: usize) -> Result<i16> {
    Ok(be16(d, at)? as i16)
}
