//! Fælles REU-data for Classic-evnerne i M3 og de ti banebilleder.
use l2_sim::Sim;

/// Feltets faste punkter, en række pr. ord.
pub fn tile_mask(s: &Sim, tile: u16) -> [u16; 8] {
    let t = s.a.style.tiles.get(tile as usize).copied().unwrap_or([0; 32]);
    std::array::from_fn(|y| t[y] | t[8 + y] | t[16 + y] | t[24 + y])
}

/// Om celle `i` er stål, hvis billede ikke fylder det hele.
pub fn steel_holes(s: &Sim, i: usize) -> bool {
    use l2_sim::terrain::{NOT_SOLID, STEEL};
    let c = s.cells.get(i).unwrap_or(0);
    c & (NOT_SOLID | STEEL) == STEEL && tile_mask(s, (c & 0x3ff) as u16) != [0xffff; 8]
}

pub fn write(s: &Sim, reu: &mut [u8]) {
    use l2_sim::terrain::{NOT_SOLID, STEEL};
    // Ét stålflag pr. felt med samme rækkeskridt som i assembleren (cols*2).
    for y in 0..s.rows {
        for x in 0..s.cols {
            let cell = s.cell((x * 16) as i16, (y * 8) as i16);
            let at = 0x26700 + y * s.cols * 2 + x;
            reu[at] = u8::from(cell & (NOT_SOLID | STEEL) == STEEL);
            // Rækkens anden halvdel (c64/common/redraw.s): et stempel, der
            // sletter her, får alle ventende celler tegnet; 2 er stål med
            // huller i billedet, som selv skal genoprettes.
            let i = y * s.cols + x;
            let hit = s.cells.get(i).unwrap_or(0) & (NOT_SOLID | STEEL) != 0;
            reu[at + s.cols] = if steel_holes(s, i) { 2 } else { u8::from(hit) };
        }
    }
    // Masker på 16 pixel i blokke på 64 byte efter testsporet.
    // Første tre byte er forskydning fra fødderne og antal rækker.
    for (start, mask, count, x, y) in [(2, 6, 8, -7, -16), (10, 3, 4, -7, -15), (14, 9, 1, -8, -14)]
    {
        for i in 0..count {
            let f = s.a.masks.frame(mask - 1, i).unwrap();
            assert!(f.w == 16 && f.h <= 30);
            let at = 0x7d000 + (start + i) * 64;
            let dx = if mask == 6 {
                if i < 4 { 1 } else { -1 }
            } else {
                0
            };
            reu[at] = (x + dx + f.dx as i32) as u8;
            reu[at + 1] = (y + f.dy as i32) as u8;
            reu[at + 2] = f.h as u8;
            for (j, word) in f.data[..f.h].iter().enumerate() {
                reu[at + 3 + j * 2..at + 5 + j * 2].copy_from_slice(&word.to_le_bytes());
            }
        }
    }
}
