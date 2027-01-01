//! The demo: a level that plays itself after a solution from `demo/`.
//!
//! The solutions hold for 60 lemmings, normal speed, and a mouse and a view that stay where they are at the
//! start. So the simulation gets exactly that; where the player looks, the pointer that gives the skills, and
//! the speed are made here, around it.

use crate::{
    art::Art,
    canvas::{Canvas, Fade},
    front::{Cue, Key, Pad, Tune},
    level_view, menus,
};
use l2_sim::{Button, Input, Lem, Mode, PANEL, PER_PASS, Sim, lem::stat, plan::{Plan, Step}};

/// Lemmings of a demo, whatever the tribe has left.
pub const TOTAL: usize = crate::save::FULL;

/// The text of the solution for each of the 120 levels.
static PLANS: [Option<&str>; 120] = include!(concat!(env!("OUT_DIR"), "/plans.rs"));

/// The solution of a level (0-119). One that cannot be read counts as none; a test reads them all.
pub fn plan(level: usize) -> Option<Plan> {
    Plan::parse((*PLANS.get(level)?)?).ok()
}

/// The next level with a solution, after the last one the first again.
pub fn next(after: Option<usize>) -> Option<usize> {
    let from = after.map_or(0, |n| n + 1);
    (0..PLANS.len()).map(|i| (from + i) % PLANS.len()).find(|n| plan(*n).is_some())
}

/// As in `spil-loes`: a lemming that does not take its skill is asked again in the passes after.
const TRIES: usize = 4;
/// Passes before a skill in which the pointer moves and the view looks for its lemming.
const REACH: usize = 20;
const LOOK_AHEAD: usize = 30;
/// Passes without going anywhere after which the view turns to another lemming.
const DULL: usize = 60;
/// Passes the view stays where the player has scrolled it to.
const HANDS_OFF: u16 = 60;

pub struct Demo {
    pub level: usize,
    /// What the solution is played in. Nothing else touches it.
    sim: Sim,
    /// A copy to look at: the player's view, the chosen skill and the lemming under the pointer.
    shown: Sim,
    plan: Plan,
    /// Passes done, the next step of the solution, its failed tries, and the steps that worked.
    pass: usize,
    at: usize,
    tries: usize,
    given: usize,
    tick: i16,
    begun: u16,
    /// Steps of the fade at the end.
    end: Option<u16>,
    stopped: bool,
    mode: Mode,
    pointer: (f32, f32),
    /// The lemming the view follows.
    focus: Option<usize>,
    /// Whether the view is on its way, sideways and up or down.
    rolling: (bool, bool),
    /// Where each lemming last was somewhere else, and when.
    trail: Vec<((i16, i16), usize)>,
    /// What is left of [`HANDS_OFF`].
    hands_off: u16,
    lock: bool,
    /// The player's mouse at the start: one that merely lies at the edge does not scroll.
    resting: Option<(i16, i16)>,
    centre: bool,
}

impl Demo {
    /// `sim` is the level before its first pass, with [`TOTAL`] lemmings.
    pub fn new(level: usize, sim: Sim, plan: Plan) -> Demo {
        Demo {
            level,
            shown: sim.clone(),
            sim,
            plan,
            pass: 0,
            at: 0,
            tries: 0,
            given: 0,
            tick: 0,
            begun: 0,
            end: None,
            stopped: false,
            mode: Mode::Normal,
            pointer: (160.0, 100.0),
            focus: None,
            rolling: (false, false),
            trail: Vec::new(),
            hands_off: 0,
            lock: false,
            resting: None,
            centre: false,
        }
    }

    pub fn sim(&self) -> &Sim {
        &self.sim
    }

    /// The level as it is drawn.
    pub fn shown(&self) -> &Sim {
        &self.shown
    }

    /// Passes done, and skills that were given.
    pub fn progress(&self) -> (usize, usize) {
        (self.pass, self.given)
    }

    pub fn pointer(&self) -> (i16, i16) {
        (self.pointer.0.round() as i16, self.pointer.1.round() as i16)
    }

    /// The player has ended it, so no other level follows.
    pub fn stopped(&self) -> bool {
        self.stopped
    }

    /// 1/50 s. True when it is over.
    pub fn tick(&mut self, pad: &Pad, clicked: bool, cues: &mut Vec<Cue>) -> bool {
        self.stopped |= clicked;
        for k in &pad.keys {
            match k {
                Key::Escape | Key::Leave => self.stopped = true,
                Key::LockScroll => self.lock = !self.lock,
                Key::Level(Button::Pause) => self.toggle(Mode::Paused, cues),
                Key::Level(Button::Fast) => self.toggle(Mode::Fast, cues),
                _ => {}
            }
        }
        if self.stopped {
            // The player waits for it, so it fades four times as fast as a level that ends.
            return self.fade();
        }
        self.begun = (self.begun + 1).min(16);
        self.centre |= pad.right;
        self.tick += 1;
        if self.tick >= PER_PASS {
            self.tick = 0;
            if self.end.is_some() && self.mode != Mode::Paused && self.fade() {
                return true;
            }
            self.scroll(pad);
            let passes = match self.mode {
                Mode::Paused => 0,
                // Not the original's fast mode, which computes a pass differently.
                Mode::Fast => 3,
                _ => 1,
            };
            for _ in 0..passes {
                self.step(cues);
            }
            if self.end.is_none() && (self.sim.over || self.plan.end.is_some_and(|n| self.pass >= n)) {
                self.end = Some(0);
            }
        }
        self.point();
        false
    }

