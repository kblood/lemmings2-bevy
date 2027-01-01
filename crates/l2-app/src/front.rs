//! The game from the main menu to the medal: which screen is shown and what the player's input does.

use crate::{
    art::Art,
    canvas::{Canvas, Fade},
    demo::{self, Demo},
    level_view,
    menus::{self, Map, Outcome, Practice},
    save::{LEVELS, Results, Store},
    scenes::{self, Award, Ending},
};
use l2_amiga::Amiga;
use l2_data::{Result, gfx::TribeCard, level::Level, program::Program, source::Source};
use l2_sim::{Assets, Button, Input, Medal, PANEL, PER_PASS, Sim};
use std::{collections::VecDeque, sync::Arc};

/// Calls of [`Front::tick`] per second.
pub const TICKS: u32 = l2_sim::REFRESHES as u32;

const FX_CLICK: i16 = 0x34;
const FX_CHEAT: i16 = 12;
/// The talisman is whole.
const FX_WHOLE: i16 = 0x39;
/// Bronze; silver and gold follow.
const FX_MEDAL: i16 = 0x36;
/// Levels 120-123 are for practice.
const PRACTICE: usize = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Level(Button),
    /// Restarts a level; elsewhere back to the main menu.
    Escape,
    /// Gives up a level. An addition: the original has no way out but the nuke.
    Leave,
    Music,
    /// Stops scrolling up and down.
    LockScroll,
    /// Shows how levels are solved. An addition.
    Demo,
}

const NO_DEMO: &str = "No demo of this level";
/// Ticks that a short notice stays.
const NOTICE: u16 = 150;

/// Steps of the map with the whole talisman before the ending.
const WHOLE: u16 = 0x96;

/// The player's input in one tick.
#[derive(Clone, Debug, Default)]
pub struct Pad {
    /// On the 320x200 screen; may lie outside.
    pub mouse: (i16, i16),
    pub left: bool,
    pub right: bool,
    /// Cursor keys, an addition to scrolling with the pointer.
    pub scroll: (i16, i16),
    pub keys: Vec<Key>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tune {
    Main,
    Tribe(usize),
    /// Under the ending.
    End,
}

/// A sound to start now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Effect(i16),
    Music(Option<Tune>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Intro,
    Logo,
    Main,
    Map,
    Preview,
    Level,
    Result,
    Practice,
    Award,
    Ending,
    Brave,
    Demo,
}

/// What comes after a demo.
#[derive(Clone, Copy, Debug, PartialEq)]
enum After {
    /// The preview of its level, where it began.
    Preview,
    Main,
    /// The next level, until the player stops it; then the main menu.
    Next,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Goal {
    Logo,
    Main,
    /// `true` when it comes after an award, and may lead on to the ending.
    Map(bool),
    Award,
    Ending,
    Brave,
    Preview(usize, usize),
    Level,
    Result,
    Practice,
    PracticeLevel(usize),
    /// Level 0-119.
    Demo(usize, After),
}

struct Run {
    sim: Sim,
    /// Copy of the start, for replaying.
    first: Sim,
    practice: bool,
    tick: i16,
    /// Changes of the left button that no pass has seen yet, and where they happened, so that quick
    /// clicks are neither lost nor moved.
    clicks: VecDeque<(bool, (i16, i16))>,
    left: bool,
    centre: bool,
    keys: VecDeque<Button>,
    lock: bool,
    /// Place in the fan pointer's table of movements (`$722`).
    fan: usize,
    /// Fade at the end, and whether the level then starts again.
    end: Option<(u16, bool)>,
    begun: u16,
}

enum Screen {
    Intro(Box<Amiga>),
    /// The picture and its ticks.
    Logo(Canvas, u16),
    Main,
    /// The number of steps that a whole talisman is shown before the ending; 0 for the usual map.
    Map(Map, u16),
    Award(Box<Award>),
    Ending(Box<Ending>),
    Brave,
    Preview,
    Level,
    Result(Outcome),
    Practice(Practice),
    Demo(Box<Demo>, After),
}

pub struct Front {
    src: Arc<dyn Source>,
    pub art: Art,
    store: Box<dyn Store>,
    pub results: Results,
    assets: Vec<Option<Arc<Assets>>>,
    card: Option<(usize, TribeCard)>,
    screen: Screen,
    run: Option<Run>,
    /// Tribe and level in play.
    tribe: usize,
    level: usize,
    /// Steps of the fade in, or out towards a goal.
    fade: u16,
    goal: Option<Goal>,
    ticks: u32,
    was_left: bool,
    corners: u8,
    tune: Option<Tune>,
    muted: bool,
    pub cues: Vec<Cue>,
    /// Sound of the intro since the last tick, at the rate it was started with.
    pub film: Vec<[f32; 2]>,
    pub canvas: Canvas,
    /// The last thing that went wrong, shown until the next click.
    pub error: Option<String>,
    /// A line over the menus, and its ticks.
    notice: Option<(&'static str, u16)>,
}

impl Front {
    pub fn new(src: Arc<dyn Source>, prog: Arc<Program>, store: Box<dyn Store>) -> Result<Front> {
        let results = store.get("progress").and_then(|t| Results::from_text(&t)).unwrap_or_default();
        let mut f = Front {
            art: Art::load(&*src, prog)?,
            src,
            store,
            results,
            assets: vec![None; crate::save::TRIBES],
            card: None,
            screen: Screen::Main,
            run: None,
            tribe: 1,
            level: 0,
            fade: 0,
            goal: None,
            ticks: 0,
            was_left: false,
            corners: 0,
            tune: None,
            muted: false,
            cues: Vec::new(),
            film: Vec::new(),
            canvas: Canvas::default(),
            error: None,
            notice: None,
        };
        f.play(Some(Tune::Main));
        Ok(f)
    }

