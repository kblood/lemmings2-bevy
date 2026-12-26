//! Maaler hvilke programtabeller en walk-only-kørsel rører (PLAN-C64 runde 23).
//!
//! Til 6502 kan hele Amiga-programafbildet ikke med; kører vi kun reglerne
//! uden evner, skal kun et lille udsnit af programmet med. Examplet kører
//! bane 60 uden input og grupperer de læste adresser i intervaller.

use l2_data::{level::Level, program::Program, source::find_folder};
use l2_data::SKILLS;
use l2_sim::{Assets, Input, Sim, mem};
use std::sync::Arc;

fn skill(name: &str) -> u16
{
    SKILLS.iter().position(|n| *n == name).unwrap() as u16
}

fn main()
{
    let Some(src) = find_folder() else {
        eprintln!("ingen L2_DATA");
        return;
    };
    let prog = Arc::new(Program::load(&src).unwrap());
    let level = Arc::new(Level::load(&prog, 60).unwrap());
    let assets = Arc::new(Assets::load(&src, prog.clone(), level.style).unwrap());
    let mut s = Sim::new(assets, level, 60);
    mem::trace_start();
    for i in 0..1000 {
        // Giv evner undervejs, saa stempelperne og tegnelaesene kommer med.
        if i == 200 {
            s.pass(&Input { give: Some((0, skill("Digger"))), ..Default::default() });
        }
        if i == 400 {
            s.pass(&Input { give: Some((1, skill("Builder"))), ..Default::default() });
        }
        if i == 600 {
            s.pass(&Input { give: Some((2, skill("Blocker"))), ..Default::default() });
        }
        s.pass(&Input::default());
    }
    eprintln!("lemmer: {}, udskrift: {} mode {:?}", s.lems.len(), s.counts[0], s.mode);
    let n = mem::trace_stop();
    let mut v: Vec<u32> = (0..n).map(|i| mem::trace_addr(i)).collect();
    v.sort_unstable();
    let mut ranges: Vec<(u32, u32)> = Vec::new();
    for a in v {
        match ranges.last_mut() {
            Some(r) => {
                let last = r.0 + r.1 - 1;
                if a.wrapping_sub(last) <= 64 {
                    r.1 = a.wrapping_sub(r.0) + 1;
                } else {
                    ranges.push((a, 1));
                }
            }
            None => ranges.push((a, 1)),
        }
    }
    let total: u32 = ranges.iter().map(|(_, l)| *l).sum();
    println!("læste {n}, intervaller {}, byte i intervaller {total}", ranges.len());
    for (s, l) in ranges.iter().take(40) {
        println!("{s:#08x} +{l}");
    }
}