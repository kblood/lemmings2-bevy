//! Stage 8: the screens, driven like a player would, without a window. Skipped without the game's files.

use l2_app::{
    audio::Sounds,
    front::{Cue, Front, Key, Pad, Place, Tune},
    save::{Forgetful, Results},
};
use l2_data::{program::Program, source::{Source, find_folder}};
use l2_sim::{Button, Medal};
use std::sync::Arc;

struct Player {
    front: Front,
    cues: Vec<Cue>,
}

impl Player {
    fn new() -> Option<Player> {
        let Some(src) = find_folder() else {
            eprintln!("skipped: no game files (set L2_DATA)");
            return None;
        };
        let prog = Arc::new(Program::load(&src).unwrap());
        let front = Front::new(Arc::new(src), prog, Box::new(Forgetful::default())).unwrap();
        let mut p = Player { front, cues: Vec::new() };
        p.wait(50);
        Some(p)
    }

    fn tick(&mut self, pad: Pad) {
        self.front.tick(&pad);
        self.cues.append(&mut self.front.cues);
    }

    fn wait(&mut self, ticks: usize) {
        for _ in 0..ticks {
            self.tick(Pad { mouse: (160, 100), ..Default::default() });
        }
    }

    fn click(&mut self, x: i16, y: i16) {
        self.tick(Pad { mouse: (x, y), left: true, ..Default::default() });
        self.wait(80);
    }

    fn key(&mut self, k: Key) {
        self.tick(Pad { mouse: (160, 100), keys: vec![k], ..Default::default() });
    }

    /// Ends the level with a number of saved lemmings.
    fn end_with(&mut self, saved: usize) {
        self.front.sim_mut().unwrap().saved = saved;
        self.key(Key::Leave);
        self.wait(150);
        assert_eq!(self.front.place(), Place::Result);
    }
}

#[test]
fn a_campaign_from_menu_to_the_second_level() {
    let Some(mut p) = Player::new() else { return };
    assert_eq!(p.front.place(), Place::Main);
    assert_eq!(p.cues, [Cue::Music(Some(Tune::Main))]);
    p.click(30, 150);
    assert_eq!(p.front.place(), Place::Map);
    p.click(300, 97);
    assert_eq!(p.front.place(), Place::Preview);
    let tribe = p.front.sim().unwrap().a.index;
    // The next level is still closed.
    p.click(0x120, 0x80);
    assert_eq!(p.front.place(), Place::Preview);
    p.cues.clear();
    p.click(20, 100);
    assert_eq!(p.front.place(), Place::Level);
    assert!(p.cues.contains(&Cue::Music(None)));
    p.wait(200);
    assert!(p.cues.contains(&Cue::Music(Some(Tune::Tribe(tribe)))) && p.cues.contains(&Cue::Effect(8)));
    let total = p.front.sim().unwrap().total;
    assert_eq!(total, 60);

    p.end_with(31);
    assert_eq!(p.front.results.levels[tribe][0], (31, Medal::Silver));
    p.click(0x40, 0xa0);
    assert_eq!(p.front.place(), Place::Preview);
    p.click(20, 100);
    assert_eq!(p.front.sim().unwrap().total, 31);

    // Nobody saved: nothing is stored, and the left button plays the level again.
    p.end_with(0);
    assert_eq!(p.front.results.done(tribe), 1);
    p.click(0x60, 0xa0);
    assert_eq!(p.front.place(), Place::Preview);
    p.key(Key::Escape);
    p.wait(80);
    assert_eq!(p.front.place(), Place::Main);
}

#[test]
fn saving_loading_and_the_corners() {
    let Some(mut p) = Player::new() else { return };
    p.front.results.store(2, 0, 50, Medal::Silver);
    p.click(280, 185);
    p.front.results = Results::default();
    p.click(280, 150);
    assert_eq!(p.front.results.levels[2][0], (50, Medal::Silver));
    assert!(p.front.error.is_none());

    p.cues.clear();
    for (x, y) in [(0, 0), (319, 0), (319, 201), (0, 201)] {
        assert!(!p.front.results.all_open);
        p.click(x, y);
    }
    assert!(p.front.results.all_open && p.cues.contains(&Cue::Effect(12)));
}