    /// Begins with the intro instead of the main menu; the menu comes after it. `rate` is that of
    /// [`Front::film`].
    pub fn play_intro(&mut self, rate: u32) -> std::result::Result<(), String> {
        self.screen = Screen::Intro(Box::new(Amiga::intro(self.src.clone(), rate)?));
        self.play(None);
        Ok(())
    }

    pub fn place(&self) -> Place {
        match self.screen {
            Screen::Intro(_) => Place::Intro,
            Screen::Logo(..) => Place::Logo,
            Screen::Award(_) => Place::Award,
            Screen::Ending(_) => Place::Ending,
            Screen::Brave => Place::Brave,
            Screen::Main => Place::Main,
            Screen::Map(..) => Place::Map,
            Screen::Preview => Place::Preview,
            Screen::Level => Place::Level,
            Screen::Result(_) => Place::Result,
            Screen::Practice(_) => Place::Practice,
            Screen::Demo(..) => Place::Demo,
        }
    }

    pub fn sim(&self) -> Option<&Sim> {
        self.run.as_ref().map(|r| &r.sim)
    }

    /// The demo that is playing.
    pub fn demo(&self) -> Option<&Demo> {
        if let Screen::Demo(d, _) = &self.screen { Some(d) } else { None }
    }

    /// Goes straight to the demo of a level (0-119), or of all. A single one ends in the level's preview, if
    /// the player may play it: a demo opens nothing.
    pub fn play_demo(&mut self, level: Option<usize>) {
        let goal = match level {
            Some(n) if demo::plan(n).is_some() => {
                let open = self.results.open(n / LEVELS, n % LEVELS);
                Some(Goal::Demo(n, if open { After::Preview } else { After::Main }))
            }
            Some(_) => None,
            None => demo::next(None).map(|n| Goal::Demo(n, After::Next)),
        };
        match goal {
            Some(goal) => {
                self.play(None);
                self.enter(goal);
            }
            // Twice as long, for the window has only just opened.
            None => self.notice = Some((NO_DEMO, NOTICE * 2)),
        }
    }

    /// The key for demos: on a preview that level's, on the main menu all.
    fn ask_demo(&mut self) -> Option<Goal> {
        let goal = match self.screen {
            Screen::Main => demo::next(None).map(|n| Goal::Demo(n, After::Next)),
            Screen::Preview => {
                let n = self.tribe * LEVELS + self.level;
                demo::plan(n).map(|_| Goal::Demo(n, After::Preview))
            }
            _ => return None,
        };
        if goal.is_none() {
            self.notice = Some((NO_DEMO, NOTICE));
        }
        goal
    }

