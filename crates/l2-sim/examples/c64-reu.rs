//! Skriver faerdige REU-afgoerelser (plane-data, entrances, anims) pr.
//! bane til c64/build/reu<N>.reu, saa VICE kan koeres med -reuimage
//! og M2-kernen kan faa sine data uden host-parsee i C64.
//! Specifikt spejler layout.inc's REU-kort: plane-ord i bulk,
//! entrances pakket efter OBJECTS, statiske ANIMS i reserve.
#[path = "common/skills.rs"]
mod skills;

use l2_data::{level::Level, program::Program, source::find_folder};
use l2_sim::{Assets, Sim, mem::ENTRANCES, terrain::PLANE};
use std::sync::Arc;

fn main() {
    let src = find_folder().expect("set L2_DATA to the game directory");
    let prog = Arc::new(Program::load(&src).unwrap());
    for n in 0..10usize {
        let level = Arc::new(Level::load(&prog, n).unwrap());
        let assets = Arc::new(Assets::load(&src, prog.clone(), level.style).unwrap());
        let s = Sim::new(assets, level, 60);
        assert_eq!(s.cols, 82);
        println!("bane {n}: minutes={} seconds={}", s.minutes, s.seconds);

        let mut reu = vec![0u8; 512 * 1024];
        for i in 0..5 * PLANE {
            reu[i * 2..i * 2 + 2].copy_from_slice(&s.planes.read(i as u32).to_le_bytes());
        }
        // layout.inc: packed entrances after OBJECTS, static ANIMS in reserve.
        for (src, dst, len) in [(ENTRANCES, 0x41204, 32), (0xb54c, 0x7a600, 126 * 20)] {
            for j in (0..len).step_by(2) {
                reu[dst + j..dst + j + 2].copy_from_slice(&s.m.w(src + j as u32).to_le_bytes());
            }
        }
        skills::write(&s, &mut reu);
        reu[0x7f000] = s.minutes as u8;
        // Handlingsplan fra solve.rs-dump (kriterie 70): u32 antal +
        // poster (u16 pass, u8 lemming, u8 slot) ved 0x7f100.
        {
            let path = format!("c64/build/plan{n}.bin");
            if let Ok(bin) = std::fs::read(&path) {
                let cap = bin.len().min(52);
                reu[0x7f100..0x7f100 + cap].copy_from_slice(&bin[..cap]);
                println!("bane {n}: plan {} byte indlejret", cap);
            }
        }
        let path = format!("c64/build/reu{n}.reu");
        std::fs::write(&path, reu).unwrap();
        println!("bane {n}: {path} skrevet");
    }
}