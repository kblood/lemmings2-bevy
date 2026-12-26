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
    for (src, dst, len) in [(ENTRANCES, 0x41204, 32), (0xb54c, 0x7a600, 108 * 20)] {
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
        std::fs::write("c64/build/m3.reu", reu).unwrap();
    } else {
        std::fs::write("c64/build/m1.reu", reu).unwrap();
    }
}