    /// The level of a demo. It touches nothing of the player's game.
    fn open_demo(&mut self, n: usize) -> Result<Demo> {
        let plan = demo::plan(n).ok_or_else(|| l2_data::Error(NO_DEMO.into()))?;
        let level = Level::load(&self.art.prog, n)?;
        let assets = self.assets(level.style)?;
        Ok(Demo::new(n, Sim::new(assets, Arc::new(level), demo::TOTAL), plan))
    }

    /// For tests and screenshots: the level on screen may be changed from outside.
    pub fn sim_mut(&mut self) -> Option<&mut Sim> {
        self.run.as_mut().map(|r| &mut r.sim)
    }

    /// Goes straight to a level (0-119, or 120-123 for practice).
    pub fn jump(&mut self, index: usize) -> Result<()> {
        if index < PRACTICE {
            self.open(index / LEVELS, index % LEVELS)?;
        } else {
            self.open_practice(index - PRACTICE, [1, 2, 3, 4, 5, 6, 7, 8])?;
        }
        self.enter(Goal::Level);
        Ok(())
    }

    fn play(&mut self, t: Option<Tune>) {
        if self.tune != t {
            self.tune = t;
            if !self.muted {
                self.cues.push(Cue::Music(t));
            }
        }
    }

    fn assets(&mut self, style: usize) -> Result<Arc<Assets>> {
        let slot = self.assets.get_mut(style).ok_or_else(|| l2_data::Error(format!("no tribe {style}")))?;
        if slot.is_none() {
            *slot = Some(Arc::new(Assets::load(&*self.src, self.art.prog.clone(), style)?));
        }
        Ok(slot.clone().unwrap())
    }

    fn start(&mut self, index: usize, total: usize, skills: Option<[u16; 8]>) -> Result<()> {
        let mut level = Level::load(&self.art.prog, index)?;
        if let Some(s) = skills {
            (level.skills, level.counts) = (s, [99; 8]);
        }
        let assets = self.assets(level.style)?;
        let mut sim = Sim::new(assets, Arc::new(level), total);
        sim.no_clock = skills.is_some();
        self.run = Some(Run::new(sim, skills.is_some()));
        Ok(())
    }

    fn open(&mut self, tribe: usize, level: usize) -> Result<()> {
        if self.card.as_ref().is_none_or(|c| c.0 != tribe) {
            self.card = Some((tribe, menus::card(&*self.src, tribe)?));
        }
        // A level that is not open yet can only be reached by `jump`.
        let total = match self.results.total(tribe, level) {
            0 => crate::save::FULL,
            n => n,
        };
        self.start(tribe * LEVELS + level, total, None)?;
        (self.tribe, self.level) = (tribe, level);
        Ok(())
    }

    fn open_practice(&mut self, n: usize, skills: [u16; 8]) -> Result<()> {
        self.start(PRACTICE + n.min(3), crate::save::FULL, Some(skills))
    }

    fn enter(&mut self, goal: Goal) {
        self.fade = 0;
        self.goal = None;
        if let Goal::Demo(n, after) = goal {
            self.screen = match self.open_demo(n) {
                Ok(d) => Screen::Demo(Box::new(d), after),
                Err(e) => {
                    self.error = Some(e.to_string());
                    Screen::Main
                }
            };
            return;
        }
        let opened = match goal {
            Goal::Preview(t, l) => self.open(t, l),
            Goal::PracticeLevel(n) => {
                let skills = if let Screen::Practice(p) = &self.screen { p.skills } else { [0; 8] };
                self.open_practice(n, skills)
            }
            _ => Ok(()),
        };
        if let Err(e) = opened {
            self.error = Some(e.to_string());
            self.screen = Screen::Main;
            return;
        }
        if matches!(self.screen, Screen::Intro(_) | Screen::Logo(..)) && goal == Goal::Main {
            self.play(Some(Tune::Main));
        }
        self.screen = match goal {
            Goal::Logo => match scenes::logo(&*self.src) {
                Ok(c) => Screen::Logo(c, 0),
                Err(_) => return self.enter(Goal::Main),
            },
            Goal::Main => Screen::Main,
            Goal::Map(after) => {
                let wait = if after && scenes::whole(&self.results) { WHOLE } else { 0 };
                Screen::Map(Map::new(&self.art, &self.results), wait)
            }
            // Without its files a scene is left out.
            Goal::Award => match Award::load(&*self.src, &self.art, &self.results, self.tribe) {
                Ok(a) => Screen::Award(Box::new(a)),
                Err(_) => return self.enter(Goal::Map(true)),
            },
            Goal::Ending => match Ending::load(&*self.src, &self.art) {
                Ok(e) => Screen::Ending(Box::new(e)),
                Err(_) => return self.enter(Goal::Main),
            },
            Goal::Brave => Screen::Brave,
            Goal::Preview(..) => Screen::Preview,
            Goal::Level | Goal::PracticeLevel(_) => {
                self.play(None);
                Screen::Level
            }
            Goal::Practice => Screen::Practice(Practice::default()),
            Goal::Demo(..) => return,
            Goal::Result => match self.finish() {
                Some(o) => Screen::Result(o),
                None => Screen::Main,
            },
        };
    }

