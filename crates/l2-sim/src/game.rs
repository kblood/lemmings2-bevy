//! One pass of the main loop (`$13e`): time, release of lemmings, ticks, the player's input.

use crate::{Sim, lem::*, mem::ENTRANCES, terrain::{MUSIC, PLANE, SOLID}};

/// Screen refreshes per second of the PAL version, and per pass at full speed.
pub const REFRESHES: i16 = 50;
pub const PER_PASS: i16 = 4;
/// Reload of the level clock. It counts down past 0, so a second of the clock is 51 refreshes.
const SECOND: i16 = 50;
/// Screen line where the panel begins.
pub const PANEL: i16 = 160;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Paused,
    Fast,
    Fan,
    /// The nuke button was clicked once.
    Armed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Skill(usize),
    /// Next (1) or previous (-1) skill that is left.
    Turn(i8),
    Pause,
    /// Arms; a second one soon after blows up all.
    Nuke,
    Fan,
    Fast,
}

/// What the player does in a pass.
#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    /// Screen position, 320x200.
    pub mouse: (i16, i16),
    pub left: bool,
    /// Right button just pressed: centres the view there.
    pub centre: bool,
    /// Scroll directions, -1 to 1.
    pub scroll: (i16, i16),
    /// Sets the scroll position, for tests.
    pub view: Option<(i16, i16)>,
    pub key: Option<Button>,
    /// Gives a lemming a skill by number through the first slot, for tests.
    pub give: Option<(usize, u16)>,
    /// Drops a lemming at a point, for tests.
    pub put: Option<(usize, i16, i16)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Medal {
    None,
    Bronze,
    Silver,
    Gold,
}

/// `$ddb8`: by lemmings lost, given the level's limit for gold.
pub fn medal(total: usize, saved: usize, gold_loss: i16) -> Medal {
    let lost = total.saturating_sub(saved);
    if saved == 0 {
        Medal::None
    } else if lost as i64 <= gold_loss as i64 {
        Medal::Gold
    } else if lost > total / 2 {
        Medal::Bronze
    } else {
        Medal::Silver
    }
}

impl Sim {
    pub fn medal(&self) -> Medal {
        medal(self.total, self.saved, self.level.gold_loss)
    }

    /// One pass, 1/12.5 s.
    pub fn pass(&mut self, input: &Input) {
        self.sounds.clear();
        self.music = false;
        if self.over {
            return;
        }
        for _ in 0..PER_PASS {
            self.clock();
        }
        self.move_view(input);
        self.mouse = (self.scroll.0 + input.mouse.0 + 16, self.scroll.1 + input.mouse.1 + 16);
        // A searcher empties it, to save the time.
        if !self.shown.is_empty() {
            self.planes.copy_to(&mut self.shown, 0, (4 * PLANE) as u32);
        }
        self.release();
        if !self.paused {
            self.run_ticks();
            self.show_shots();
        }
        self.animate();
        self.redraw();
        self.find_hover();
        if let Some((id, x, y)) = input.put {
            let mut l = self.lems[id];
            (l.x, l.y, l.nx, l.ny) = (x, y, x, y);
            l.set_long28(0);
            l.set_long2c(0);
            self.start_state(&mut l, 0x40, true);
            self.lems[id] = l;
        }
        if let Some((id, skill)) = input.give {
            (self.skills[0], self.counts[0], self.slot) = (skill, 99, 0);
            self.ok = false;
            self.assign(id, 0);
        }
        self.take_input(input);
        self.pointed = self.cell_at(self.mouse.0, self.mouse.1);
        self.leaving.clear();
        for l in &mut self.lems {
            if l.stat & (stat::GONE | stat::HIDDEN) == 0 && l.stat & stat::TAKEN != 0 {
                l.stat |= stat::GONE;
                self.leaving.push(l.id);
            }
        }
        self.events();
    }

    /// Once a refresh (`$11b4`).
    fn clock(&mut self) {
        if self.paused || self.no_clock {
            return;
        }
        self.refreshes -= self.ticks;
        if self.refreshes >= 0 {
            return;
        }
        self.refreshes = SECOND;
        self.last_seconds = true;
        self.seconds -= 1;
        if self.seconds < 0 {
            self.seconds = 59;
            self.minutes -= 1;
            if self.minutes < 0 {
                (self.minutes, self.seconds) = (0, 0);
            }
        }
    }

