//! Per-pass tilstandshash for en bane walk-only (ingen skills): guldfil
//! til sammenligning af den haandskrevne 6502 walk-core (PLAN-C64
//! runde 55/56). Koer: `passhash [bane] [passes]`, skriv output til
//! crates/l2-sim/golden/.
use l2_data::{level::Level, program::Program, source::find_folder};
use l2_sim::{Assets, Input, Sim};
use std::sync::Arc;

fn main()
{
    let Some(src) = find_folder() else {
        eprintln!("ingen L2_DATA");
        return;
    };
    let which: usize = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(0);
    let passes: usize = std::env::args().nth(2).and_then(|v| v.parse().ok()).unwrap_or(300);
    let prog = Arc::new(Program::load(&src).unwrap());
    let level = Arc::new(Level::load(&prog, which).unwrap());
    let assets = Arc::new(Assets::load(&src, prog, level.style).unwrap());
    let mut s = Sim::new(assets, level, 60);
    // Prairiefter Astra §4.2: hash, aktive, saved og over-flag pr. pass,
    // saa 6502-kernen kan sammenlignes felt for felt ved afvigelse.
    println!("level {which} walk-only, {passes} pass:");
    for i in 0..passes {
        s.pass(&Input::default());
        let active = s.lems.iter().filter(|l| !l.gone()).count();
        println!("{:4} {:08x} {:2} {:2} {}", i, l2_sim::state_hash(&s), active, s.saved, s.over);
    }
}