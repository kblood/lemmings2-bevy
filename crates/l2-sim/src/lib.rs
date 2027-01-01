//! The rules of the Amiga version of Lemmings 2, as a deterministic simulation without graphics.
//!
//! Ported from the program's code; `$` numbers are offsets in the loaded program, as in
//! `MECHANICS.md`. Coordinates are map pixels as the program counts them (16 more than the view's).
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

#[doc(hidden)]
pub mod prelude {
#[cfg(feature = "std")]
pub use std::{collections::BTreeSet, format, string::{String, ToString}, sync::Arc, vec, vec::Vec};
#[cfg(not(feature = "std"))]
pub use alloc::{collections::BTreeSet, format, rc::Rc as Arc, string::{String, ToString}, vec, vec::Vec};
}


use crate::prelude::*;
use l2_data::{gfx, level::{CELLS, Level}, program::Program, source::Source, style::Style};
use crate::prelude::Arc;

#[cfg(not(feature = "classic"))]
mod contact;
mod enter;
mod game;
pub mod lem;
pub mod mem;
mod motion;
mod objects;
pub mod cells;
pub mod planes;
#[cfg(feature = "std")]
pub mod plan;

use crate::cells::Cells;
#[cfg(not(feature = "thin"))]
#[cfg(not(feature = "classic"))]
mod pour;
#[cfg(not(feature = "thin"))]
#[cfg(not(feature = "classic"))]
mod projectile;
#[cfg(feature = "thin")]
mod pour
{
    use crate::Sim;

    /// Tom stub: vandkoerslen finder aldrig sted i en walk-only-proeve.
    impl Sim
    {
        pub(crate) fn pour_blocked(&self, _x: i16, _y: i16) -> bool
        {
            false
        }
        pub(crate) fn put_drop(&mut self, _at: u32, _x: i16, _y: i16, _dir: i16)
        {
        }
        pub(crate) fn new_source(&mut self, _dir: i16, _rules: u32) -> Option<u32>
        {
            None
        }
        pub(crate) fn run_pours(&mut self)
        {
        }
        pub(crate) fn set_pixel(&mut self, _x: i16, _y: i16)
        {
        }
    }
}
#[cfg(feature = "thin")]
mod projectile
{
    use crate::{Sim, lem::Lem};

    /// Samme adresse som originalen; goererne naas aldrig i walk-only.
    pub(crate) const SHOTS: u32 = 0xce160;

    /// Tom stub: kanoner, katapulter og bomber finder aldrig sted.
    impl Sim
    {
        pub(crate) fn free_shot(&self) -> Option<i16>
        {
            None
        }
        pub(crate) fn drop_shot(&mut self, _i: i16)
        {
        }
        pub(crate) fn special_shot(&self) -> bool
        {
            false
        }
        pub(crate) fn angle(&self, _vx: i16, _vy: i16, _table: u32) -> i16
        {
            0
        }
        pub(crate) fn around(&self, _x: i16, _y: i16, _dir: i16, _table: u32) -> (i16, i16)
        {
            (0, 0)
        }
        pub(crate) fn sweep(&mut self, _x: i16, _y: i16) -> (i16, i16, bool)
        {
            (0, 0, false)
        }
        pub(crate) fn launch(&mut self, _p: u32, _x: i16, _y: i16, _tx: i16, _ty: i16) -> bool
        {
            false
        }
        pub(crate) fn launch_spear(&mut self, _x: i16, _y: i16) -> bool
        {
            false
        }
        pub(crate) fn launch_rope(&mut self, _l: &mut Lem, _x: i16, _y: i16) -> bool
        {
            false
        }
        pub(crate) fn throw_ball(&mut self, _i: i16, _x: i16, _y: i16, _vx: i16, _vy: i16) -> bool
        {
            false
        }
        pub(crate) fn throw_spinner(&mut self, _i: i16, _x: i16, _y: i16, _vx: i16, _vy: i16) -> bool
        {
            false
        }
        pub(crate) fn throw_bomb(&mut self, _x: i16, _y: i16, _vx: i16, _vy: i16) -> bool
        {
            false
        }
        pub(crate) fn run_shots(&mut self)
        {
        }
        pub(crate) fn plant(&mut self, _x: i16, _y: i16, _anim: i16, _frame: i16)
        {
        }
        pub(crate) fn fly_owned(&mut self, _i: i16) -> (i16, i16)
        {
            (0, 0)
        }
        pub(crate) fn blast(&mut self, _x: i16, _y: i16)
        {
        }
        pub(crate) fn splash(&mut self, _x: i16, _y: i16)
        {
        }
        pub(crate) fn run_splashes(&mut self)
        {
        }
        pub(crate) fn show_shots(&mut self)
        {
        }
    }
}
pub mod state;
mod states_a;
#[cfg(not(feature = "thin"))]
#[cfg(not(feature = "classic"))]
mod states_b;
#[cfg(not(feature = "thin"))]
mod surface;