    /// Scrolling (`$2360`, `$596`).
    fn move_view(&mut self, input: &Input) {
        let (lo, hi) = (self.level.min_scroll, self.level.max_scroll);
        let to = |v: i16, lo: i16, hi: i16| v.min(hi).max(lo) & !15;
        if let Some(c) = self.centre.take() {
            self.scroll = c;
        }
        let step = |v: i16, d: i16, lo: i16, hi: i16| if d < 0 && v != lo || d > 0 && v != hi { v + 16 * d } else { v };
        self.scroll.0 = step(self.scroll.0, input.scroll.0, lo.0, hi.0);
        self.scroll.1 = step(self.scroll.1, input.scroll.1, lo.1, hi.1);
        if let Some((x, y)) = input.view {
            self.scroll = (to(x, lo.0, hi.0), to(y, lo.1, hi.1));
        }
        if input.centre && input.mouse.1 < PANEL {
            let (x, y) = (self.scroll.0 + input.mouse.0 - 0xb0, self.scroll.1 + input.mouse.1 - 0x60);
            self.centre = Some((to(x, lo.0, hi.0), to(y, lo.1, hi.1)));
        }
    }

    /// `$985a`.
    fn release(&mut self) {
        if self.paused || self.lems.len() == self.total || self.nuke {
            return;
        }
        self.release_in -= self.ticks;
        if self.release_in >= 0 {
            return;
        }
        self.release_in = 21 - self.level.release_rate;
        let e = ENTRANCES + self.next_entrance as u32 * 8;
        self.next_entrance += 1;
        if self.next_entrance == self.entrances {
            self.next_entrance = 0;
        }
        self.add_lemming(self.m.w(e), self.m.w(e + 2));
    }

    /// Puts a new walker at a point; its number.
    pub fn add_lemming(&mut self, x: i16, y: i16) -> usize {
        let (ptr, bit) = self.ptr(x, y);
        let id = self.lems.len();
        let mut l = Lem { id, x, y, nx: x, ny: y, dir: 1, ptr, bit, ..Default::default() };
        self.lems.push(l);
        self.enter(&mut l, 0);
        l.v28 = 0x1400;
        (l.stat, l.abil) = (0, 0);
        self.lems[id] = l;
        id
    }

    /// Empties the map, to build a test scene on: no terrain, objects, water or release.
    pub fn clear_map(&mut self) {
        self.m.set(crate::mem::OBJECTS, 0);
        self.cells.fill(0);
        self.planes.fill(0);
        self.release_in = i16::MAX;
    }

    /// Makes a rectangle of solid ground in colour 1.
    pub fn fill(&mut self, x: usize, y: usize, w: usize, h: usize) {
        for y in y..y + h {
            for x in x..x + w {
                let bit = 0x8000 >> (x % 16);
                for plane in [0, SOLID] {
                    self.planes.update((plane + y * self.cols + x / 16) as u32, |w| w | bit);
                }
            }
        }
    }

    /// Adds a lemming in a state (0 walks, 0x40 falls) to a test scene.
    pub fn put_lemming(&mut self, x: i16, y: i16, dir: i16, state: i16) -> usize {
        let id = self.add_lemming(x, y);
        if state != 0 {
            let mut l = self.lems[id];
            l.dir = dir;
            self.start_state(&mut l, state, true);
            self.lems[id] = l;
        }
        (self.lems[id].dir, self.lems[id].stat) = (dir, 0);
        id
    }

    /// Puts a lemming of a test scene in a state as the game itself does, not as the player's choice.
    pub fn pose(&mut self, id: usize, state: i16) {
        let mut l = self.lems[id];
        (l.nx, l.ny) = (l.x, l.y);
        self.start_state(&mut l, state, false);
        self.lems[id] = l;
    }

    /// `$49a4`.
    fn run_ticks(&mut self) {
        self.left = self.ticks;
        // Drawn on the screen at once, so those of every tick stay.
        self.dots.clear();
        self.paths.clear();
        self.drops.clear();
        loop {
            self.bobs.clear();
            #[cfg(not(feature = "classic"))]
            self.run_swings();
            if !self.lems.is_empty() {
                self.active = 0;
                for id in 0..self.lems.len() {
                    let mut l = self.lems[id];
                    if l.gone() {
                        continue;
                    }
                    self.active += 1;
                    (l.nx, l.ny) = (l.x, l.y);
                    if self.step(&mut l) {
                        (l.x, l.y) = (l.nx, l.ny);
                        #[cfg(not(feature = "classic"))]
                        self.contact(&mut l);
                    }
                    self.burn(&mut l);
                    self.lems[id] = l;
                }
                self.run_pours();
                self.run_shots();
                self.run_splashes();
                self.flush_stamps();
            }
            self.hollow = false;
            self.run_objects();
            self.left -= 1;
            if self.left <= 0 {
                return;
            }
            self.redraw();
        }
    }