    fn fade(&mut self) -> bool {
        let step = self.end.map_or(1, |n| n + 1);
        self.end = Some(step);
        step > 16
    }

    fn toggle(&mut self, mode: Mode, cues: &mut Vec<Cue>) {
        self.mode = if self.mode == mode { Mode::Normal } else { mode };
        self.shown.mode = self.mode;
        cues.push(Cue::Effect(5));
    }

    /// One pass, and the skill that is due after it.
    fn step(&mut self, cues: &mut Vec<Cue>) {
        if self.sim.over {
            return;
        }
        self.follow();
        let picture = self.sim.picture(self.shown.scroll);
        let due = self.plan.steps.get(self.at).filter(|s| s.pass <= self.pass).copied();
        self.sim.pass(&Input::default());
        self.pass += 1;
        if let Some(s) = due {
            let ok = self.slot(&s).is_some_and(|n| self.sim.counts[n] > 0 && self.sim.assign(s.lemming, n));
            self.tries += 1;
            self.given += ok as usize;
            if let Some(l) = self.sim.lems.get(s.lemming) {
                self.pointer = self.on_screen(l);
            }
            if ok || self.tries == TRIES {
                (self.at, self.tries) = (self.at + 1, 0);
            }
        }
        cues.extend(self.sim.sounds.iter().map(|n| Cue::Effect(*n)));
        if self.sim.music {
            cues.push(Cue::Music(Some(Tune::Tribe(self.sim.a.index))));
        }
        let (scroll, slot) = (self.shown.scroll, self.shown.slot);
        self.shown = self.sim.clone();
        (self.shown.scroll, self.shown.slot, self.shown.mode, self.shown.shown) = (scroll, slot, self.mode, picture);
    }

    fn slot(&self, s: &Step) -> Option<usize> {
        self.sim.level.skills.iter().position(|n| *n == s.skill)
    }

    /// The next step when it is at most so many passes away and its lemming is there.
    fn soon(&self, passes: usize) -> Option<(Step, &Lem)> {
        let s = self.plan.steps.get(self.at).filter(|s| s.pass <= self.pass + passes)?;
        Some((*s, self.sim.lems.get(s.lemming).filter(|l| !l.gone())?))
    }

    /// Where the pointer has to be to hit a lemming.
    fn on_screen(&self, l: &Lem) -> (f32, f32) {
        let s = self.shown.scroll;
        ((l.x - 16 - s.0).clamp(0, 319) as f32, (l.y - 21 - s.1).clamp(0, PANEL - 1) as f32)
    }

    /// Moves the pointer so that it arrives with the skill.
    fn point(&mut self) {
        let way = self.soon(REACH).map(|(s, l)| (s, self.on_screen(l)));
        if let Some((s, to)) = way.filter(|_| self.mode != Mode::Paused) {
            let speed = if self.mode == Mode::Fast { 3.0 } else { 1.0 };
            let passes = (s.pass.saturating_sub(self.pass) + 1) as f32 / speed;
            let ticks = (passes * PER_PASS as f32 - self.tick as f32).max(1.0);
            self.pointer.0 += (to.0 - self.pointer.0) / ticks;
            self.pointer.1 += (to.1 - self.pointer.1) / ticks;
            if let Some(n) = self.slot(&s) {
                self.shown.slot = n;
            }
        }
        let (x, y) = self.pointer();
        let (x, y) = (x + self.shown.scroll.0 + 16, y + self.shown.scroll.1 + 16);
        let under = |l: &&Lem| {
            l.stat & (stat::GONE | stat::HIDDEN) == 0 && (l.x - 5..l.x + 5).contains(&x) && (l.y - 11..l.y + 1).contains(&y)
        };
        self.shown.hover = [self.shown.lems.iter().find(under).map(|l| l.id), None, None, None, None];
    }

    /// The nearest scroll position the level allows.
    fn allowed(&self, at: (i16, i16)) -> (i16, i16) {
        let (lo, hi) = (self.sim.level.min_scroll, self.sim.level.max_scroll);
        let to = |v: i16, lo: i16, hi: i16| v.min(hi).max(lo) & !15;
        (to(at.0, lo.0, hi.0), to(at.1, lo.1, hi.1))
    }

