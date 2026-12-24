//! Reads the user's own files. Every test is skipped when they are not there.

use l2_data::{gfx, level::Level, mmd, program::Program, sfx, source::{Source, find_folder}, style::Style, STYLES};
use std::sync::Arc;

macro_rules! data {
    () => {
        match find_folder() {
            Some(s) => s,
            None => {
                eprintln!("skipped: no game files (set L2_DATA)");
                return;
            }
        }
    };
}

#[test]
fn all_levels_and_styles_parse() {
    let src = data!();
    let prog = Program::load(&src).unwrap();
    for i in 0..124 {
        let l = Level::load(&prog, i).unwrap();
        assert!(!l.title.is_empty() && l.title.len() <= 24, "level {i}");
        assert!(i >= 120 || l.style == i / 10, "level {i} has style {}", l.style);
    }
    for s in 0..12 {
        let s = Style::load(&src, s).unwrap();
        assert!(!s.tiles.is_empty() && !s.objects.is_empty(), "{}", s.name);
    }
}

#[test]
fn all_graphics_parse() {
    let src = data!();
    let prog = Program::load(&src).unwrap();
    for (bank, anims) in [(gfx::BANK_PANEL, 4), (gfx::BANK_COMMON, 22), (gfx::BANK_MASKS, 12), (gfx::BANK_MENU, 11)] {
        assert_eq!(gfx::program_bank(&prog, bank).unwrap().anims.len(), anims);
    }
    let l = gfx::lemmings(&src.load("alemms.comp").unwrap()).unwrap();
    assert_eq!(l.iter().map(|a| a.frames.len()).sum::<usize>(), 3133);
    assert_eq!(gfx::walker(&prog).unwrap().len(), 32);
    gfx::font_main(&prog).unwrap();
    gfx::font_panel(&prog).unwrap();
    gfx::digits(&prog).unwrap();
    gfx::program_screen(&prog, gfx::SCREEN_MENU).unwrap();
    gfx::program_screen(&prog, gfx::SCREEN_MAIN).unwrap();
    (0..12).for_each(|i| drop(gfx::tribe_card(&src, i).unwrap()));
}

#[test]
fn all_audio_plays() {
    let src = data!();
    let prog = Program::load(&src).unwrap();
    let fx = sfx::load(&src, &prog).unwrap();
    assert_eq!(fx.iter().filter(|e| !e.samples.is_empty()).count(), 54);
    assert_eq!((fx[1].rate, fx[8].rate, fx[57].rate), (11745, 6982, 11084)); // FORMATS-AUDIO.md
    let names = STYLES.iter().map(|s| format!("{s}/tune")).chain(["Maintune".into(), "endtune".into()]);
    for (name, seconds) in names.zip([163.2, 181.7, 181.7, 190.3, 134.1, 131.2, 134.4, 165.4, 124.4, 153.7, 128.9, 169.6, 117.1, 76.3]) {
        let m = mmd::Module::parse(&src.load(&name).unwrap()).unwrap_or_else(|e| panic!("{name}: {e}"));
        let rate = 8000;
        let mut p = mmd::Player::new(Arc::new(m), rate);
        let (mut n, mut peak) = (0u32, 0f32);
        while p.loops == 0 && n < rate * 300 {
            let [l, r] = p.next_frame();
            peak = peak.max(l.abs()).max(r.abs());
            n += 1;
        }
        let t = n as f64 / rate as f64;
        assert!((t - seconds).abs() < 1.5, "{name}: {t:.1} s, expected {seconds}");
        assert!(peak > 0.05 && peak <= 1.0, "{name}: peak {peak}");
    }
}
