//! The demo, through the same calls as the window makes. Skipped without the game's files.

use l2_app::{
    demo,
    front::{Cue, Front, Key, Pad, Place, Tune},
    save::{Forgetful, Results, Store},
};
use l2_data::{program::Program, source::find_folder};
use l2_sim::{Button, Medal, Mode, PANEL, Sim, state_hash};
use std::sync::{Arc, Mutex, atomic::{AtomicUsize, Ordering}};

/// The solver itself, whose `--tjek` the demo has to agree with.
#[allow(dead_code)]
#[path = "../../l2-sim/examples/spil-loes.rs"]
mod spil_loes;

/// Notes everything that is kept.
#[derive(Clone, Default)]
struct Notes(Arc<Mutex<Vec<String>>>);

impl Store for Notes {
    fn get(&self, _: &str) -> Option<String> {
        None
    }
    fn put(&mut self, name: &str, _: &str) -> Result<(), String> {
        self.0.lock().unwrap().push(name.into());
        Ok(())
    }
}

fn front(store: impl Store + 'static) -> Option<Front> {
    let Some(src) = find_folder() else {
        eprintln!("skipped: no game files (set L2_DATA)");
        return None;
    };
    let prog = Arc::new(Program::load(&src).unwrap());
    Some(Front::new(Arc::new(src), prog, Box::new(store)).unwrap())
}

fn idle() -> Pad {
    Pad { mouse: (160, 100), ..Default::default() }
}

fn key(k: Key) -> Pad {
    Pad { keys: vec![k], ..idle() }
}

fn wait(f: &mut Front, ticks: usize) {
    (0..ticks).for_each(|_| f.tick(&idle()));
}

fn levels() -> Vec<usize> {
    (0..120).filter(|n| demo::plan(*n).is_some()).collect()
}

/// A player who does everything that does not end the demo.
fn fidget(tick: usize) -> Pad {
    let mut pad = Pad { mouse: ((tick * 7 % 320) as i16, (tick * 3 % 200) as i16), ..Default::default() };
    pad.right = tick % 97 == 0;
    pad.scroll = ((tick / 50 % 3) as i16 - 1, (tick / 70 % 3) as i16 - 1);
    pad.keys.extend(match tick % 400 {
        100 | 130 => Some(Key::Level(Button::Pause)),
        200 | 320 => Some(Key::Level(Button::Fast)),
        330 => Some(Key::LockScroll),
        340 => Some(Key::Level(Button::Nuke)),
        350 => Some(Key::Level(Button::Fan)),
        360 => Some(Key::Level(Button::Skill(3))),
        370 => Some(Key::Music),
        _ => None,
    });
    pad
}

/// Plays a level's demo to its end: passes, given skills, saved lemmings and the state of all of them.
fn watch(f: &mut Front, n: usize, pad: impl Fn(usize) -> Pad, mut each: impl FnMut(&demo::Demo)) -> (usize, usize, usize, u32) {
    f.play_demo(Some(n));
    let mut seen = (0, 0, 0, 0);
    for tick in 0..60_000 {
        let Some(d) = f.demo() else { return seen };
        assert_eq!((d.level, d.sim().total), (n, 60));
        if d.progress().0 != seen.0 {
            seen = (d.progress().0, d.progress().1, d.sim().saved, state_hash(d.sim()));
        }
        each(d);
        f.tick(&pad(tick));
    }
    panic!("the demo of level {} does not end", n + 1);
}