#[test]
fn nothing_to_load_is_said_not_ignored() {
    let Some(mut p) = Player::new() else { return };
    p.click(280, 150);
    assert!(p.front.error.is_some());
    p.click(5, 100);
    assert!(p.front.error.is_none());
}

#[test]
fn practice_with_chosen_skills() {
    let Some(mut p) = Player::new() else { return };
    p.click(150, 185);
    assert_eq!(p.front.place(), Place::Practice);
    for i in 0..8 {
        p.click(i * 32 + 5, 30);
    }
    p.click(100, 180);
    let sim = p.front.sim().unwrap();
    assert_eq!((sim.skills, sim.counts), ([11, 12, 13, 14, 15, 16, 17, 18], [99; 8]));
    let clock = (sim.minutes, sim.seconds);
    p.wait(300);
    let sim = p.front.sim().unwrap();
    assert_eq!((sim.minutes, sim.seconds), clock);
    p.key(Key::Leave);
    p.wait(150);
    assert_eq!(p.front.place(), Place::Main);
}

#[test]
fn keys_and_short_clicks_reach_the_level() {
    let Some(mut p) = Player::new() else { return };
    p.front.jump(0).unwrap();
    p.wait(100);
    // One tick long, between two passes; the nuke needs two of them.
    for _ in 0..2 {
        p.tick(Pad { mouse: (300, 165), left: true, ..Default::default() });
        p.tick(Pad { mouse: (300, 165), ..Default::default() });
    }
    p.wait(16);
    let nuked = p.front.sim().unwrap().nuke;
    // It takes only with a lemming on the map.
    assert_eq!(nuked, false);
    p.wait(120);
    for _ in 0..2 {
        p.tick(Pad { mouse: (300, 165), left: true, ..Default::default() });
        p.tick(Pad { mouse: (300, 165), ..Default::default() });
    }
    p.wait(16);
    assert!(p.front.sim().unwrap().nuke);

    p.key(Key::Escape);
    p.wait(70);
    let sim = p.front.sim().unwrap();
    assert!(!sim.nuke && sim.frame_no < 10, "the level has started again: {}", sim.frame_no);
    p.key(Key::Level(Button::Pause));
    p.wait(8);
    let frame = p.front.sim().unwrap().frame_no;
    p.wait(40);
    assert_eq!(p.front.sim().unwrap().frame_no, frame);
}

#[test]
fn every_level_can_be_drawn() {
    let Some(mut p) = Player::new() else { return };
    for i in 0..124 {
        p.front.jump(i).unwrap();
        p.wait(60);
        let c = &p.front.canvas;
        let mut seen = [false; 256];
        c.px.px.iter().for_each(|v| seen[*v as usize] = true);
        assert!(seen.iter().filter(|s| **s).count() > 8, "level {i} looks empty");
        assert!(c.rgba().chunks_exact(4).any(|p| p[..3] != [0, 0, 0]), "level {i} is black");
    }
}

#[test]
fn every_cue_can_be_played() {
    let Some(src) = find_folder() else { return };
    let src: Arc<dyn Source> = Arc::new(src);
    let prog = Program::load(&*src).unwrap();
    let mut s = Sounds::load(src, &prog).unwrap();
    for t in std::iter::once(Tune::Main).chain((0..12).map(Tune::Tribe)) {
        s.cue(Cue::Music(Some(t))).unwrap();
        s.cue(Cue::Effect(8)).unwrap();
        let mut m = s.mixer.lock().unwrap();
        assert!((0..40_000).any(|_| m.next_frame()[0].abs() > 0.01), "{t:?}");
    }
    s.cue(Cue::Music(None)).unwrap();
    s.cue(Cue::Effect(-1)).unwrap();
}