    /// The player's own scrolling: cursor keys, the edges, and the right button.
    fn scroll(&mut self, pad: &Pad) {
        self.hands_off = self.hands_off.saturating_sub((self.mode != Mode::Paused) as u16);
        let mouse = (pad.mouse.0.clamp(0, 319), pad.mouse.1.clamp(0, 199));
        let moved = *self.resting.get_or_insert(mouse) != mouse;
        if moved {
            // From now on it counts wherever it is.
            self.resting = Some((-1, -1));
        }
        let edge = |v: i16, max: i16| if moved { (v >= max) as i16 - (v <= 0) as i16 } else { 0 };
        let by = ((edge(mouse.0, 319) + pad.scroll.0).signum(), (edge(mouse.1, 199) + pad.scroll.1).signum());
        let by = (by.0, if self.lock { 0 } else { by.1 });
        let now = self.shown.scroll;
        let mut to = now;
        if by != (0, 0) {
            to = self.allowed((now.0 + by.0 * 16, now.1 + by.1 * 16));
        }
        if std::mem::take(&mut self.centre) && mouse.1 < PANEL {
            to = self.allowed((now.0 + mouse.0 - 0xb0, now.1 + mouse.1 - 0x60));
        }
        if by != (0, 0) || to != now {
            self.hands_off = HANDS_OFF;
            self.shown.scroll = to;
            self.shown.shown = self.sim.picture(to);
        }
    }

    /// Turns the view to the lemming that matters.
    fn follow(&mut self) {
        for l in &self.sim.lems {
            let now = ((l.x, l.y), self.pass);
            match self.trail.get_mut(l.id) {
                None => self.trail.push(now),
                Some(t) if (t.0.0 - l.x).abs() > 24 || (t.0.1 - l.y).abs() > 24 => *t = now,
                _ => {}
            }
        }
        let next = self.soon(LOOK_AHEAD).map(|(s, _)| s);
        let there = |id: &usize| self.sim.lems.get(*id).is_some_and(|l| !l.gone());
        let lively = |id: &usize| there(id) && self.pass - self.trail[*id].1 < DULL;
        let all = 0..self.sim.lems.len();
        self.focus = next
            .map(|s| s.lemming)
            .or(self.focus.filter(lively))
            .or_else(|| all.clone().find(lively))
            .or(self.focus.filter(there))
            .or_else(|| all.clone().find(there));
        let Some(l) = self.focus.and_then(|id| self.sim.lems.get(id)) else { return };
        if self.hands_off > 0 {
            return;
        }
        let now = self.shown.scroll;
        let want = self.allowed((l.x - 16 - 160, l.y - 16 - PANEL / 2));
        let (dx, dy) = (want.0 - now.0, want.1 - now.1);
        let (x, y) = (l.x - 16 - now.0, l.y - 21 - now.1);
        // It starts when the lemming has left the middle, and ends with it in the middle.
        self.rolling.0 = dx.abs() >= 16 && (self.rolling.0 || !(96..224).contains(&x));
        self.rolling.1 = dy.abs() >= 16 && (self.rolling.1 || !(32..128).contains(&y));
        // Skills in quick succession far apart: there is no time to scroll.
        let due = next.is_some_and(|s| s.pass <= self.pass + 2);
        if due && !((24..296).contains(&x) && (16..144).contains(&y)) {
            self.shown.scroll = want;
            return;
        }
        let step = |on: bool, d: i16| match d.abs() {
            _ if !on => 0,
            0..=160 => d.clamp(-16, 16),
            _ => d.clamp(-32, 32),
        };
        self.shown.scroll = self.allowed((now.0 + step(self.rolling.0, dx), now.1 + step(self.rolling.1, dy)));
    }

    pub fn draw(&self, art: &Art, out: &mut Canvas) {
        level_view::render(art, &self.shown, self.pointer(), 0, out);
        menus::label(art, out, 4, 4, "DEMO");
        out.fade = self.end.map_or(Fade::In(self.begun), Fade::ToBlack);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_solution_can_be_read_and_has_its_turn() {
        let have: Vec<_> = (0..PLANS.len()).filter(|n| PLANS[*n].is_some()).collect();
        assert!(!have.is_empty());
        for n in &have {
            let p = Plan::parse(PLANS[*n].unwrap()).unwrap_or_else(|e| panic!("level {}: {e}", n + 1));
            assert!(!p.steps.is_empty() && p.end.is_some(), "level {}", n + 1);
            assert!(p.steps.is_sorted_by_key(|s| s.pass), "level {}", n + 1);
        }
        let mut at = None;
        let round: Vec<_> = have.iter().map(|_| { at = next(at); at.unwrap() }).collect();
        assert_eq!(round, have);
        assert_eq!(next(at), Some(have[0]));
        assert!(plan(120).is_none());
    }
}
