//! Maaler hvilke programtabeller en kørsel rører, og tester det tynde program
//! (PLAN-C64 runde 23 og 24).
//!
//! Til 6502 kan hele Amiga-programafbildet (393 KB) ikke med; kun de
//! intervaller reglerne virkeligt læser kan. Eksemplet kører bane 60 med evner
//! undervejs, optager de læste adresser og udvider intervallisten indtil den
//! er lukket (fixed point), og sammenligner til sidst tilstanden med et
//! fuldt program: lemmer, udskrivne, solid-bit og positions-hash.

use l2_data::{SKILLS, level::Level, program::Program, source::find_folder};
use l2_sim::{Assets, Input, Sim, mem, terrain::{PLANE, SOLID}};
use std::sync::Arc;
/// Tællende allocator: hoejforbrug (peak) til 6502-budgettet (PLAN-C64 runde 34).
struct CountAlloc;
static CUR: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static PEAK: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
unsafe impl std::alloc::GlobalAlloc for CountAlloc {
    unsafe fn alloc(&self, l: std::alloc::Layout) -> *mut u8 {
        let p = std::alloc::System.alloc(l);
        let c = CUR.fetch_add(l.size(), std::sync::atomic::Ordering::Relaxed);
        let c = c + l.size();
        if c > PEAK.load(std::sync::atomic::Ordering::Relaxed) {
            PEAK.store(c, std::sync::atomic::Ordering::Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: std::alloc::Layout) {
        CUR.fetch_sub(l.size(), std::sync::atomic::Ordering::Relaxed);
        std::alloc::System.dealloc(p, l);
    }
}
#[global_allocator]
static COUNTER: CountAlloc = CountAlloc;


type R = (u32, usize);

fn skill(name: &str) -> u16
{
    SKILLS.iter().position(|n| *n == name).unwrap() as u16
}

/// Kører bane 60 i 1000 pass med evner givet undervejs; returnerer
/// (antal læste adresser, lemmer, udskrivne, solid-bit, positions-hash) og
/// optegner de læste adresser i en Vec som examplet kan gruppere.
fn run(prog: &Arc<Program>, src: &l2_data::source::Folder, level: &Arc<Level>, addrs: &mut Vec<u32>) -> (usize, usize, i16, u32, u32)
{
    let assets = Arc::new(Assets::load(src, prog.clone(), level.style).unwrap());
    let mut s = Sim::new(assets, level.clone(), 60);
    mem::trace_start();
    let noskill = std::env::var("NOSKILL").is_ok();
    for i in 0..1000 {
        if !noskill && i == 200 {
            s.pass(&Input { give: Some((0, skill("Digger"))), ..Default::default() });
        }
        if !noskill && i == 400 {
            s.pass(&Input { give: Some((1, skill("Builder"))), ..Default::default() });
        }
        if !noskill && i == 600 {
            s.pass(&Input { give: Some((2, skill("Blocker"))), ..Default::default() });
        }
        s.pass(&Input::default());
    }
    let n = mem::trace_stop();
    addrs.extend((0..n).map(|i| mem::trace_addr(i)));
    let ground: u32 = s.planes.owned_slice(SOLID as u32, PLANE as u32).iter().map(|w| w.count_ones()).sum();
    {
        let mut seen: Vec<i16> = Vec::new();
        for l in s.lems.iter() {
            if !seen.contains(&l.state) {
                seen.push(l.state);
            }
        }
        eprintln!("statehist: {seen:?}");
    }
    let poshash = l2_sim::state_hash(&s);
    // lem-dump: de foerste fem, saa thin og fuld kan sammenlignes pr. lem
    for l in s.lems.iter() {
        eprintln!("lem-dump: {} {} {} {}", l.x, l.y, l.state, l.frame);
    }
    (n, s.lems.len(), s.counts[0], ground, poshash)
}

/// Grupperer adresser i intervaller med mellemrum <= 64 byte.
fn intervals(mut v: Vec<u32>) -> Vec<R>
{
    v.sort_unstable();
    let mut out: Vec<R> = Vec::new();
    for a in v {
        match out.last_mut() {
            Some(r) => {
                let last = r.0 + r.1 as u32 - 1;
                if a.wrapping_sub(last) <= 64 {
                    r.1 = (a.wrapping_sub(r.0) + 1) as usize;
                } else {
                    out.push((a, 1));
                }
            }
            None => out.push((a, 1)),
        }
    }
    out
}

fn main()
{
    let Some(src) = find_folder() else {
        eprintln!("ingen L2_DATA");
        return;
    };
    let full = Arc::new(Program::load(&src).unwrap());
    eprintln!("baner: 0={:?} 1={:?}", Level::load(&full, 0).unwrap().title, Level::load(&full, 1).unwrap().title);
    let which: usize = std::env::var("LEVEL").ok().and_then(|v| v.parse().ok()).unwrap_or(60);
    let level = Arc::new(Level::load(&full, which).unwrap());
    {
        let mut kinds: Vec<i16> = Vec::new();
        for pl in level.placements.iter() {
            if !kinds.contains(&pl.kind) {
                kinds.push(pl.kind);
            }
        }
        eprintln!("placerings kinds: {kinds:?}");
    }

    let mut addrs = Vec::new();
    let f = run(&full, &src, &level, &mut addrs);
    let full_iv = intervals(std::mem::take(&mut addrs));
    println!("fuldt:   læste {} lemmer {} udskrift {} solid {} hash {:016x}", f.0, f.1, f.2, f.3, f.4);

    // Fixed point: udvid intervallisten indtil den tynde kørsel ikke læser
    // uden for den længere.
    let mut cur = full_iv.clone();
    for round in 0..8 {
        let got: Vec<(u32, Vec<u8>)> = cur.iter().map(|(a, n)| (*a, full.bytes(*a, *n).unwrap().to_vec())).collect();
        let refs: Vec<(u32, &[u8])> = got.iter().map(|(a, d)| (*a, d.as_slice())).collect();
        let thin = Arc::new(Program::thin(&refs));
        let mut addrs = Vec::new();
        let t = run(&thin, &src, &level, &mut addrs);
        let iv = intervals(std::mem::take(&mut addrs));
        println!("tynd r{}: intervaller {} byte {} læste {} lemmer {} udskrift {} solid {} hash {:016x}",
            round, iv.len(), iv.iter().map(|(_, n)| n).sum::<usize>(), t.0, t.1, t.2, t.3, t.4);
        if iv == cur {
            println!("lukket efter {} runder; tilstand #{}, solid {} hash {:?}",
                round + 1, if (t.1, t.2, t.3, t.4) == (f.1, f.2, f.3, f.4) { "samme som fuldt" } else { "ANDEN" }, t.3, t.4);
            break;
        }
        cur = iv;
    }
    let total: usize = cur.iter().map(|(_, n)| n).sum();
    println!("slutliste: {} intervaller, {} byte", cur.len(), total);
    println!("intervaller: {cur:?}");
    println!("peak-hoej: {} byte", PEAK.load(std::sync::atomic::Ordering::Relaxed));
}