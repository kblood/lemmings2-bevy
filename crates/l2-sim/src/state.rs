//! What the original holds in memory after a pass, by name, for `tests/original.rs`. The names, their
//! order and the layout are those of `tools/record/recorder.mjs`.

use crate::{Bank, Lem, Mode, Sim, mem::*, terrain::PLANE};
use crate::prelude::*;

/// Fields of a lemming in the order of its record.
pub const LEMMING: [&str; 23] = [
    "frame", "hot_x", "hot_y", "height", "size", "plane", "left", "state", "x", "y", "dir", "stat", "abil", "turned", "fuse", "ptr",
    "bit", "fall", "v26", "v28", "v2a", "v2c", "v2e",
];

/// Parts of memory: name, address and size; 0 where the size depends on the level.
pub const REGIONS: [(&str, u32, u32); 21] = [
    ("cells", 0x18a30, 0),
    ("picture 0", 0x7e848, 0),
    ("picture 1", 0x86348, 0),
    ("picture 2", 0x8de48, 0),
    ("picture 3", 0x95948, 0),
    ("solid", 0x9d448, 0),
    ("objects", OBJECTS, LINKS + 0x180 - OBJECTS),
    ("entrances", ENTRANCES, 0),
    ("steering", STEER, 0x3d80),
    ("swings", SWINGS, 5 * 0x1c),
    ("swing links", 0xcdb1c, 0x640),
    ("shots", 0xce160, 0xc0),
    ("splashes", 0xce220, 0x30),
    ("line", 0xce250, 0x2a),
    ("ropes", 0xce27a, 4 * 0x112),
    ("switches", SWITCHES, 128),
    ("pours", POURS, 4 * POUR_SIZE),
    ("small sprites", 0, 0),
    ("object sprites", 0, 0),
    ("dots", 0, 0),
    ("drops", 0, 0),
];

/// Whether a long is an address that lemmings keep: of objects, swing links and pours.
pub fn is_address(v: u32) -> bool {
    [(OBJECTS, LINKS), (0xcdb1c, 0xce160), (POURS, POURS + 4 * POUR_SIZE)].iter().any(|&(from, to)| (from..to).contains(&v))
}

impl Lem {
    pub fn fields(&self) -> [i32; 23] {
        [
            self.frame as i32, self.hot_x as i32, self.hot_y as i32, self.height as i32, self.size as i32, self.plane as i32,
            self.left as i32, self.state as i32, self.x as i32, self.y as i32, self.dir as i32, self.stat as i32, self.abil as i32,
            self.turned as i32, self.fuse as i32, self.ptr, self.bit as i32, self.fall as i32, self.v26 as i32, self.v28 as i32,
            self.v2a as i32, self.v2c as i32, self.v2e as i32,
        ]
    }
}

impl Sim {
    pub fn globals(&self) -> Vec<(String, i32)> {
        let mut v: Vec<(String, i32)> = Vec::with_capacity(64);
        v.extend(self.counts.iter().enumerate().map(|(i, &n)| (format!("count {i}"), n as i32)));
        v.extend(self.skills.iter().enumerate().map(|(i, &n)| (format!("skill {i}"), n as i32)));
        let mut add = |name: &str, n: i32| v.push((name.into(), n));
        let id = |l: Option<usize>| l.map_or(-1, |l| l as i32);
        add("slot", self.slot as i32);
        add("paused", self.paused as i32);
        add("fast", self.fast as i32);
        add("armed", (self.mode == Mode::Armed) as i32);
        add("fan", (self.mode == Mode::Fan) as i32);
        add("nuke", self.nuke as i32);
        add("ticks", self.ticks as i32);
        add("fan strength", self.fan as i32);
        add("fan force", self.fan_force as i32);
        add("view x", self.scroll.0 as i32);
        add("view y", self.scroll.1 as i32);
        let centre = self.centre.unwrap_or_default();
        add("centre", self.centre.is_some() as i32);
        add("centre x", centre.0 as i32);
        add("centre y", centre.1 as i32);
        add("held", self.was_held as i32);
        add("double click", self.double as i32);
        add("aiming", id(self.aiming));
        add("aim lock", self.aim_lock as i32);
        add("ok", self.ok as i32);
        for (i, &l) in self.hover.iter().enumerate() {
            add(&format!("hover {i}"), id(l));
        }
        add("pointed", self.pointed);
        add("released", self.lems.len() as i32);
        add("active", self.active as i32);
        add("saved", self.saved as i32);
        add("total", self.total as i32);
        add("alive", self.alive as i32);
        add("release in", self.release_in as i32);
        add("next entrance", self.next_entrance as i32);
        add("nuke next", self.nuke_next as i32);
        add("minutes", self.minutes as i32);
        add("seconds", self.seconds as i32);
        add("refreshes", self.refreshes as i32);
        add("last second", self.last_seconds as i32);
        add("frame number", self.frame_no);
        add("hatch opens", self.hatch_opens as i32);
        add("swings", self.swings as i32);
        add("entrances", self.entrances as i32);
        add("music", self.music as i32);
        add("over", self.over as i32);
        v
    }

    /// Contents of one of `REGIONS`.
    pub fn region(&self, i: usize) -> Vec<u8> {
        let words = |w: &[u16]| w.iter().flat_map(|w| w.to_be_bytes()).collect();
        // Sorted by x and y, each point once.
        let points = |list: &[(i16, i16)]| {
            let set: crate::prelude::BTreeSet<_> = list.iter().copied().collect();
            set.into_iter().flat_map(|(x, y)| [x, y]).flat_map(i16::to_be_bytes).collect()
        };
        let (_, at, size) = REGIONS[i];
        match i {
            // Set up and read in the Classic tribe only.
            8 if !self.a.classic() => Vec::new(),
            0 => self.cells[..self.cols * self.rows].iter().flat_map(|c| c.to_be_bytes()).collect(),
            1..=5 => words(&self.planes.owned_slice(((i - 1) * PLANE) as u32, (self.cols * self.rows * 8) as u32)),
            7 => (0..self.entrances as u32 * 8).map(|k| self.m.b(at + k)).collect(),
            17 => self.bobs.iter().flat_map(|b| [b.x, b.y, b.anim, b.frame]).flat_map(i16::to_be_bytes).collect(),
            18 => {
                let one = |s: &crate::Sprite| [(s.bank == Bank::Common) as i16, s.x, s.y, s.anim as i16, s.frame];
                self.sprites.iter().flat_map(one).flat_map(i16::to_be_bytes).collect()
            }
            19 => points(&self.dots),
            20 => points(&self.drops),
            _ => (at..at + size).map(|a| self.m.b(a)).collect(),
        }
    }
}
