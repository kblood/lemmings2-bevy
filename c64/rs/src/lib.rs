#![no_std]
//! Reglerne fra `l2-sim`, som C-programmet kalder. Ét level ad gangen.
//! Terræn-designet er låst (PLAN-C64 runde 10 og 17): planer og kunst i REU,
//! kun den aktive del i RAM. Den delte kerne kompilerer nu til mos-c64-none
//! (PLAN-C64 runde 22); herfra bygges proben der instansierer Sim med bane 0.

extern crate alloc;

pub mod reu;

#[no_mangle]
pub extern "C" fn r_passes() -> u16 { 4 }

/// Sonde: beviser at den delte kerne kompileres ind.
#[no_mangle]
pub extern "C" fn r_plane() -> u16 { l2_sim::terrain::PLANE as u16 }

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }

/* ---- Heap: en bump-allokator i det ledige RAM-omraade ---- */

use core::alloc::{GlobalAlloc, Layout};

/// Starter i $5800 og vokser op til $8C00 (skerm B): 13 KB.
const HEAP_START: u16 = 0x5800;
const HEAP_END: u16 = 0x8C00;

struct Bump;

static mut CUR: u16 = HEAP_START;

unsafe impl GlobalAlloc for Bump
{
    unsafe fn alloc(&self, l: Layout) -> *mut u8
    {
        let size = (l.size() + l.align() - 1) as u32;
        let cur = CUR as u32;
        let start = (cur + l.align() as u32 - 1) & !(l.align() as u32 - 1);
        if start + size > HEAP_END as u32 {
            return core::ptr::null_mut();
        }
        CUR = (start + size) as u16;
        start as *mut u8
    }

    unsafe fn dealloc(&self, _p: *mut u8, _l: Layout)
    {
        /* bump: intet gendannes */
    }
}

#[global_allocator]
static ALLOC: Bump = Bump;

/* ---- Sim live på 6502: bane 0, walk-only ---- */
/*
 * Datafilerne er gitignoreret og skrives af c64-level-eksemplet:
 * data/astyle.dat (udpakket stil), data/level0.bin (bane 0 som blob) og
 * data/prog.bin (de 32 programbyte walk-only-kørslen læser, som par af
 * (base u16, len u16, bytes)). Se PLAN-C64 runde 23-25.
 */
use alloc::string::String;
use alloc::vec::Vec;
use l2_data::level::{Level, Placement};
use l2_data::program::Program;
use l2_sim::Input;

const LEVEL0: &[u8] = include_bytes!("data/level0.bin");
const PROGBIN: &[u8] = include_bytes!("data/prog.bin");

struct Reader<'a>
{
    d: &'a [u8],
    p: usize,
}

impl<'a> Reader<'a>
{
    fn new(d: &'a [u8]) -> Reader<'a>
    {
        Reader { d, p: 0 }
    }

    fn u8(&mut self) -> u8
    {
        let v = self.d[self.p];
        self.p += 1;
        v
    }

    fn u16(&mut self) -> u16
    {
        u16::from_le_bytes([self.u8(), self.u8()])
    }

    fn i16(&mut self) -> i16
    {
        self.u16() as i16
    }

    fn bytes(&mut self, n: usize) -> &'a [u8]
    {
        let s = &self.d[self.p..self.p + n];
        self.p += n;
        s
    }
}

/// Banens blob, som c64-level skriver den (layout i examplets hovedkommentar).
fn level_from_blob(d: &[u8]) -> Level
{
    let mut r = Reader::new(d);
    let columns = r.u16() as usize;
    let rows = r.u16() as usize;
    let ntile = r.u16() as usize;
    let nplace = r.u16() as usize;
    let mut skills = [0u16; 8];
    for s in skills.iter_mut() {
        *s = r.u16();
    }
    let mut counts = [0u8; 8];
    for c in counts.iter_mut() {
        *c = r.u8();
    }
    let minutes = r.u8() as i8;
    let seconds = r.u8() as i8;
    let gold_loss = r.u8() as i8 as i16;
    let release_rate = r.i16();
    let start_scroll = (r.i16(), r.i16());
    let min_scroll = (r.i16(), r.i16());
    let max_scroll = (r.i16(), r.i16());
    let _ = ntile;
    let ncell = columns * rows;
    let mut idx: Vec<u32> = Vec::with_capacity(ncell);
    for _ in 0..ncell {
        idx.push(r.u16() as u32);
    }
    let mut cells: Vec<u32> = Vec::with_capacity(ncell);
    for (i, t) in idx.iter().enumerate() {
        let f = r.u8() as u32;
        cells.push(*t | ((f & 1) << 30) | ((f & 2) << 29) | ((f & 4) << 28));
        let _ = i;
    }
    let mut placements: Vec<Placement> = Vec::with_capacity(nplace);
    for _ in 0..nplace {
        placements.push(Placement {
            kind: r.i16(),
            x: r.i16(),
            y: r.i16(),
            across: r.i16(),
            down: r.i16(),
        });
    }
    let n = r.u8() as usize;
    let title = String::from_utf8_lossy(r.bytes(n)).into_owned();
    Level {
        title,
        skills,
        counts,
        minutes,
        seconds,
        start_scroll,
        min_scroll,
        max_scroll,
        gold_loss,
        release_rate,
        style: 0,
        columns,
        rows,
        cells,
        placements,
    }
}

fn thin_program(d: &[u8]) -> Program
{
    let mut r = Reader::new(d);
    let mut ranges: Vec<(u32, Vec<u8>)> = Vec::new();
    while r.p + 4 <= d.len() {
        let base = r.u16() as u32;
        let len = r.u16() as usize;
        ranges.push((base, r.bytes(len).to_vec()));
    }
    let refs: Vec<(u32, &[u8])> = ranges.iter().map(|(a, b)| (*a, b.as_slice())).collect();
    Program::thin(&refs)
}

/// Kør bane 0 walk-only i `passes` pass og returner tilstandshashen, som
/// memtrace på pc beregner (PLAN-C64 runde 24-25: sammenligneligt resultat).
#[no_mangle]
pub extern "C" fn r_sim_run(_passes: u16) -> u64
{
    // PLAN-C64 runde 25: astyle.dat (37 KB udpakket) kan ikke ligge i RAM
    // ved siden af kode og skarme, saaledes at C64'ens Style skal bygges af
    // level-blobben og en genereret anims-tabel. Indtil da: sonde.
    let _lv = level_from_blob(LEVEL0);
    let _pr = thin_program(PROGBIN);
    u64::MAX
}
