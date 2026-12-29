//! The award of a piece of the talisman, the ending and the small map of the preview, against the
//! program's own code run in `l2-amiga`: every picture they show, in order and pixel by pixel, and every
//! sound they ask for. Skipped without the game's files.

use l2_amiga::{Amiga, Hook, Picture};
use l2_app::{
    art::Art,
    canvas::Canvas,
    front::{Cue, Tune},
    menus::{self, Outcome},
    save::{LEVELS, Results, TRIBES},
    scenes::{Award, Ending, perfect, whole},
};
use l2_data::{gfx::Image, level::Level, program::Program, source::{Source, find_folder}};
use l2_sim::{Assets, Medal, Sim};
use std::sync::Arc;

/// The program's results: ten levels per tribe, each a word for the saved and one for the medal.
const RESULTS: u32 = 0xd78a4;
const VARS: u32 = 0x1340e;

struct Studio {
    src: Arc<dyn Source>,
    art: Art,
}

impl Studio {
    fn new() -> Option<Studio> {
        let Some(src) = find_folder() else {
            eprintln!("skipped: no game files (set L2_DATA)");
            return None;
        };
        let src: Arc<dyn Source> = Arc::new(src);
        let art = Art::load(&*src, Arc::new(Program::load(&*src).unwrap())).unwrap();
        Some(Studio { src, art })
    }

    /// The program, with its drawing surfaces set up and what needs a disk or a player answered here.
    fn original(&self, r: &Results, tribe: usize) -> Amiga {
        let mut a = Amiga::program(self.src.clone(), 1000).unwrap();
        for routine in [0x162a, 0x17ac] {
            a.run(routine).unwrap();
        }
        // Copper, blitter and planes.
        a.chip(0x96, 0x87c0);
        a.chip(0x44, 0xffff);
        a.chip(0x46, 0xffff);
        for (t, levels) in r.levels.iter().enumerate() {
            for (l, (saved, medal)) in levels.iter().enumerate() {
                let at = RESULTS + (t * LEVELS + l) as u32 * 4;
                a.poke_word(at, *saved as u16);
                a.poke_word(at + 2, *medal as u16);
            }
        }
        a.poke_word(VARS + 0x14c, tribe as u16);
        a.hook(0x115ba, Hook::Load);
        a.hook(0x5fa, Hook::Note(VARS + 0x15c));
        a.hook(0x14ee, Hook::Click);
        a.hook(0x11500, Hook::Skip);
        a.hook(0x15dd8, Hook::Skip);
        a.hook(0x15b2a, Hook::Note(0));
        a.hook(0x15b96, Hook::Note(0));
        a
    }
}

fn canvas(p: Picture) -> Canvas {
    Canvas { px: Image { w: 320, h: 200, px: p.pix }, palettes: vec![(0, p.colours)], ham: p.ham, ..Default::default() }
}

/// Adds a picture that differs from the one before it.
fn add(film: &mut Vec<Vec<u8>>, c: &Canvas) {
    let p = c.rgba();
    if film.last() != Some(&p) {
        film.push(p);
    }
}

fn same(name: &str, original: &[Vec<u8>], ours: &[Vec<u8>]) {
    for (i, (a, b)) in original.iter().zip(ours).enumerate() {
        let wrong: Vec<_> = (0..64_000).filter(|k| a[k * 4..][..4] != b[k * 4..][..4]).collect();
        if let Some(k) = wrong.first() {
            if let Ok(dir) = std::env::var("L2_DIFF") {
                let rgb = |p: &[u8]| p.as_chunks::<4>().0.iter().flat_map(|c| [c[0], c[1], c[2]]).collect::<Vec<u8>>();
                std::fs::write(format!("{dir}/original.rgb"), rgb(a)).unwrap();
                std::fs::write(format!("{dir}/ours.rgb"), rgb(b)).unwrap();
            }
            panic!("{name}: picture {i} of {} differs in {} pixels, first at {},{}", original.len(), wrong.len(), k % 320, k / 320);
        }
    }
    assert_eq!(original.len(), ours.len(), "{name}: number of pictures");
}