/// Under thin naaer walk-only aldrig state_b-grenene (0x4e og opefter),
/// saa hele modulet kan udgaar (PLAN-C64 runde 30: tekstbudget).
#[cfg(feature = "thin")]
impl Sim {
    pub(crate) fn state_b(&mut self, _l: &mut Lem) -> bool
    {
        false
    }
}
mod step;
#[cfg(not(feature = "classic"))]
mod swing;
pub mod terrain;

pub use game::{Button, Input, Medal, Mode, PANEL, PER_PASS, REFRESHES, medal};
pub use lem::Lem;
use mem::Mem;
use terrain::{PLANE, Stamp};

/// Everything a level needs besides its own record; shared between levels of a style.
pub struct Assets {
    pub prog: Arc<Program>,
    pub style: Arc<Style>,
    /// Number of the style, 0-11.
    pub index: usize,
    pub common: gfx::SpriteBank,
    pub masks: gfx::SpriteBank,
}

impl Assets {
    pub fn load(src: &dyn Source, prog: Arc<Program>, index: usize) -> l2_data::Result<Assets> {
        Ok(Assets {
            style: Arc::new(Style::load(src, index)?),
            common: gfx::program_bank(&prog, gfx::BANK_COMMON)?,
            masks: gfx::program_bank(&prog, gfx::BANK_MASKS)?,
            prog,
            index,
        })
    }

    pub fn classic(&self) -> bool {
        self.index == 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bank {
    Common,
    Style,
}

/// Sprite of an object, behind the lemmings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    pub bank: Bank,
    pub x: i16,
    pub y: i16,
    pub anim: u16,
    pub frame: i16,
}

/// Sprite from the common bank shown for one pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bob {
    pub x: i16,
    pub y: i16,
    pub anim: i16,
    pub frame: i16,
}

#[derive(Clone)]
pub struct Sim {
    pub a: Arc<Assets>,
    pub level: Arc<Level>,
    pub m: Mem,
    pub cols: usize,
    pub rows: usize,
    /// Four bitplanes of the picture and one of solid pixels, `PLANE` words each.
    /// On the 6502 they live in the REU, not in RAM (see `crate::planes`).
    pub planes: planes::Planes,
    /// The four picture planes as they are on the screen: the original copies them there before the
    /// ticks of a pass (`$1edc`), so changes to the terrain show one pass later than the lemmings.
    pub shown: Vec<u16>,
    /// The picture changed since the reader cleared this.
    pub changed: bool,
    pub cells: Cells,
    /// Lemmings released so far.
    pub lems: Vec<Lem>,
    pub total: usize,
    pub saved: usize,
    /// In the map now (`g.active`).
    pub active: usize,
    /// Not yet dead (`g.alive`).
    pub alive: i16,
    pub minutes: i16,
    pub seconds: i16,
    /// Refreshes until the clock's next second.
    refreshes: i16,
    /// The clock stands still, as in practice (`$11bc`).
    pub no_clock: bool,
    last_seconds: bool,
    pub scroll: (i16, i16),
    /// Scroll position asked for with the right button.
    centre: Option<(i16, i16)>,
    /// Mouse in map coordinates.
    pub mouse: (i16, i16),
    pub held: bool,
    was_held: bool,
    /// Passes in which a second click makes a double click.
    double: i16,
    pub mode: Mode,
    pub nuke: bool,
    nuke_next: usize,
    pub slot: usize,
    /// The panel: skill ids (0 = none) and what is left of them.
    pub skills: [u16; 8],
    pub counts: [i16; 8],
    /// The lemming under the mouse for each rank of `$37dcc`.
    pub hover: [Option<usize>; 5],
    pointed: i32,
    /// Tiles drawn now are not solid. A mistake of the original: `$1f9c` tests a register that only
    /// its first caller sets, and an object of kind 7 running back leaves it negative.
    hollow: bool,
    pub over: bool,
    /// Passes since the start.
    pub frame_no: i32,
    hatch_opens: bool,
    release_in: i16,
    next_entrance: i16,
    /// Sounds started in the last pass.
    pub sounds: Vec<i16>,
    /// The music starts with this pass.
    pub music: bool,
    /// Objects behind the lemmings, and small sprites in front of them.
    pub sprites: Vec<Sprite>,
    pub bobs: Vec<Bob>,
    /// Pixels of thin lines and curves, colour 4.
    pub dots: Vec<(i16, i16)>,
    /// Where each line or curve starts in `dots`.
    pub paths: Vec<usize>,
    /// Pixels of poured liquids, which set the third plane only (`$102fc`).
    pub drops: Vec<(i16, i16)>,
    /// Lemmings that went out of play in the last pass and are still in its picture.
    pub leaving: Vec<usize>,
    pub(crate) stamps: Vec<Stamp>,
    pub(crate) steel_hit: bool,
    pub(crate) paused: bool,
    pub(crate) fast: bool,
    /// Ticks a pass and those left, counting the current one.
    pub(crate) ticks: i16,
    pub(crate) left: i16,
    pub(crate) swings: i16,
    pub(crate) entrances: i16,
    pub(crate) pourers: i16,
    pub(crate) hatch_frames: i16,
    /// Goal and last free point of a movement (`g.138`, `g.13c`).
    pub(crate) target: (i16, i16),
    pub(crate) free: (i16, i16),
    pub(crate) seg: i16,
    pub(crate) shift: u32,
    /// Strength of the fan, 0-8, and its force.
    fan: i16,
    pub(crate) fan_force: u32,
    pub(crate) lift: i16,
    /// Lemmings outside of these are lost.
    pub(crate) limit_left: i16,
    pub(crate) limit_top: i16,
    pub(crate) right: i16,
    pub(crate) bottom: i16,
    /// Result of the last assignment, and whether it played its own sound.
    pub(crate) ok: bool,
    pub(crate) own_sound: bool,
    pub(crate) fx: i16,
    pub(crate) old_state: i16,
    /// The lemming that aims at the mouse.
    pub(crate) aiming: Option<usize>,
    pub(crate) aim_lock: bool,
    /// It slid off ice, so the ice does not take it again at once.
    pub(crate) basher: bool,
    /// Skis or rolls on level ground: a state entered now counts as assigned by the player. The
    /// original tells the two apart by a register that holds the slope here.
    pub(crate) flat: bool,
    seed: u32,
}

