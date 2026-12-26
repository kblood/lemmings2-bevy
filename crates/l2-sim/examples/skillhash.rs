//! Per-pass tilstandshash med en fast skema af en evner: guldfil til
//! M3-pariteten af den haandskrevne 6502-kerne (PLAN-C64 runde 55/56,
//! milepael M3). Koer: `skillhash [bane] [passes] [skill-id]`.
//! Skemaen: giver evnen til foerste ikke-gnaeldte lem hver 100. pass
//! (pass 50, 150, 250, ...), ellers default-input.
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
    let passes: usize = std::env::args().nth(2).and_then(|v| v.parse().ok()).unwrap_or(1000);
    let skill: u16 = std::env::args().nth(3).and_then(|v| u32::from_str_radix(&v, 16).ok()).map(|v| v as u16).unwrap_or(0x11);
    let prog = Arc::new(Program::load(&src).unwrap());
    let level = Arc::new(Level::load(&prog, which).unwrap());
    let assets = Arc::new(Assets::load(&src, prog, level.style).unwrap());
    let mut s = Sim::new(assets, level, 60);
    println!("level {which} skill {skill:#x}, {passes} pass:");
    for i in 0..passes {
        let mut input = Input::default();
        if i % 100 == 50 {
            if let Some(idx) = s.lems.iter().position(|l| !l.gone()) {
                input.give = Some((idx, skill));
            }
        }
        s.pass(&input);
        let active = s.lems.iter().filter(|l| !l.gone()).count();
        println!("{:4} {:08x} {:2} {:2} {}", i, l2_sim::state_hash(&s), active, s.saved, s.over);
    }
}