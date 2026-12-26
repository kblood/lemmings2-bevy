//! What the player sees of each stage of the plan in `MECHANICS.md` section 13, in small scenes.
//! `original.rs` compares every detail with recordings of the original; these tests say what the
//! rules are and need no recordings, only the game's files.

use l2_data::{SKILLS, level::Level, program::Program, source::find_folder};
use l2_sim::{Assets, Button, Input, Medal, Mode, Sim, lem::Lem, medal, terrain::{SOLID, PLANE}};
use std::sync::{Arc, OnceLock};

const FLOOR: i16 = 150;

fn data() -> Option<&'static (Arc<Assets>, Arc<Level>)> {
    static DATA: OnceLock<Option<(Arc<Assets>, Arc<Level>)>> = OnceLock::new();
    DATA.get_or_init(|| {
        let src = find_folder()?;
        let prog = Arc::new(Program::load(&src).unwrap());
        // A style without the Classic exception for exploders.
        let level = Arc::new(Level::load(&prog, 60).unwrap());
        Some((Arc::new(Assets::load(&src, prog, level.style).unwrap()), level))
    })
    .as_ref()
}

fn empty_map() -> Option<Sim> {
    let (assets, level) = data()?;
    let mut s = Sim::new(assets.clone(), level.clone(), 60);
    s.clear_map();
    Some(s)
}

macro_rules! scene {
    () => {{
        let Some(s) = empty_map() else {
            eprintln!("skipped: no game files (set L2_DATA)");
            return;
        };
        s
    }};
}

fn run(s: &mut Sim, passes: usize) {
    for _ in 0..passes {
        s.pass(&Input::default());
    }
}

fn give(s: &mut Sim, id: usize, name: &str) -> bool {
    let skill = SKILLS.iter().position(|n| *n == name).unwrap() as u16;
    s.pass(&Input { give: Some((id, skill)), ..Default::default() });
    s.counts[0] == 98
}

fn ground(s: &Sim) -> u32 {
    s.planes.owned_slice(SOLID as u32, PLANE as u32).iter().map(|w| w.count_ones()).sum()
}

/// A lemming that walks right on level ground.
fn walker(s: &mut Sim) -> usize {
    s.fill(32, FLOOR as usize, 400, 40);
    s.put_lemming(120, FLOOR, 1, 0)
}

#[test]
fn stage_1_steps() {
    // Height of a step up, and whether the lemming takes it or turns round.
    for (up, takes) in [(1, true), (4, true), (5, false), (30, false)] {
        let mut s = scene!();
        let id = walker(&mut s);
        s.fill(140, FLOOR as usize - up, 200, up);
        run(&mut s, 40);
        let l = s.lems[id];
        assert_eq!((l.dir, l.y), if takes { (1, FLOOR - up as i16) } else { (-1, FLOOR) }, "step of {up}");
    }
}

#[test]
fn stage_1_falls() {
    // Lands, is stunned for a while, or dies.
    let mut seen = Vec::new();
    for height in [30, 64, 65, 99, 100, 130] {
        let mut s = scene!();
        s.fill(32, FLOOR as usize, 400, 40);
        // Leaving an edge takes him 3 pixels down before the state's first own step.
        let id = s.put_lemming(120, FLOOR - height + 3, 1, 0x40);
        let mut landed = None;
        for _ in 0..80 {
            run(&mut s, 1);
            let l = s.lems[id];
            if landed.is_none() && l.state != 0x40 {
                landed = Some(l.state);
            }
        }
        seen.push((height, landed == Some(0), !s.lems[id].gone()));
    }
    let expected = [(30, true, true), (64, true, true), (65, false, true), (99, false, true), (100, false, false), (130, false, false)];
    assert_eq!(seen, expected);
}

#[test]
fn stage_1_clock_and_release() {
    let Some((assets, level)) = data() else { return };
    let mut s = Sim::new(assets.clone(), level.clone(), 60);
    let start = s.minutes as i32 * 60 + s.seconds as i32;
    let first = (1..).find(|_| {
        run(&mut s, 1);
        !s.lems.is_empty()
    });
    assert_eq!(first, Some(45));
    run(&mut s, 125 - 45);
    // Ten seconds of 50 refreshes; the clock's own seconds have 51.
    assert_eq!(start - (s.minutes as i32 * 60 + s.seconds as i32), 10);
    s.no_clock = true;
    let now = s.seconds;
    run(&mut s, 50);
    assert_eq!(s.seconds, now);
}

