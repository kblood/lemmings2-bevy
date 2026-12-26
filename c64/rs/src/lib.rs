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
/// Proeven har ikke braekker paa $8C00, saa hojken kan vaekse til $C000.
#[cfg(feature = "probe")]
const HEAP_END: u16 = 0xC000;
#[cfg(not(feature = "probe"))]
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

    /// Vekst paa placing: hvis blokken er loeben top, kan den vaekse paa
    /// stedet - ellers spiser Vec-væksten hele hoejen.
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new_size: usize) -> *mut u8
    {
        let old = l.size() as u32;
        let want = new_size as u32;
        let cur = CUR as u32;
        if (p as u32) + old == cur && (p as u32) + want <= HEAP_END as u32 {
            CUR = ((p as u32) + want) as u16;
            return p;
        }
        let np = self.alloc(Layout::from_size_align_unchecked(new_size, l.align()));
        if !np.is_null() {
            core::ptr::copy_nonoverlapping(p, np, old as usize);
        }
        np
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
use alloc::vec;
use alloc::vec::Vec;
use l2_data::level::{Level, Placement};
use l2_data::program::Program;
use l2_sim::Input;

const LEVEL0: &[u8] = include_bytes!("data/level0.lz");
const PROGBIN: &[u8] = include_bytes!("data/prog.bin");
const STYLEBIN: &[u8] = include_bytes!("data/style.lz");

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

    fn u32(&mut self) -> u32
    {
        let lo = self.u16() as u32;
        let hi = self.u16() as u32;
        lo | (hi << 16)
    }

    fn bytes(&mut self, n: usize) -> &'a [u8]
    {
        let s = &self.d[self.p..self.p + n];
        self.p += n;
        s
    }
}

