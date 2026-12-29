//! Skriver faerdige REU-afgoerelser (plane-data, entrances, anims) pr.
//! bane til c64/build/reu<N>.reu, saa VICE kan koeres med -reuimage
//! og M2-kernen kan faa sine data uden host-parsee i C64.
//! Specifikt spejler layout.inc's REU-kort: plane-ord i bulk,
//! entrances pakket efter OBJECTS, statiske ANIMS i reserve.
#[path = "common/image.rs"]
mod image;

use l2_data::{level::Level, program::Program, source::find_folder};
use l2_sim::{Assets, Sim};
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
    let max = std::env::args()
        .nth(1)
        .and_then(|a| a.parse::<usize>().ok())
        .unwrap_or(10);
    // Med alle 120 baner foelger ogsaa de fire oevebaner (120-123).
    for n in 0..if max == 120 { 124 } else { max } {
        let mut level = Level::load(&prog, n).unwrap();
        if n >= 120 {
            // spilleren vaelger selv evnerne; front.c skriver dem i billedet
            (level.skills, level.counts) = (std::array::from_fn(|i| i as u16 + 1), [99; 8]);
        }
        let level = Arc::new(level);
        let assets = Arc::new(Assets::load(&src, prog.clone(), level.style).unwrap());
        let mut s = Sim::new(assets, level, 60);
        s.no_clock = n >= 120;
        println!("bane {n}: cols={} minutes={} seconds={}", s.cols, s.minutes, s.seconds);

        let mut reu = image::build(&prog, &s);
        reu[0x7f200..0x7f400].copy_from_slice(&sprites);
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