impl Sim {
    /// A level at its start. `total`: lemmings to release.
    pub fn new(a: Arc<Assets>, level: Arc<Level>, total: usize) -> Sim {
        let mut s = Sim::build(a, level, total);
        s.animate();
        s
    }

    /// The same before the first step of the objects' animation.
    pub fn build(a: Arc<Assets>, level: Arc<Level>, total: usize) -> Sim {
        let mut cells = Cells::from_slice(&level.cells);
        cells.resize(CELLS);
        let (lo, hi) = (level.min_scroll, level.max_scroll);
        let mut s = Sim {
            m: Mem::new(a.prog.clone()),
            cols: level.columns,
            rows: level.rows,
            planes: planes::Planes::new(),
            shown: Vec::new(),
            changed: true,
            cells,
            lems: Vec::with_capacity(total),
            total,
            saved: 0,
            active: 0,
            alive: total as i16,
            minutes: level.minutes as i16,
            seconds: level.seconds as i16,
            refreshes: 0,
            no_clock: false,
            last_seconds: false,
            scroll: level.start_scroll,
            centre: None,
            mouse: (0, 0),
            held: false,
            was_held: false,
            double: 0,
            mode: Mode::Normal,
            nuke: false,
            nuke_next: 0,
            slot: 0,
            skills: level.skills,
            counts: level.counts.map(|n| n as i16),
            hover: [None; 5],
            pointed: 0,
            hollow: false,
            over: false,
            frame_no: -1,
            hatch_opens: false,
            release_in: 0x2c,
            next_entrance: 0,
            sounds: Vec::new(),
            music: false,
            sprites: Vec::new(),
            bobs: Vec::new(),
            dots: Vec::new(),
            paths: Vec::new(),
            drops: Vec::new(),
            leaving: Vec::new(),
            stamps: Vec::new(),
            steel_hit: false,
            paused: false,
            fast: false,
            ticks: 1,
            left: 0,
            swings: 0,
            entrances: 0,
            pourers: 0,
            hatch_frames: 0,
            target: (0, 0),
            free: (0, 0),
            seg: 0,
            shift: 0,
            fan: 0,
            fan_force: 0,
            lift: 0,
            limit_left: lo.0 + 16,
            limit_top: lo.1 + 16,
            right: hi.0 + 335,
            bottom: hi.1 + 184,
            ok: false,
            own_sound: false,
            fx: 0,
            old_state: 0,
            aiming: None,
            aim_lock: false,
            basher: false,
            flat: false,
            seed: 0x2545_f491,
            level,
            a,
        };
        s.clear_border();
        s.build_objects();
        s.draw_all();
        s.redraw();
        s.shown = vec![0; 4 * PLANE];
        s.planes.copy_to(&mut s.shown, 0, (4 * PLANE) as u32);
        s
    }

    /// Plays a sound effect (`$5fa`).
    pub(crate) fn sound(&mut self, n: i16) {
        self.fx = n;
        self.sounds.push(n);
    }

    /// The program mixes the position of the video beam into its random numbers (`$1b54`), which
    /// cannot be reproduced; any noise will do.
    pub(crate) fn random(&mut self) -> u16 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.seed as u16
    }
}

/// Sammenlignelig tilstand: en hash over alle lemmingers position, tilstand
/// og billede. Bruges af memtrace og af 6502-proben, saa pc og C64 kan
/// sammenligne resultatet (PLAN-C64 runde 24 og 25).
pub fn state_hash(s: &Sim) -> u32
{
    // u32-fold: 64-bit-talsaritmetikk ville dra compiler_builtins' u128-
    // goer med ind i 6502-programmet (PLAN-C64 runde 26, 40 KB kode).
    s.lems
        .iter()
        .map(|l| {
            (l.x as u32)
                ^ ((l.y as u32) << 16)
                ^ ((l.state as u32) << 8)
                ^ ((l.frame as u32) << 24)
        })
        .fold(2166136261u32, |a, b| a.wrapping_mul(16777619) ^ b)
}