/// Results with some tribes finished in medals that change from tribe to tribe.
fn results(tribes: &[usize]) -> Results {
    let mut r = Results::default();
    for &t in tribes {
        for l in 0..LEVELS {
            let medal = [Medal::Gold, Medal::Silver, Medal::Bronze][if l == t % LEVELS { t % 3 } else { 0 }];
            r.store(t, l, 60 - l, medal);
        }
    }
    r
}

#[test]
fn the_talisman_is_awarded_as_in_the_original() {
    let Some(s) = Studio::new() else { return };
    for (tribe, others) in [(1, &[1][..]), (7, &[0, 2, 7, 11]), (4, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11])] {
        let r = results(others);
        let mut a = s.original(&r, tribe);
        let (mut theirs, mut ours) = (Vec::new(), Vec::new());
        a.call(l2_amiga::BASE + 0x16e0e);
        while !a.done && a.frames < 2000 {
            let p = a.frame().unwrap();
            // What was on screen before is not part of the scene.
            if theirs.is_empty() && p.colours == [0; 32] {
                continue;
            }
            a.click = a.notes.len() == others.len();
            add(&mut theirs, &canvas(p));
        }
        assert!(a.done);
        let (mut mine, mut cues, mut ticks) = (Award::load(&*s.src, &s.art, &r, tribe).unwrap(), Vec::new(), 0);
        while !mine.tick(&s.art, cues.len() == others.len(), &mut cues) {
            let c = mine.draw();
            if !ours.is_empty() || c.rgba().as_chunks::<4>().0.iter().any(|p| p[..3] != [0; 3]) {
                add(&mut ours, &c);
            }
            ticks += 1;
        }
        same(&format!("tribe {tribe}"), &theirs, &ours);
        let sounds: Vec<_> = a.notes.iter().map(|n| Cue::Effect(n.2 as i16)).collect();
        assert_eq!(cues, sounds);
        println!("tribe {tribe}: {} pictures, {} frames against {ticks}", ours.len(), a.frames);
    }
}

#[test]
fn the_ending_is_that_of_the_original() {
    let Some(s) = Studio::new() else { return };
    let mut r = Results::default();
    for t in 0..TRIBES {
        (0..LEVELS).for_each(|l| r.store(t, l, 30 + l, Medal::Gold));
    }
    assert!(whole(&r) && perfect(&r));
    let mut a = s.original(&r, 0);
    // The fade before it belongs to the map.
    a.hook(0xe342, Hook::Skip);
    a.click = true;
    a.call(l2_amiga::BASE + 0x1721c);
    let (mut theirs, mut ours) = (Vec::new(), Vec::new());
    while !a.done && a.frames < 5000 {
        let p = a.frame().unwrap();
        a.click = true;
        if p.ham {
            add(&mut theirs, &canvas(p));
        }
    }
    assert!(a.done);
    let (mut mine, mut cues, mut ticks) = (Ending::load(&*s.src, &s.art).unwrap(), Vec::new(), 0);
    add(&mut ours, &mine.draw());
    while !mine.tick(&s.art, true, &mut cues).unwrap() {
        add(&mut ours, &mine.draw());
        ticks += 1;
    }
    same("ending", &theirs, &ours);
    assert_eq!(cues, [Cue::Music(Some(Tune::End)), Cue::Music(None)]);
    assert_eq!(a.notes.iter().map(|n| n.1).collect::<Vec<_>>(), [0x15b2a, 0x15b96]);
    println!("ending: {} pictures, {} frames against {ticks}", ours.len(), a.frames);
}

