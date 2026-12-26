//! The parts of the original's memory whose layout matters (object records, projectiles, ropes ...).
//!
//! Records keep their original addresses because the program stores such addresses in lemmings and in
//! other records. Reads elsewhere fall through to the program's own tables; other writes are dropped.

use l2_data::program::Program;
use crate::prelude::Arc;
use crate::prelude::*;

pub const OBJECTS: u32 = 0x1a8fc;
pub const LINKS: u32 = 0x1b8fc;
const OBJECTS_END: u32 = 0x1bb00;
pub const ENTRANCES: u32 = 0x137d8;
/// One byte per 4x4 pixels, `STEER_ROW` bytes a row: which way kayaks and the like are pushed.
pub const STEER: u32 = 0x6a2c8;
pub const STEER_ROW: u32 = 0x148;
pub const SWINGS: u32 = 0xcda90;
pub const SWITCHES: u32 = 0xd1684;
pub const POURS: u32 = 0xd6984;
pub const POUR_SIZE: u32 = 0x3c8;

const REGIONS: [(u32, u32); 5] = [
    (OBJECTS, OBJECTS_END),
    (ENTRANCES, ENTRANCES + 0x20),
    (STEER, STEER + 0x3d80),
    (SWINGS, 0xd1704),
    (POURS, POURS + 4 * POUR_SIZE),
];

#[derive(Clone)]
pub struct Mem {
    prog: Arc<Program>,
    parts: [Vec<u8>; 5],
}

impl Mem {
    pub fn new(prog: Arc<Program>) -> Mem {
        Mem { prog, parts: REGIONS.map(|(a, b)| vec![0; (b - a) as usize]) }
    }

    fn find(a: u32) -> Option<(usize, usize)> {
        REGIONS.iter().position(|&(s, e)| (s..e).contains(&a)).map(|i| (i, (a - REGIONS[i].0) as usize))
    }

    pub fn b(&self, a: u32) -> u8 {
        match Mem::find(a) {
            Some((r, i)) => self.parts[r][i],
            None => {
                trace_add(a);
                self.prog.u8(a)
            }
        }
    }

    pub fn u(&self, a: u32) -> u16 {
        u16::from_be_bytes([self.b(a), self.b(a.wrapping_add(1))])
    }

    pub fn w(&self, a: u32) -> i16 {
        self.u(a) as i16
    }

    pub fn l(&self, a: u32) -> u32 {
        (self.u(a) as u32) << 16 | self.u(a.wrapping_add(2)) as u32
    }

    pub fn setb(&mut self, a: u32, v: u8) {
        if let Some((r, i)) = Mem::find(a) {
            self.parts[r][i] = v;
        }
    }

    pub fn set(&mut self, a: u32, v: i16) {
        self.setb(a, (v >> 8) as u8);
        self.setb(a.wrapping_add(1), v as u8);
    }

    pub fn setl(&mut self, a: u32, v: u32) {
        self.set(a, (v >> 16) as i16);
        self.set(a.wrapping_add(2), v as i16);
    }

    pub fn add(&mut self, a: u32, v: i16) -> i16 {
        let n = self.w(a).wrapping_add(v);
        self.set(a, n);
        n
    }

    pub fn clear(&mut self, a: u32, n: u32) {
        (a..a + n).for_each(|i| self.setb(i, 0));
    }
}

/* ---- Muaalekrog: hvilke programtabeller rører reglerne? ---- */
/*
 *PLAN-C64 runde 23: til 6502 kan hele programafbildet ikke med, så en
 *walk-only-kørsel af en bane måler hvilke adresser der bliver læst, og
 *kun de tabeller kan med. Krogen er pc-only i tanke, men koster ingen
 *gren på 6502 når TRACE_ON er falsk.
 */
static mut TRACE_ON: bool = false;
#[cfg(not(target_pointer_width = "16"))]
static mut TRACE_ADDRS: [u32; 16384] = [0; 16384];
#[cfg(target_pointer_width = "16")]
static mut TRACE_ADDRS: [u32; 4096] = [0; 4096];
static mut TRACE_N: usize = 0;

/// Hvor mange adresser der kan optegnes; 16-bit-targeten tåler ikke 64 KB.
const TRACE_CAP: usize = if cfg!(target_pointer_width = "16") { 4096 } else { 16384 };

fn trace_add(a: u32)
{
    unsafe {
        if TRACE_ON {
            let n = TRACE_N;
            if n < TRACE_CAP {
                TRACE_ADDRS[n] = a;
                TRACE_N = n + 1;
            }
        }
    }
}

/// Start optegningen af læste programadresser.
pub fn trace_start()
{
    unsafe {
        TRACE_ON = true;
        TRACE_N = 0;
    }
}

/// Stop og returner antallet optegnede adresser (maks 16384).
pub fn trace_stop() -> usize
{
    unsafe {
        TRACE_ON = false;
        TRACE_N
    }
}

/// Den i `i`'te optegnede adresse, kun meningsfuld mellem start og stop.
pub fn trace_addr(i: usize) -> u32
{
    unsafe { TRACE_ADDRS[i] }
}