#[test]
fn stage_2_classic_skills() {
    for name in ["Digger", "Miner", "Builder"] {
        let mut s = scene!();
        let id = walker(&mut s);
        let before = ground(&s);
        assert!(give(&mut s, id, name), "{name}");
        run(&mut s, 60);
        let (l, after) = (s.lems[id], ground(&s));
        if name == "Builder" {
            assert!(after > before && l.y < FLOOR, "{name} at {}", l.y);
        } else {
            assert!(after < before && l.y > FLOOR, "{name} at {}", l.y);
        }
    }
    // A floater survives any fall.
    let mut s = scene!();
    s.fill(32, 200, 400, 20);
    let id = s.put_lemming(120, 80, 1, 0x40);
    assert!(give(&mut s, id, "Floater"));
    run(&mut s, 200);
    assert!(!s.lems[id].gone() && s.lems[id].y == 200);
}

#[test]
fn stage_2_climber_and_blocker() {
    let mut s = scene!();
    let id = walker(&mut s);
    s.fill(160, FLOOR as usize - 60, 200, 60);
    assert!(give(&mut s, id, "Climber"));
    run(&mut s, 200);
    assert_eq!(s.lems[id].y, FLOOR - 60);

    // Only the Classic tribe's levels have a field round a blocker.
    let src = find_folder().unwrap();
    let prog = Arc::new(Program::load(&src).unwrap());
    let level = Arc::new(Level::load(&prog, 0).unwrap());
    let mut s = Sim::new(Arc::new(Assets::load(&src, prog, level.style).unwrap()), level, 60);
    s.clear_map();
    let id = walker(&mut s);
    let skill = SKILLS.iter().position(|n| *n == "Blocker").unwrap() as u16;
    s.pass(&Input { give: Some((id, skill)), ..Default::default() });
    assert_eq!(s.lems[id].state, 0x33);
    run(&mut s, 5);
    let at = s.lems[id].x;
    let other = s.put_lemming(at - 40, FLOOR, 1, 0);
    let mut path = Vec::new();
    for _ in 0..60 {
        run(&mut s, 1);
        path.push((s.lems[other].x, s.lems[other].dir));
    }
    assert!(s.lems[id].x == at && path.iter().all(|p| p.0 < at) && path.iter().any(|p| p.1 == -1), "{at}: {path:?}");
}

#[test]
fn stage_2_medals() {
    assert_eq!(medal(60, 60, 0), Medal::Gold);
    assert_eq!(medal(60, 59, 0), Medal::Silver);
    assert_eq!(medal(60, 59, 1), Medal::Gold);
    assert_eq!(medal(60, 30, 0), Medal::Silver);
    assert_eq!(medal(60, 29, 0), Medal::Bronze);
    assert_eq!(medal(1, 1, 0), Medal::Gold);
    assert_eq!(medal(60, 0, 60), Medal::None);
}

#[test]
fn stage_2_same_input_gives_the_same_game() {
    let Some((assets, level)) = data() else { return };
    let play = || {
        let mut s = Sim::new(assets.clone(), level.clone(), 60);
        for i in 0..1500i16 {
            let mouse = (i * 7 % 320, i * 5 % 160);
            let key = (i % 97 == 0).then_some(Button::Turn(1));
            s.pass(&Input { mouse, left: i % 3 == 0, key, ..Default::default() });
        }
        (s.lems.clone(), s.planes.clone(), s.saved)
    };
    assert!(play() == play());
}

#[test]
fn stage_3_blast_and_projectiles() {
    let mut s = scene!();
    let id = walker(&mut s);
    let before = ground(&s);
    assert!(give(&mut s, id, "Exploder"));
    run(&mut s, 120);
    assert!(s.lems[id].gone() && ground(&s) < before);

    // What is thrown or shot leaves its mark on a wall.
    for name in ["Bazooker", "Mortar", "Thrower"] {
        let mut s = scene!();
        let id = walker(&mut s);
        s.fill(230, 40, 100, 110);
        let before = ground(&s);
        assert!(give(&mut s, id, name), "{name}");
        run(&mut s, 120);
        assert!(ground(&s) != before, "{name}");
        assert!(!s.lems[id].gone(), "{name}");
    }
}