    /// Counts the level that has ended.
    fn finish(&mut self) -> Option<Outcome> {
        let sim = &self.run.as_ref()?.sim;
        let (total, saved, gold_loss, medal) = (sim.total, sim.saved, sim.level.gold_loss, sim.medal());
        if medal != Medal::None {
            self.cues.push(Cue::Effect(FX_MEDAL + medal as i16 - 1));
            self.results.store(self.tribe, self.level, saved, medal);
            self.save("progress");
        }
        Some(Outcome { total, saved, gold_loss, medal, complete: self.awarded(self.tribe) })
    }

    /// The last level is done, so the tribe's piece of the talisman is won (`$1a16`).
    fn awarded(&self, tribe: usize) -> bool {
        self.results.all_open || self.results.levels[tribe][LEVELS - 1].0 > 0
    }

    fn save(&mut self, name: &str) {
        if let Err(e) = self.store.put(name, &self.results.to_text()) {
            self.error = Some(format!("Could not save: {e}"));
        }
    }

    /// 1/50 s.
    pub fn tick(&mut self, pad: &Pad) {
        self.ticks += 1;
        let clicked = pad.left && !self.was_left;
        self.was_left = pad.left;
        self.notice = self.notice.and_then(|(s, n)| Some((s, n.checked_sub(1)?)));
        let low = match self.screen {
            Screen::Intro(_) | Screen::Logo(..) | Screen::Award(_) | Screen::Ending(_) | Screen::Demo(..) => {
                self.scene_tick(pad, clicked);
                return;
            }
            Screen::Level => 199,
            // The menus let the pointer go two lines lower, which their hidden corners need.
            _ => 201,
        };
        let high = if matches!(self.screen, Screen::Preview) { 64 } else { 0 };
        let mouse = (pad.mouse.0.clamp(0, 319), pad.mouse.1.clamp(high, low));
        for k in &pad.keys {
            if *k == Key::Music {
                self.muted = !self.muted;
                self.cues.push(Cue::Music(if self.muted { None } else { self.tune }));
            }
        }
        if self.error.is_some() {
            if clicked {
                self.error = None;
            }
        } else if matches!(self.screen, Screen::Level) {
            self.level_tick(pad, clicked, mouse);
        } else {
            self.menu_tick(pad, clicked, mouse);
        }
        self.draw(mouse);
    }

