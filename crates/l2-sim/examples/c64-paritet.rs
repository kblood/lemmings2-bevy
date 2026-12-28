//! Pc-siden af c64/test/paritet.py: skriver banebilledet, en liste af
//! tildelinger og pc'ens spor pr. trin.
//! `c64-paritet BANE TRIN MAPPE [LISTE]` (bane 0-119). LISTE: linjer med
//! `trin evne [lemming]` (evne i hex); uden den gives banens evner paa skift,
//! eller kun dem i PARITET_SKILLS ("08,0f") af dem.
#[path = "common/image.rs"]
mod image;

use l2_data::{level::Level, program::Program, source::find_folder};
use l2_sim::{Assets, Input, Sim, terrain::PLANE};
use std::{fmt::Write, sync::Arc};

/// Tabellen paa $b104: kan figuren i tilstanden faa evnen?
fn takes(s: &Sim, k: usize, skill: u16) -> bool {
    let l = &s.lems[k];
    let bit = match skill {
        0x12 => Some(3),
        0x16 => Some(2),
        0x02 => Some(0),
        0x0c => Some(1),
        0x29 => Some(4),
        0x2a => Some(5),
        0x28 => Some(6),
        0x0a => Some(7),
        _ => None,
    };
    if l.gone() || bit.is_some_and(|b| l.can(b)) || skill == 0x18 && l.fuse != 0 || l.state as u16 == skill {
        return false;
    }
    let words = 0xb104 + l.state as i32 as u32 * 8 + if skill < 32 { 4 } else { 0 };
    s.m.l(words) >> (skill & 31) & 1 != 0
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let n: usize = args[0].parse().unwrap();
    let passes: usize = args[1].parse().unwrap();
    let out = std::path::Path::new(&args[2]);
    let src = find_folder().expect("set L2_DATA to the game directory");
    let prog = Arc::new(Program::load(&src).unwrap());
    let level = Arc::new(Level::load(&prog, n).unwrap());
    let assets = Arc::new(Assets::load(&src, prog.clone(), level.style).unwrap());
    let mut s = Sim::new(assets, level.clone(), 60);
    let reu = image::build(&prog, &s);
    std::fs::write(out.join("level.reu"), reu).unwrap();

    let list: Option<Vec<(usize, u16, Option<usize>)>> = args.get(3).map(|f| {
        std::fs::read_to_string(f)
            .unwrap()
            .lines()
            .map(|l| l.split('#').next().unwrap().split_whitespace().collect::<Vec<_>>())
            .filter(|w| !w.is_empty())
            .map(|w| {
                let skill = u16::from_str_radix(w[1].trim_start_matches("0x"), 16).unwrap();
                (w[0].parse().unwrap(), skill, w.get(2).map(|v| v.parse().unwrap()))
            })
            .collect()
    });
    let skills: Vec<u16> = level.skills.iter().zip(level.counts).filter(|(s, c)| **s != 0 && *c != 0).map(|(s, _)| *s).collect();
    let skills: Vec<u16> = match std::env::var("PARITET_SKILLS") {
        Ok(v) if !v.is_empty() => v.split(',').map(|s| u16::from_str_radix(s.trim(), 16).unwrap()).filter(|s| skills.contains(s)).collect(),
        _ => skills,
    };

    let (mut trace, mut lems, mut script) = (String::new(), Vec::new(), Vec::new());
    let mut given = 0;
    for i in 0..passes {
        // Evnen gives efter trinnene: se paa en kopi, hvem der kan faa den der.
        let wanted = match &list {
            Some(list) => list.iter().find(|a| a.0 == i).map(|a| (a.1, a.2)),
            None => (i >= 60 && i % 25 == 10 && !skills.is_empty()).then(|| (skills[given % skills.len()], None)),
        };
        let mut input = Input::default();
        if let Some((skill, lemming)) = wanted {
            let lemming = lemming.or_else(|| {
                let mut after = s.clone();
                after.pass(&Input::default());
                let can: Vec<usize> = (0..after.lems.len()).filter(|&k| takes(&after, k, skill)).collect();
                (!can.is_empty()).then(|| can[given * 7 % can.len()])
            });
            if let Some(k) = lemming {
                if k < s.lems.len() {
                    input.give = Some((k, skill));
                    script.extend_from_slice(&(i as u16).to_le_bytes());
                    script.extend_from_slice(&[k as u8, skill as u8]);
                }
            }
            given += 1;
        }
        s.pass(&input);
        let active = s.lems.iter().filter(|l| !l.gone()).count();
        writeln!(trace, "{i:4} {:08x} {active:2} {:2} {}", l2_sim::state_hash(&s), s.saved, s.over as u8).unwrap();
        lems.push(s.lems.len() as u8);
        for l in &s.lems {
            for v in [l.x, l.y, l.dir, l.state, l.frame, l.fall] {
                lems.extend_from_slice(&v.to_le_bytes());
            }
            lems.extend_from_slice(&[l.turned, l.gone() as u8, l.abil, 0]);
        }
    }
    let terrain: Vec<u8> = (0..5 * PLANE as u32).flat_map(|i| s.planes.read(i).to_le_bytes()).collect();
    std::fs::write(out.join("pc.terrain"), terrain).unwrap();
    let objects: Vec<u8> = (l2_sim::mem::OBJECTS..l2_sim::mem::LINKS).step_by(2).flat_map(|a| s.m.w(a).to_le_bytes()).collect();
    std::fs::write(out.join("pc.objects"), objects).unwrap();
    std::fs::write(out.join("pc.txt"), trace).unwrap();
    std::fs::write(out.join("pc.lems"), lems).unwrap();
    std::fs::write(out.join("script.bin"), script).unwrap();
}