/// Every solution, left alone and with a player who scrolls, pauses and hurries, against `spil-loes`.
#[test]
fn every_demo_plays_as_the_solver_says() {
    let Some(src) = find_folder() else {
        eprintln!("skipped: no game files (set L2_DATA)");
        return;
    };
    let prog = Arc::new(Program::load(&src).unwrap());
    let (all, turn) = (levels(), AtomicUsize::new(0));
    let away = Mutex::new(Vec::new());
    let wrong = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                let notes = Notes::default();
                let mut f = front(notes.clone()).unwrap();
                while let Some(&n) = all.get(turn.fetch_add(1, Ordering::Relaxed)) {
                    let text = std::fs::read_to_string(format!("{}/../../demo/{}.plan", env!("CARGO_MANIFEST_DIR"), n + 1)).unwrap();
                    let steps = demo::plan(n).unwrap().steps;
                    let mut before = 0;
                    let calm = watch(&mut f, n, |_| idle(), |d| {
                        // A skill was given just now: its lemming is in view, under the pointer.
                        let given = d.progress().1;
                        if given > before && given <= steps.len() {
                            before = given;
                            let (l, v) = (&d.shown().lems[steps[given - 1].lemming], d.shown().scroll);
                            let (x, y) = (l.x - 16 - v.0, l.y - 21 - v.1);
                            if !(0..320).contains(&x) || !(-10..PANEL).contains(&y) {
                                away.lock().unwrap().push((n + 1, given, x, y));
                            }
                        }
                    });
                    let busy = watch(&mut f, n, fidget, |_| {});

                    let start = spil_loes::load(&prog, &src, n + 1, 60);
                    let plan = spil_loes::parse(&text);
                    let check = |passes| -> (usize, usize, usize, u32) {
                        let mut sim: Sim = start.clone();
                        let (saved, given, _, end) = spil_loes::follow(&mut sim, &plan, passes, false);
                        (end, given, saved, state_hash(&sim))
                    };
                    let (.., whole, _) = check(9000);
                    let told = format!("# bane {}: {whole}/60 reddet", n + 1);
                    if calm != check(calm.0) || busy != check(busy.0) || calm.2 != whole || whole == 0 || !text.starts_with(&told) {
                        wrong.lock().unwrap().push(format!("level {}: {calm:?} {busy:?} {:?} {whole}", n + 1, check(calm.0)));
                    }
                }
                assert_eq!(notes.0.lock().unwrap().len(), 0);
                assert_eq!(f.results, Results::default());
            });
        }
    });
    let (wrong, away) = (wrong.into_inner().unwrap(), away.into_inner().unwrap());
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(away.is_empty(), "lemmings out of view: {away:?}");
}

#[test]
fn the_key_on_a_preview_shows_that_level_and_comes_back() {
    let notes = Notes::default();
    let Some(mut f) = front(notes.clone()) else { return };
    // The first level of a tribe with a solution for its second level.
    let n = levels().into_iter().find(|n| n % 10 == 1).unwrap();
    f.results.store(n / 10, 0, 23, Medal::Bronze);
    let results = f.results.clone();
    f.jump(n).unwrap();
    wait(&mut f, 50);
    f.tick(&key(Key::Demo));
    wait(&mut f, 50);
    assert_eq!(f.place(), Place::Level, "no demo in a level");
    f.sim_mut().unwrap().saved = 0;
    f.tick(&key(Key::Leave));
    wait(&mut f, 150);
    f.tick(&Pad { mouse: (0x60, 0xa0), left: true, ..Default::default() });
    wait(&mut f, 80);
    assert_eq!(f.place(), Place::Preview);
    let click = Pad { left: true, ..idle() };
    for stop in [key(Key::Escape), key(Key::Leave), click.clone()] {
        f.tick(&key(Key::Demo));
        wait(&mut f, 300);
        assert_eq!((f.place(), f.demo().unwrap().level, f.demo().unwrap().sim().total), (Place::Demo, n, 60));
        f.tick(&stop);
        wait(&mut f, 60);
        assert_eq!(f.place(), Place::Preview);
        assert_eq!(f.sim().unwrap().total, 23);
    }
    // To its own end.
    f.tick(&key(Key::Demo));
    wait(&mut f, 50);
    f.tick(&key(Key::Level(Button::Fast)));
    (0..20_000).take_while(|_| { f.tick(&idle()); f.place() == Place::Demo }).count();
    wait(&mut f, 50);
    assert_eq!(f.place(), Place::Preview);
    assert_eq!(f.results, results);
    assert!(notes.0.lock().unwrap().is_empty());
    // And the level can be played as before.
    f.tick(&click);
    wait(&mut f, 80);
    assert_eq!((f.place(), f.sim().unwrap().total), (Place::Level, 23));
}