#[test]
fn stage_4_exits_and_traps_are_objects_of_the_level() {
    let Some(src) = find_folder() else { return };
    let prog = Arc::new(Program::load(&src).unwrap());
    // Left alone, some tribe's first level still sees lemmings saved or lost to its objects.
    let mut ends = [0; 2];
    for style in 0..12 {
        let assets = Arc::new(Assets::load(&src, prog.clone(), style).unwrap());
        let level = Arc::new(Level::load(&prog, style * 10).unwrap());
        let mut s = Sim::new(assets, level, 60);
        while !s.over {
            run(&mut s, 1);
        }
        assert!(s.saved <= 60);
        ends[0] += s.saved;
        ends[1] += s.lems.iter().filter(|l| l.gone()).count();
    }
    assert!(ends[1] > ends[0], "{ends:?}");
}

#[test]
fn stage_5_fan_and_pouring() {
    let fly = |blow: bool| {
        let mut s = empty_map().unwrap();
        let id = walker(&mut s);
        assert!(give(&mut s, id, "Ballooner"));
        run(&mut s, 20);
        if blow {
            s.pass(&Input { key: Some(Button::Fan), ..Default::default() });
            assert_eq!(s.mode, Mode::Fan);
        }
        for _ in 0..25 {
            let l: Lem = s.lems[id];
            let mouse = (l.x - s.scroll.0 - 16 - 24, l.y - s.scroll.1 - 16);
            s.pass(&Input { mouse, left: blow, ..Default::default() });
        }
        s.lems[id].x
    };
    if data().is_none() {
        return;
    }
    assert!(fly(true) > fly(false) + 5);

    for name in ["Sand Pourer", "Glue Pourer", "Filler"] {
        let mut s = scene!();
        let id = walker(&mut s);
        // Glue slides over level ground until something stops it.
        s.fill(160, FLOOR as usize - 30, 50, 30);
        let before = ground(&s);
        assert!(give(&mut s, id, name), "{name}");
        run(&mut s, 80);
        assert!(ground(&s) > before, "{name}");
    }
}

#[test]
fn stage_6_walls_and_wide_tools() {
    // Up a wall that turns everyone else round.
    for name in ["Magno Boots", "Rock Climber"] {
        let mut s = scene!();
        let id = walker(&mut s);
        s.fill(180, FLOOR as usize - 70, 100, 70);
        assert!(give(&mut s, id, name), "{name}");
        let mut top = FLOOR;
        for _ in 0..500 {
            run(&mut s, 1);
            top = top.min(s.lems[id].y);
        }
        assert!(top <= FLOOR - 60, "{name} got to {top}");
    }
    for (name, digs) in [("Scooper", true), ("Stomper", true), ("Stacker", false), ("Platformer", false)] {
        let mut s = scene!();
        let id = walker(&mut s);
        let before = ground(&s);
        assert!(give(&mut s, id, name), "{name}");
        run(&mut s, 60);
        assert_eq!(ground(&s) < before, digs, "{name}");
        assert_ne!(ground(&s), before, "{name}");
    }
}

/// The first Classic level played to its end. The plan (pass, lemming, skill slot) was found by
/// `examples/solve.rs`; it is not a pretty one.
#[test]
fn stage_2_a_classic_level_can_be_won() {
    const PLAN: [(usize, usize, usize); 26] = [
        (62, 2, 6), (226, 0, 0), (417, 0, 5), (509, 1, 0), (607, 3, 0), (693, 3, 6), (712, 2, 0), (732, 2, 1),
        (775, 2, 5), (786, 2, 0), (891, 2, 5), (899, 2, 5), (1018, 5, 4), (1116, 0, 0), (1248, 5, 0), (1253, 2, 6),
        (1280, 2, 6), (1350, 2, 4), (1368, 2, 4), (1609, 2, 4), (1615, 2, 4), (1670, 4, 1), (1725, 4, 0),
        (1745, 2, 5), (1775, 2, 3), (1829, 3, 1),
    ];
    let Some(src) = find_folder() else { return };
    let prog = Arc::new(Program::load(&src).unwrap());
    let level = Arc::new(Level::load(&prog, 0).unwrap());
    let gold_loss = level.gold_loss;
    let mut s = Sim::new(Arc::new(Assets::load(&src, prog, level.style).unwrap()), level, 60);
    let mut pass = 0;
    while !s.over {
        for &(_, id, slot) in PLAN.iter().filter(|p| p.0 == pass) {
            s.assign(id, slot);
        }
        s.pass(&Input::default());
        pass += 1;
        assert!(pass < 10_000, "the level never ends");
    }
    assert!(s.saved >= 6, "{} saved", s.saved);
    assert_eq!(medal(60, s.saved, gold_loss), Medal::Bronze);
}