    /// Scenes that play by themselves.
    fn scene_tick(&mut self, pad: &Pad, clicked: bool) {
        // An addition: the ending can be left at any time.
        let escape = pad.keys.contains(&Key::Escape);
        for _ in pad.keys.iter().filter(|k| **k == Key::Music) {
            self.muted = !self.muted;
            self.cues.push(Cue::Music(if self.muted { None } else { self.tune }));
        }
        let mut cues = Vec::new();
        let goal = match &mut self.screen {
            Screen::Intro(a) => {
                let skip = clicked || pad.keys.iter().any(|k| *k != Key::Music);
                match a.frame() {
                    Ok(p) => {
                        self.film = a.take_sound();
                        if self.muted {
                            self.film.clear();
                        }
                        self.canvas.px.px = p.pix;
                        self.canvas.palettes = vec![(0, p.colours)];
                        (skip || a.done).then_some(Goal::Logo)
                    }
                    Err(e) => {
                        self.error = Some(format!("The intro stopped: {e}"));
                        Some(Goal::Main)
                    }
                }
            }
            Screen::Logo(c, t) => {
                *t += 1;
                // It comes and goes in 16 steps of two ticks, like every picture.
                self.canvas = c.clone();
                self.canvas.fade = if *t < 132 { Fade::In((*t / 2).min(16)) } else { Fade::ToBlack((*t - 132) / 2) };
                (clicked || !pad.keys.is_empty() || *t > 164).then_some(Goal::Main)
            }
            Screen::Award(a) => {
                let over = a.tick(&self.art, clicked, &mut cues) || escape;
                self.canvas = a.draw();
                let (x, y) = (pad.mouse.0.clamp(0, 319) as i32, pad.mouse.1.clamp(0, 201) as i32);
                self.canvas.sprite(&self.art.pointers.hand, x - 8, y - 8, 0);
                over.then_some(Goal::Map(true))
            }
            Screen::Ending(e) => {
                let over = e.tick(&self.art, pad.left, &mut cues);
                self.canvas = e.draw();
                match over {
                    Ok(over) => (over || escape).then_some(Goal::Main),
                    Err(e) => {
                        self.error = Some(e.to_string());
                        Some(Goal::Main)
                    }
                }
            }
            Screen::Demo(d, after) => {
                let over = d.tick(pad, clicked, &mut cues);
                d.draw(&self.art, &mut self.canvas);
                over.then(|| match *after {
                    After::Preview => Goal::Preview(d.level / LEVELS, d.level % LEVELS),
                    After::Next if !d.stopped() => demo::next(Some(d.level)).map_or(Goal::Main, |n| Goal::Demo(n, After::Next)),
                    _ => Goal::Main,
                })
            }
            _ => None,
        };
        for c in cues {
            match c {
                Cue::Music(t) => self.play(t),
                c => self.cues.push(c),
            }
        }
        if let Some(goal) = goal {
            self.play(None);
            self.enter(goal);
        }
    }

    fn menu_tick(&mut self, pad: &Pad, clicked: bool, mouse: (i16, i16)) {
        if let Screen::Map(m, wait) = &mut self.screen
            && self.ticks.is_multiple_of(2)
        {
            m.step(&self.art);
            if *wait > 0 && self.goal.is_none() {
                if *wait == 0x46 {
                    self.cues.push(Cue::Effect(FX_WHOLE));
                }
                *wait -= 1;
                if *wait == 0 {
                    // No click has led here, so none is heard.
                    let goal = if scenes::perfect(&self.results) { Goal::Ending } else { Goal::Brave };
                    (self.goal, self.fade) = (Some(goal), 0);
                }
            }
        }
        self.fade += self.ticks.is_multiple_of(2) as u16;
        if let Some(goal) = self.goal {
            if self.fade > 16 {
                self.enter(goal);
            }
            return;
        }
        self.fade = self.fade.min(16);
        let goal = if pad.keys.contains(&Key::Escape) && !matches!(self.screen, Screen::Main) {
            Some(Goal::Main)
        } else if pad.keys.contains(&Key::Demo) {
            self.ask_demo()
        } else if clicked {
            self.click(mouse)
        } else {
            None
        };
        if goal.is_some() {
            if matches!(self.screen, Screen::Main) {
                // The main tune plays from the start until the first choice, and never again (`$16310`).
                self.play(None);
            }
            self.cues.push(Cue::Effect(FX_CLICK));
            (self.goal, self.fade) = (goal, 0);
        }
    }