#[test]
fn the_key_on_the_main_menu_shows_all_until_stopped() {
    let notes = Notes::default();
    let Some(mut f) = front(notes.clone()) else { return };
    wait(&mut f, 50);
    f.tick(&key(Key::Demo));
    wait(&mut f, 50);
    f.cues.clear();
    let (all, mut seen) = (levels(), Vec::new());
    for _ in 0..3 {
        let n = f.demo().unwrap().level;
        seen.push(n);
        f.tick(&key(Key::Level(Button::Fast)));
        for _ in 0..20_000 {
            f.tick(&idle());
            if f.demo().unwrap().level != n {
                break;
            }
        }
    }
    assert_eq!(seen, all[..3]);
    assert!(f.cues.contains(&Cue::Music(Some(Tune::Tribe(all[0] / 10)))));
    f.tick(&key(Key::Escape));
    wait(&mut f, 60);
    assert_eq!(f.place(), Place::Main);
    assert_eq!(f.cues.last(), Some(&Cue::Music(None)));
    assert!(notes.0.lock().unwrap().is_empty() && f.results == Results::default());
    // "Play" still leads to the first level of the tribe it was before.
    f.tick(&Pad { mouse: (150, 150), left: true, ..Default::default() });
    wait(&mut f, 80);
    assert_eq!((f.place(), f.sim().unwrap().a.index), (Place::Preview, 1));
}

#[test]
fn pause_stops_it_and_the_arrows_scroll() {
    let Some(mut f) = front(Forgetful::default()) else { return };
    let wide = |f: &Front| f.demo().unwrap().sim().level.max_scroll.0 > f.demo().unwrap().sim().level.min_scroll.0 + 64;
    for n in levels() {
        f.play_demo(Some(n));
        if wide(&f) {
            break;
        }
    }
    wait(&mut f, 300);
    f.tick(&key(Key::Level(Button::Pause)));
    let (pass, view) = (f.demo().unwrap().progress().0, f.demo().unwrap().shown().scroll);
    let way = if view.0 > f.demo().unwrap().sim().level.min_scroll.0 { -1 } else { 1 };
    (0..8).for_each(|_| f.tick(&Pad { scroll: (way, 0), ..idle() }));
    let d = f.demo().unwrap();
    assert_eq!((d.progress().0, d.shown().mode), (pass, Mode::Paused));
    assert_eq!(d.shown().scroll.0, view.0 + way * 32);
    f.tick(&key(Key::Level(Button::Pause)));
    wait(&mut f, 40);
    assert!(f.demo().unwrap().progress().0 >= pass + 9);
}

#[test]
fn pause_holds_a_demo_that_has_reached_its_end() {
    let Some(mut f) = front(Forgetful::default()) else { return };
    let n = levels().into_iter().min_by_key(|n| demo::plan(*n).unwrap().end).unwrap();
    let end = demo::plan(n).unwrap().end.unwrap();
    f.play_demo(Some(n));
    let at = |f: &Front| f.demo().expect("still the demo").progress().0;
    while at(&f) < end {
        f.tick(&idle());
    }
    // In the middle of the fade.
    wait(&mut f, 20);
    f.tick(&key(Key::Level(Button::Pause)));
    let pass = at(&f);
    wait(&mut f, 1000);
    assert_eq!(at(&f), pass);
    // It goes on from there, and a click ends it while it is held.
    f.tick(&key(Key::Level(Button::Pause)));
    wait(&mut f, 12);
    assert!(at(&f) > pass);
    f.tick(&key(Key::Level(Button::Pause)));
    wait(&mut f, 100);
    f.tick(&Pad { left: true, ..idle() });
    wait(&mut f, 60);
    assert!(f.demo().is_none());
}

#[test]
fn a_demo_from_outside_opens_nothing_and_a_missing_one_is_said() {
    let Some(mut f) = front(Forgetful::default()) else { return };
    let (closed, open) = (levels().into_iter().find(|n| n % 10 == 9).unwrap(), levels()[0] / 10 * 10);
    for (n, back) in [(closed, Place::Main), (open, Place::Preview)] {
        if demo::plan(n).is_none() {
            continue;
        }
        f.play_demo(Some(n));
        wait(&mut f, 100);
        f.tick(&key(Key::Escape));
        wait(&mut f, 60);
        assert_eq!(f.place(), back);
    }
    let Some(none) = (0..120).find(|n| demo::plan(*n).is_none()) else { return };
    let mut f = front(Forgetful::default()).unwrap();
    wait(&mut f, 50);
    let plain = f.canvas.rgba();
    f.play_demo(Some(none));
    wait(&mut f, 50);
    assert!(f.place() == Place::Main && f.canvas.rgba() != plain);
    wait(&mut f, 300);
    assert!(f.canvas.rgba() == plain);
}