/// The five planes of the menus' screen.
fn screen(a: &Amiga) -> Image {
    let d = a.bytes(0x6e048, 40_000);
    let mut out = Image::new(320, 200, 0);
    for (i, p) in out.px.iter_mut().enumerate() {
        *p = (0..5).fold(0, |v, k| v | (d[k * 8000 + i / 8] >> (7 - i % 8) & 1) << k);
    }
    out
}

/// `$e670`, `$e41c` and `$e48a` for every level: the same tiles at the same place.
#[test]
fn the_small_map_lies_where_the_original_puts_it() {
    let Some(s) = Studio::new() else { return };
    let prog = &s.art.prog;
    const TILES: u32 = 0xae8c8;
    let mut styles: Vec<Option<Arc<Assets>>> = vec![None; TRIBES];
    let mut a = s.original(&Results::default(), 0);
    // What the preview draws around the map.
    for routine in [0xe014, 0xdf76, 0x10826, 0x1a16] {
        a.hook(routine, Hook::Skip);
    }
    let mut wrong = Vec::new();
    for n in 0..124 {
        let level = Level::load(prog, n).unwrap();
        let assets = styles[level.style].get_or_insert_with(|| Arc::new(Assets::load(&*s.src, prog.clone(), level.style).unwrap())).clone();
        let sim = Sim::new(assets, Arc::new(level), 60);
        let size = (0..7).find(|i| prog.u16(0x1c248 + i * 4) as usize == sim.cols).unwrap();
        assert_eq!(prog.u16(0x1c24a + size * 4) as usize, sim.rows, "level {n}");
        a.poke_word(0x18a1a, size as u16);
        for (i, v) in [sim.level.min_scroll.0, sim.level.min_scroll.1, sim.level.max_scroll.0, sim.level.max_scroll.1].into_iter().enumerate() {
            a.poke_word(0x18a20 + i as u32 * 2, v as u16);
        }
        a.poke_word(VARS + 0x10c, sim.cols as u16);
        a.poke_word(VARS + 0x10e, sim.rows as u16);
        a.poke(VARS + 0x24c, &(l2_amiga::BASE + TILES).to_be_bytes());
        for i in 0..sim.cols * sim.rows {
            a.poke(0x18a30 + i as u32 * 4, &(sim.cells.get(i).unwrap_or(0) as u32).to_be_bytes());
        }
        let tiles: Vec<u8> = sim.a.style.tiles.iter().flatten().flat_map(|w| w.to_be_bytes()).collect();
        a.poke(TILES, &vec![0; 0x300 * 64]);
        a.poke(TILES, &tiles);
        a.poke(0x6e048, &[0; 40_000]);
        for routine in [0xe670, 0xe41c, 0xe48a] {
            a.run(routine).unwrap();
        }
        let mut ours = Image::new(320, 200, 0);
        menus::minimap(&sim, &mut ours);
        let theirs = screen(&a);
        let bad = theirs.px.iter().zip(&ours.px).filter(|(a, b)| a != b).count();
        if bad > 0 {
            wrong.push(format!("level {n}: {bad} pixels, map {}x{} from {:?} to {:?}", sim.cols, sim.rows, sim.level.min_scroll, sim.level.max_scroll));
        }
        assert!(theirs.px.iter().any(|v| *v != 0 && *v != 16), "level {n} has no map");
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Where gold allows losses, a silver medal's comment is counted from the top of the table and could leave
/// it at the bottom. It does not with the game's own levels, though it can reach the bronze ones.
#[test]
fn no_level_leaves_the_table_of_comments() {
    let Some(s) = Studio::new() else { return };
    for n in 0..120 {
        let loss = Level::load(&s.art.prog, n).unwrap().gold_loss;
        for lost in loss + 1..loss + 7 {
            let o = Outcome { total: 60, saved: 60 - lost as usize, gold_loss: loss, medal: Medal::Silver, complete: false };
            assert_eq!(menus::comment(&o) as i16, 14 - lost, "level {n}");
        }
    }
}