    fn click(&mut self, (x, y): (i16, i16)) -> Option<Goal> {
        let (tribe, level) = (self.tribe, self.level);
        match &mut self.screen {
            Screen::Main => match (x, y) {
                (0 | 319, 0) | (0 | 319, 201) => {
                    self.corners |= 1 << ((x > 0) as u8 + 2 * (y > 0) as u8);
                    if self.corners == 15 {
                        self.corners = 0;
                        self.results.all_open = true;
                        self.cues.push(Cue::Effect(FX_CHEAT));
                    }
                    None
                }
                (..68, 142..164) => Some(Goal::Map(false)),
                (122..190, 142..164) => Some(Goal::Preview(tribe, self.results.next(tribe))),
                (248.., 142..164) => {
                    self.play(None);
                    match self.store.get("saved").as_deref().map(Results::from_text) {
                        Some(Some(r)) => {
                            self.results = r;
                            self.save("progress");
                            self.cues.push(Cue::Effect(FX_CLICK));
                        }
                        Some(None) => self.error = Some("The saved game cannot be read.".into()),
                        None => self.error = Some("There is no saved game.".into()),
                    }
                    None
                }
                (106..206, 176..199) => Some(Goal::Practice),
                (248.., 176..199) => {
                    self.play(None);
                    self.save("saved");
                    self.cues.push(Cue::Effect(FX_CLICK));
                    None
                }
                _ => None,
            },
            // The way to the ending cannot be left (`$ec52`).
            Screen::Map(_, 1..) => None,
            Screen::Map(..) => {
                let t = menus::tribe_at(&self.art, (x, y));
                Some(Goal::Preview(t, self.results.next(t)))
            }
            Screen::Preview => {
                let to = match (x, y) {
                    (0x98..0xb8, 0x7a..=0x9a) => level.checked_sub(1),
                    (0x118..=0x138, 0x7a..=0x9a) => Some(level + 1).filter(|l| *l < LEVELS && self.results.open(tribe, *l)),
                    _ => return Some(Goal::Level),
                };
                if let Some(Err(e)) = to.map(|l| self.open(tribe, l)) {
                    self.error = Some(e.to_string());
                }
                None
            }
            Screen::Result(o) if !(0x98..=0xb8).contains(&y) => {
                let _ = o;
                None
            }
            Screen::Result(o) if o.saved == 0 => match x {
                0x40..0x80 => Some(Goal::Preview(tribe, level)),
                0xc0..=0x100 => Some(Goal::Main),
                _ => None,
            },
            Screen::Result(o) => match x {
                0x20..0x60 if o.complete || level + 1 == LEVELS => Some(Goal::Award),
                0x20..0x60 => Some(Goal::Preview(tribe, level + 1)),
                0x80..0xc0 => Some(Goal::Preview(tribe, level)),
                0xe0..=0x120 => Some(Goal::Main),
                _ => None,
            },
            Screen::Practice(p) if p.ready => (y >= 0xa8).then_some(Goal::PracticeLevel(x as usize / 80)),
            Screen::Practice(p) => {
                p.click((x, y));
                None
            }
            Screen::Brave => Some(Goal::Map(false)),
            Screen::Level
            | Screen::Intro(_)
            | Screen::Logo(..)
            | Screen::Award(_)
            | Screen::Ending(_)
            | Screen::Demo(..) => None,
        }
    }

    fn level_tick(&mut self, pad: &Pad, clicked: bool, mouse: (i16, i16)) {
        let Some(run) = &mut self.run else {
            self.enter(Goal::Main);
            return;
        };
        for k in &pad.keys {
            match k {
                Key::Level(b) => run.keys.push_back(*b),
                Key::LockScroll => run.lock = !run.lock,
                Key::Escape if run.sim.frame_no > 8 && run.end.is_none() => run.end = Some((0, true)),
                Key::Leave if run.end.is_none() => run.end = Some((0, false)),
                _ => {}
            }
        }
        if clicked || pad.left != run.clicks.back().map_or(run.left, |c| c.0) {
            run.clicks.push_back((pad.left, mouse));
        }
        run.centre |= pad.right;
        run.begun = (run.begun + 1).min(16);
        run.spin_fan(&self.art.prog);
        run.tick += 1;
        if run.tick < PER_PASS {
            return;
        }
        run.tick = 0;

        let mut finished = false;
        if let Some((step, again)) = &mut run.end {
            *step += 1;
            if *step > 16 {
                if *again {
                    let (first, practice) = (run.first.clone(), run.practice);
                    *run = Run::new(first, practice);
                    self.play(None);
                    return;
                }
                finished = true;
            }
        } else if run.sim.over {
            run.end = Some((0, false));
        }
        if finished {
            // Giving up counts as the lemmings saved so far.
            let goal = if run.practice { Goal::Main } else { Goal::Result };
            self.play(None);
            self.enter(goal);
            return;
        }
        let edge = |v: i16, max: i16| (v >= max) as i16 - (v <= 0) as i16;
        let mut scroll = (edge(mouse.0, 319) + pad.scroll.0, edge(mouse.1, 199) + pad.scroll.1);
        if run.lock {
            scroll.1 = 0;
        }
        let mut mouse = mouse;
        if let Some(c) = run.clicks.pop_front() {
            (run.left, mouse) = c;
        }
        let input = Input {
            mouse,
            left: run.left && run.end.is_none(),
            centre: std::mem::take(&mut run.centre) && mouse.1 < PANEL,
            scroll: (scroll.0.signum(), scroll.1.signum()),
            key: run.keys.pop_front(),
            ..Default::default()
        };
        run.sim.pass(&input);
        self.cues.extend(run.sim.sounds.iter().map(|n| Cue::Effect(*n)));
        if run.sim.music {
            let tribe = run.sim.a.index;
            self.play(Some(Tune::Tribe(tribe)));
        }
    }