    fn step(&mut self, l: &mut Lem) -> bool {
        match l.state {
            0 | 2..=8 | 0xe | 0x11..=0x18 | 0x20 | 0x24 | 0x26..=0x28 | 0x2b | 0x2e..=0x33 | 0x40 | 0x42..=0x4d
            | 0x60..=0x6b => self.state_a(l),
            _ => self.state_b(l),
        }
    }

    /// The fuse: a countdown over its head, then the explosion (`$4c4a`).
    fn burn(&mut self, l: &mut Lem) {
        if l.fuse == 0 || l.gone() {
            return;
        }
        l.fuse -= 1;
        if l.fuse > 0 {
            let dx = match l.state {
                0 => -6,
                0x40 => -4,
                _ => 0,
            };
            self.bob(l.x + l.hot_x + dx, l.y + l.hot_y - 7, 0xf, l.fuse as i16 / 15);
            return;
        }
        if !self.a.classic() {
            self.explode(l);
            self.enter(l, -1);
        } else if matches!(l.state, 0x5d | 0x40 | 0x5f | 0x16) {
            self.enter(l, 0x18);
            l.frame = 0x10;
        } else {
            self.enter(l, 0x18);
            if !self.nuke {
                self.sound(0x21);
            }
        }
    }

    /// `$a3a`: of the lemmings under the mouse, the last of each rank.
    fn find_hover(&mut self) {
        self.hover = [None; 5];
        let (mx, my) = self.mouse;
        for l in &self.lems {
            if l.stat & (stat::GONE | stat::HIDDEN) == 0
                && (l.x - 5..l.x + 5).contains(&mx)
                && (l.y - 11..l.y + 1).contains(&my)
            {
                let rank = self.m.b(0x37dcc + l.state as u32) + (l.abil != 0) as u8;
                self.hover[rank.min(4) as usize] = Some(l.id);
            }
        }
    }

    /// Whether a click would find a lemming; the pointer changes over them.
    pub fn over_lemming(&self) -> bool {
        self.hover.iter().any(Option::is_some)
    }

    /// `$460`, and the keys of `$b42`.
    fn take_input(&mut self, input: &Input) {
        self.double = (self.double - 1).max(0);
        self.held = input.left;
        let clicked = input.left && !self.was_held;
        self.was_held = input.left;
        let mut twice = false;
        if clicked {
            twice = self.double > 0;
            self.double = if twice { 0 } else { 5 };
        }
        let on_panel = input.mouse.1 >= PANEL;
        if self.mode == Mode::Fan && (!input.left || !on_panel) {
            self.fan = (self.fan + if input.left { 1 } else { -1 }).clamp(0, 8);
            self.fan_force = self.m.l(0x1c264 + self.fan as u32 * 4);
        } else if input.left && !on_panel {
            if !clicked {
                self.touch_object(false);
            } else {
                self.click();
            }
        } else if clicked {
            if let Some(b) = Button::at(input.mouse) {
                self.press(b, twice);
            }
        }
        if let Some(k) = input.key {
            self.press(k, false);
        }
    }

    fn click(&mut self) {
        if self.mode != Mode::Normal {
            self.set_mode(Mode::Normal);
        }
        if let Some(id) = self.aiming {
            let mut l = self.lems[id];
            // Clicks come at the wrong moment a limited number of times.
            if l.state == 0x2d {
                let (x, y) = (l.x, l.y - 1);
                if self.launch_rope(&mut l, x, y) {
                    self.aiming = None;
                } else {
                    l.v2c -= 1;
                }
            } else if self.launch_spear(l.x, l.y - 8) {
                self.aiming = None;
            } else {
                l.v2a -= 1;
            }
            self.lems[id] = l;
            return;
        }
        if self.aim_lock {
            return;
        }
        // A lemming that cannot take the skill leaves `ok` as it was, which mostly ends the search.
        for id in self.hover.into_iter().rev().flatten() {
            self.assign(id, self.slot);
            if self.ok {
                return;
            }
        }
        self.touch_object(true);
    }

