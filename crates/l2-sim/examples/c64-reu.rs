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
    let walkers = l2_data::gfx::walker(&prog).unwrap();
    // ANIMS contains metadata. Undo the horizontal pre-shift in the
    // walker images and bottom-align each silhouette in an 8x16 box.
    let mut sprites = [0u8; 32 * 16];
    for (i, img) in walkers.iter().enumerate() {
        for (y, row) in img.px.chunks_exact(img.w).enumerate() {
            for (x, &pixel) in row.iter().enumerate() {
                if pixel != l2_data::gfx::CLEAR {
                    let bit = x + 2 - (i & 15);
                    assert!(bit < 8);
                    sprites[i * 16 + 16 - img.h + y] |= 0x80 >> bit;
                }
            }
        }
    }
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
        reu[0x7f200..0x7f400].copy_from_slice(&sprites);
        skills::write(&s, &mut reu);
        reu[0x7f000] = s.minutes as u8;
        // Classic maps have one exact exit pixel (contact.rs, liquid link 0).
        let mut door = None;
        let mut water = 0x7f00e;
        for y in (0..192).step_by(8) {
            for x in (0..1312).step_by(16) {
                let c = s.cell(x, y);
                // Store contiguous runs of water cells as (row, first, end).
                if c & 0x0fc0_1800 == 0x401000 {
                    let col = (x / 16) as u8;
                    if water > 0x7f00e && reu[water - 3] == y as u8 && reu[water - 1] == col {
                        reu[water - 1] += 1;
                    } else {
                        assert!(water < 0x7f00e + 48);
                        reu[water..water + 3].copy_from_slice(&[y as u8, col, col + 1]);
                        water += 3;
                    }
                }
                if c & 0x0fc0_1800 == 0x1000 {
                    assert_eq!((c >> 20) & 3, 1);
                    assert!(door.is_none());
                    door = Some((x + ((c >> 13) & 15) as i16, y + ((c >> 17) & 7) as i16));
                }
            }
        }
        let (x, y) = door.unwrap();
        reu[0x7f001..0x7f003].copy_from_slice(&x.to_le_bytes());
        reu[0x7f003] = y as u8;
        reu[0x7f004] = 0x50 + s.a.index as u8;
        reu[0x7f005] = s.m.w(0xc02c + s.a.index as u32 * 2) as u8;
        for (i, &skill) in s.level.skills.iter().enumerate() {
            reu[0x7f006 + i] = skill as u8;
        }
        // Handlingsplan fra solve.rs-dump (kriterie 70): u32 antal +
        // poster (u16 pass, u8 lemming, u8 slot) ved 0x7f100.
        {
            let path = format!("c64/build/plan{n}.bin");
            if let Ok(bin) = std::fs::read(&path) {
                let cap = bin.len().min(100);
                reu[0x7f100..0x7f100 + cap].copy_from_slice(&bin[..cap]);
                println!("bane {n}: plan {} byte indlejret", cap);
            }
        }
        let path = format!("c64/build/reu{n}.reu");
        std::fs::write(&path, reu).unwrap();
        println!("bane {n}: {path} skrevet");
    }
}