/// Banens blob, som c64-level skriver den (layout i examplets hovedkommentar).
fn level_from_blob(d: &[u8]) -> (Level, Vec<[u16; 32]>)
{
    let mut r = Reader::new(d);
    dbg(b'1');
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
    dbg(b'2');
    let mut tiles: Vec<[u16; 32]> = Vec::with_capacity(ntile);
    for _ in 0..ntile {
        let mut row = [0u16; 32];
        for w in row.iter_mut() {
            *w = r.u16();
        }
        tiles.push(row);
    }
    let ncell = columns * rows;
    // RLE: loeb af (antal u16, vaerdi) for flisindeks og (antal u8, vaerdi)
    // for flag; se c64-level-eksemplet.
    dbg(b'3');
    let mut idx: Vec<u32> = Vec::with_capacity(ncell);
    while idx.len() < ncell {
        let count = r.u16();
        let v = r.u16() as u32;
        for _ in 0..count {
            idx.push(v);
        }
    }
    dbg(b'4');
    let mut cells: Vec<u32> = Vec::with_capacity(ncell);
    let mut i = 0;
    while i < ncell {
        let count = r.u8();
        let f = r.u8() as u32;
        for _ in 0..count {
            if i < ncell {
                let t = idx[i];
                cells.push(t | ((f & 1) << 30) | ((f & 2) << 29) | ((f & 4) << 28));
                i += 1;
            }
        }
    }
    dbg(b'5');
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
    dbg(b'6');
    let n = r.u8() as usize;
    let title = String::from_utf8_lossy(r.bytes(n)).into_owned();
    let level = Level {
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
    };
    let _ = &tiles;
    (level, tiles)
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
/// Stilen fra style.bin: objects, de brugte anims og sprite-tællerne.
/// Tiles kommer fra level-blobben (kun dem banen bruger).
fn style_from_bin(d: &[u8], tiles: Vec<[u16; 32]>) -> l2_data::style::Style
{
    use l2_data::gfx::{Frame, SpriteBank};
    use l2_data::style::{CellAnim, ObjectType, Part, Style};

    let mut r = Reader::new(d);
    let nobj = r.u16() as usize;
    let mut objects: Vec<ObjectType> = Vec::with_capacity(nobj);
    for _ in 0..nobj {
        let kind = r.u16();
        let mut data = [0i16; 8];
        for v in data.iter_mut() {
            *v = r.i16();
        }
        let nparts = r.u16() as usize;
        let mut parts: Vec<Part> = Vec::with_capacity(nparts);
        for _ in 0..nparts {
            parts.push(Part {
                dx: r.i16(),
                dy: r.i16(),
                flags: r.u16(),
                graphic: r.u16(),
                bits: r.u32(),
            });
        }
        objects.push(ObjectType { kind, data, parts });
    }
    let nused = r.u16() as usize;
    let mut ids: Vec<u16> = Vec::with_capacity(nused);
    for _ in 0..nused {
        ids.push(r.u16());
    }
    let mut max = 0usize;
    for g in ids.iter() {
        if *g as usize >= max {
            max = *g as usize + 1;
        }
    }
    let mut anims: Vec<CellAnim> = Vec::with_capacity(max);
    for _ in 0..max {
        anims.push(CellAnim::default());
    }
    for (k, g) in ids.iter().enumerate() {
        let _ = k;
        let w = r.u16() as usize;
        let h = r.u16() as usize;
        let nf = r.u16() as usize;
        let mut frames: Vec<Vec<u16>> = Vec::with_capacity(nf);
        for _ in 0..nf {
            let mut row: Vec<u16> = Vec::with_capacity(w * h);
            for _ in 0..(w * h) {
                row.push(r.u16());
            }
            frames.push(row);
        }
        anims[*g as usize] = CellAnim { w, h, frames };
    }
    let nspr = r.u16() as usize;
    let mut banks: Vec<Vec<Frame>> = Vec::with_capacity(nspr);
    for _ in 0..nspr {
        let n = r.u16() as usize;
        banks.push(vec![Frame::default(); n]);
    }
    Style {
        name: "c64",
        tiles,
        objects,
        anims,
        sprites: SpriteBank { anims: banks },
        colours: [0; 16],
    }
}

/// Kør bane 0 walk-only i `passes` pass og returner tilstandshashen, som
/// memtrace på pc beregner (PLAN-C64 runde 24-26: sammenligneligt resultat).
/// Koer `passes` pass med bane 0; `out` er to celler: [0] = heap forbrugt
/// efter build, [1] = tilstandshashen. passes=0 bygger kun.
extern "C" {
    fn k_chrou();
}

/// Skriv et tegn via KERNAL, saa proben kan vise hvor langt den er kommen.
fn dbg(b: u8)
{
    unsafe {
        *(0x80 as *mut u8) = b;
        k_chrou();
    }
}

#[no_mangle]
pub extern "C" fn r_lz_probe(out: *mut u32)
{
    let v = l2_data::lz::lz_unpack(LEVEL0);
    unsafe {
        *out = v.len() as u32;
    }
}

#[no_mangle]
pub extern "C" fn r_sim_run(passes: u16, out: *mut u32)
{
    dbg(b'a');
    let lb = l2_data::lz::lz_unpack(LEVEL0);
    dbg(b'x');
    let (level, tiles) = level_from_blob(&lb);
    dbg(b'b');
    let style = style_from_bin(&l2_data::lz::lz_unpack(STYLEBIN), tiles);
    dbg(b'c');
    let prog = thin_program(PROGBIN);
    dbg(b'd');
    let assets = l2_sim::Assets {
        prog: l2_sim::prelude::Arc::new(prog),
        style: l2_sim::prelude::Arc::new(style),
        index: 0,
        common: l2_data::gfx::SpriteBank::default(),
        masks: l2_data::gfx::SpriteBank::default(),
    };
    let mut sim = l2_sim::Sim::new(l2_sim::prelude::Arc::new(assets), l2_sim::prelude::Arc::new(level), 60);
    dbg(b'e');
    unsafe {
        *out = (CUR - HEAP_START) as u32;
        for _ in 0..passes {
            sim.pass(&Input::default());
        }
        *out.add(1) = l2_sim::state_hash(&sim);
    }
}
