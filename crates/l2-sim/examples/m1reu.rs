//! Write only the initial Classic 0 data for c64/test/m1.sh.
//! The emulator runs every tick independently of the host.
use l2_data::{level::Level, program::Program, source::find_folder};
use l2_sim::{Assets, Sim, mem::ENTRANCES, terrain::PLANE};
use std::sync::Arc;

fn main() {
    let src = find_folder().expect("set L2_DATA to the game directory");
    let prog = Arc::new(Program::load(&src).unwrap());
    let level = Arc::new(Level::load(&prog, 0).unwrap());
    let assets = Arc::new(Assets::load(&src, prog, level.style).unwrap());
    let s = Sim::new(assets, level, 60);
    assert_eq!((s.cols, s.minutes, s.seconds, s.level.release_rate), (82, 5, 0, 0));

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
    if std::env::args().nth(1).as_deref() == Some("m3") {
        use l2_sim::terrain::{NOT_SOLID, STEEL};
        // One steel flag per tile. The 164-byte stride shares the asm row table.
        for y in 0..24 {
            for x in 0..82 {
                let cell = s.cell(x * 16, y * 8);
                reu[0x26700 + y as usize * 164 + x as usize] =
                    u8::from(cell & (NOT_SOLID | STEEL) == STEEL);
            }
        }
        // Masker på 16 pixel i blokke på 64 byte efter testsporet.
        // Første tre byte er forskydning fra fødderne og antal rækker.
        for (start, mask, count, x, y) in [(2, 6, 8, -7, -16), (10, 3, 4, -7, -15), (14, 9, 1, -8, -14)] {
            for i in 0..count {
                let f = s.a.masks.frame(mask - 1, i).unwrap();
                assert!(f.w == 16 && f.h <= 30);
                let at = 0x7d000 + (start + i) * 64;
                let dx = if mask == 6 { if i < 4 { 1 } else { -1 } } else { 0 };
                reu[at] = (x + dx + f.dx as i32) as u8;
                reu[at + 1] = (y + f.dy as i32) as u8;
                reu[at + 2] = f.h as u8;
                for (j, word) in f.data[..f.h].iter().enumerate() {
                    reu[at + 3 + j * 2..at + 5 + j * 2].copy_from_slice(&word.to_le_bytes());
                }
            }
        }
        std::fs::write("c64/build/m3.reu", reu).unwrap();
    } else {
        std::fs::write("c64/build/m1.reu", reu).unwrap();
    }
}
