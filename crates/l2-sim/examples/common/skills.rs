//! Fælles REU-data for Classic-evnerne i M3 og de ti banebilleder.
use l2_sim::Sim;

pub fn write(s: &Sim, reu: &mut [u8]) {
    use l2_sim::terrain::{NOT_SOLID, STEEL};
    // Ét flag pr. felt (1 stål, $80 ikke fast: billedet dér graves ikke væk) med
    // samme rækkeskridt som i assembleren (cols*2).
    for y in 0..s.rows {
        for x in 0..s.cols {
            let cell = s.cell((x * 16) as i16, (y * 8) as i16);
            reu[0x26700 + y * s.cols * 2 + x] = u8::from(cell & (NOT_SOLID | STEEL) == STEEL) | u8::from(cell & NOT_SOLID != 0) << 7;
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