    fn draw(&mut self, mouse: (i16, i16)) {
        let art = &self.art;
        if let Some(e) = &self.error {
            self.canvas = menus::notice(Some(art), e);
            return;
        }
        let run = self.run.as_ref();
        let mut c = match &self.screen {
            Screen::Main => menus::main(art),
            Screen::Map(m, _) => m.draw(art, mouse),
            Screen::Brave => scenes::brave(art),
            // They have drawn themselves.
            Screen::Intro(_) | Screen::Logo(..) | Screen::Award(_) | Screen::Ending(_) | Screen::Demo(..) => return,
            Screen::Preview => match (run, &self.card) {
                (Some(r), Some((_, card))) => {
                    menus::preview(art, card, &self.results, self.tribe, self.level, &r.sim, self.ticks as usize)
                }
                _ => Canvas::default(),
            },
            Screen::Level => {
                let Some(r) = run else { return };
                let mut c = std::mem::take(&mut self.canvas);
                level_view::render(art, &r.sim, mouse, r.fan_frame(&art.prog), &mut c);
                c.fade = match r.end {
                    Some((k, true)) => Fade::ToWhite(k),
                    Some((k, false)) => Fade::ToBlack(k),
                    None => Fade::In(r.begun),
                };
                self.canvas = c;
                return;
            }
            Screen::Result(o) => menus::result(art, o, self.ticks as usize / 3),
            Screen::Practice(p) => p.draw(art, mouse),
        };
        if let Some((words, _)) = self.notice {
            menus::label(art, &mut c, 160 - words.len() as i32 * 4, 4, words);
        }
        let hand = if self.goal.is_some() { &art.pointers.thumb } else { &art.pointers.hand };
        c.sprite(hand, mouse.0 as i32 - 8, mouse.1 as i32 - 8, 0);
        c.fade = if self.goal.is_some() { Fade::ToBlack(self.fade) } else { Fade::In(self.fade) };
        self.canvas = c;
    }
}

impl Run {
    fn new(sim: Sim, practice: bool) -> Run {
        Run {
            first: sim.clone(),
            sim,
            practice,
            tick: 0,
            clicks: VecDeque::new(),
            left: false,
            centre: false,
            keys: VecDeque::new(),
            lock: false,
            fan: 0,
            end: None,
            begun: 0,
        }
    }

    /// The fan starts and stops slowly.
    fn spin_fan(&mut self, p: &Program) {
        const SWITCH: usize = 0x38514;
        let held = self.sim.held;
        self.fan = match (held, self.fan) {
            (true, 0x26) => 0x25,
            (true, ..0x26) => self.fan + 1,
            (false, 0x27..) => (self.fan + 1).min(0x4b),
            _ => (p.u16((SWITCH + self.fan * 2) as u32) as usize).min(0x4b),
        };
    }

    fn fan_frame(&self, p: &Program) -> usize {
        p.u8((0x384c8 + self.fan) as u32) as usize
    }
}