    /// Gives a lemming the skill in a slot of the panel (`$504`). True if it took it.
    pub fn assign(&mut self, id: usize, slot: usize) -> bool {
        let Some(&count) = self.counts.get(slot) else { return false };
        if count == 0 {
            return false;
        }
        let skill = self.skills[slot] as i16;
        let Some(&(mut l)) = self.lems.get(id) else { return false };
        let words = 0xb104 + l.state as i32 as u32 * 8 + if skill < 32 { 4 } else { 0 };
        if self.m.l(words) >> (skill & 31) & 1 == 0 {
            return false;
        }
        (l.nx, l.ny) = (l.x, l.y);
        self.start_state(&mut l, skill, true);
        self.lems[id] = l;
        if self.ok {
            let fx = if self.own_sound { self.fx } else { 13 };
            self.sound(fx);
            self.counts[slot] -= 1;
        }
        self.ok
    }

    fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.paused = mode == Mode::Paused;
        self.fast = mode == Mode::Fast;
        self.ticks = if self.fast { 3 } else { 1 };
        (self.fan, self.fan_force) = (0, 0);
    }

    fn toggle(&mut self, mode: Mode) {
        self.set_mode(if self.mode == mode { Mode::Normal } else { mode });
    }

    /// `$7ca`, `$834`.
    fn press(&mut self, b: Button, twice: bool) {
        match b {
            Button::Skill(n) => {
                self.select(n);
                return;
            }
            Button::Turn(d) => {
                for i in 1..8 {
                    if self.select((self.slot as i32 + d as i32 * i).rem_euclid(8) as usize) {
                        break;
                    }
                }
                return;
            }
            Button::Fast if self.active == 0 => return,
            _ => {}
        }
        self.sound(5);
        match b {
            Button::Pause => self.toggle(Mode::Paused),
            Button::Fast => self.toggle(Mode::Fast),
            Button::Fan => self.toggle(Mode::Fan),
            _ => {
                self.set_mode(Mode::Armed);
                if twice && self.active != 0 {
                    self.nuke = true;
                }
            }
        }
    }

    fn select(&mut self, n: usize) -> bool {
        if n >= 8 || self.skills[n] == 0 || self.counts[n] == 0 {
            return false;
        }
        self.set_mode(Mode::Normal);
        self.slot = n;
        self.sound(5);
        true
    }

    /// Start, last seconds, nuke and end (`$18e`).
    fn events(&mut self) {
        if self.minutes | self.seconds == 0
            || self.active == 0 && (self.nuke || self.lems.len() == self.total)
        {
            self.over = true;
            return;
        }
        if self.paused {
            return;
        }
        if self.nuke {
            while self.nuke_next < self.lems.len() {
                let mut l = self.lems[self.nuke_next];
                self.nuke_next += 1;
                if !l.gone() {
                    (l.nx, l.ny) = (l.x, l.y);
                    self.start_state(&mut l, 0x18, true);
                    self.lems[l.id] = l;
                    break;
                }
            }
            return;
        }
        self.frame_no += 1;
        if self.hatch_opens {
            for e in 0..self.entrances as u32 {
                let part = self.m.l(ENTRANCES + e * 8 + 4);
                let f = self.m.w(part + 6) + 1;
                if f == self.hatch_frames {
                    self.hatch_opens = false;
                    break;
                }
                self.m.set(part + 6, f);
                self.m.set(part + 4, self.m.w(part + 4) | 0x800);
            }
        }
        match self.frame_no {
            ..=8 => return,
            0xe => self.sound(12),
            0x1e => {
                self.hatch_opens = true;
                self.sound(if self.a.index == 2 { 0x19 } else { 8 });
            }
            0x2c => self.music = true,
            _ => {
                if core::mem::take(&mut self.last_seconds) && self.seconds <= 10 && self.minutes == 0 {
                    self.sound(7);
                }
            }
        }
    }

    /// Whether music is heard at a point.
    pub fn hears_music(&self, x: i16, y: i16) -> bool {
        self.cell(x, y) & MUSIC != 0
    }
}

impl Button {
    /// The button of the panel at a screen position.
    pub fn at((x, y): (i16, i16)) -> Option<Button> {
        if !(0..320).contains(&x) || !(PANEL..200).contains(&y) {
            return None;
        }
        Some(match (x >> 5, y - PANEL >= 20) {
            (n @ 0..=7, _) => Button::Skill(n as usize),
            (8, false) => Button::Pause,
            (8, true) => Button::Fan,
            (_, false) => Button::Nuke,
            (_, true) => Button::Fast,
        })
    }
}
