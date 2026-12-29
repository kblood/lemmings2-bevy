//! What is shown when a tribe's piece of the talisman is awarded, and when all twelve are of gold. Both
//! are translated from the program (`$16e0e`, `$1721c`), which draws them with its own routines; the
//! intro is a program of its own and is run as one (`l2-amiga`).

use crate::{
    art::{Art, palette_at},
    canvas::{Canvas, Fade, H, Palette, W},
    front::{Cue, Tune},
    menus,
    save::{Results, TRIBES},
    text,
};
use l2_data::{Result, anim::Anim, gfx::{self, Image, SpriteBank}, source::Source};
use l2_sim::Medal;

/// Place and way of each piece of the talisman in the award scene, as on the map.
const PIECES: usize = 0x17112;
const PALETTE: usize = 0x171cc;
/// Bronze; silver and gold follow.
const FX_MEDAL: i16 = 0x36;
/// The pieces fly in from this many steps away.
const FAR: i32 = 0x50;
/// The last text of the ending's film, and the table of the pages after it.
const PROMPT: usize = 0x18835;
const PAGES: usize = 0x17824;
const CAPTION: usize = 0x17874;
/// The text for a talisman that is whole, but not of gold.
const BRAVE: usize = 0x18854;

/// The medal a tribe's piece is made of: the worst of its ten.
pub fn piece_medal(r: &Results, tribe: usize) -> Medal {
    let all = r.levels[tribe].iter().map(|l| if l.0 == 0 { Medal::None } else { l.1 });
    all.min_by_key(|m| *m as u8).unwrap_or(Medal::None)
}

/// Every level of every tribe is finished (`$3a2`).
pub fn whole(r: &Results) -> bool {
    r.levels.iter().flatten().all(|l| l.0 > 0)
}

/// Gold everywhere, with half of a tribe left everywhere: the ending is shown (`$1721c`).
pub fn perfect(r: &Results) -> bool {
    r.levels.iter().flatten().all(|l| l.0 >= 30 && l.1 == Medal::Gold)
}

/// The pieces won before lie down one by one, and the new one flies to its place.
pub struct Award {
    bank: SpriteBank,
    /// The ground with the pieces that lie already.
    ground: Image,
    shown: Image,
    palette: Palette,
    /// Steps of the fade that a piece begins with.
    fade: u16,
    /// Pieces still to lie down, the next one last.
    old: Vec<(usize, usize)>,
    /// The new piece and its medal; `None` can happen only with the four corners.
    new: (usize, Option<usize>),
    state: Step,
}

#[derive(Clone, Copy, PartialEq)]
enum Step {
    /// The next old piece, or the new one.
    Next,
    /// A piece appears; ticks.
    Appear(usize, usize, u16),
    /// It lies there in its medal's colours.
    Rest(u16),
    /// The new piece comes next. With no other piece the ground first comes up from black; ticks.
    Ready(bool, u16),
    /// The new piece is this far away; ticks.
    Fly(i32, u16),
    Lies,
}

impl Award {
    pub fn load(src: &dyn Source, art: &Art, r: &Results, tribe: usize) -> Result<Award> {
        let mut pieces = src.load("graphics/talisman.dat")?;
        let ground = src.load("graphics/TalBack.dat")?;
        // The program loads the ground just below the pieces, and it is 64 bytes too long: a few pixels
        // at the top of the first piece are lost. The header is no longer needed by then.
        if let (Some(to), Some(from)) = (pieces.get_mut(0x14..0x40), ground.get(40_000 + 0x14..40_000 + 0x40)) {
            to.copy_from_slice(from);
        }
        let bank = SpriteBank::parse(&pieces)?;
        let ground = gfx::screen(&ground, 0)?;
        let mut old = Vec::new();
        for t in (0..TRIBES).filter(|t| *t != tribe) {
            if let Some(m) = (piece_medal(r, t) as usize).checked_sub(1) {
                old.push((menus::piece_of(art, t), m));
            }
        }
        old.sort_by(|a, b| b.cmp(a));
        let new = (menus::piece_of(art, tribe), (piece_medal(r, tribe) as usize).checked_sub(1));
        let palette = art.palette(PALETTE);
        Ok(Award { bank, shown: ground.clone(), ground, palette, fade: 0, old, new, state: Step::Ready(true, 0) }.first())
    }

    fn first(mut self) -> Award {
        if !self.old.is_empty() {
            self.state = Step::Next;
        }
        self
    }

    /// A piece with its place and way.
    fn piece(&self, art: &Art, out: &mut Image, i: usize, group: usize, far: i32) {
        let [x, y, vx, vy] = std::array::from_fn(|k| art.prog.s16((PIECES + i * 8 + k * 2) as u32) as i32);
        if let Some(f) = self.bank.frame(0, i) {
            let (x, y) = (x + ((vx * far) >> 8) + f.dx as i32, y + ((vy * far) >> 8) + f.dy as i32);
            // The pictures have eight colours; the medal says which eight (`$17038`).
            out.blit_map(&f.image, x, y, |v| if v & 7 == 0 { 0 } else { v & 7 | (group as u8) << 3 });
        }
    }

    /// 1/50 s. True when the scene is over.
    pub fn tick(&mut self, art: &Art, click: bool, cues: &mut Vec<Cue>) -> bool {
        self.state = match self.state {
            Step::Next => match self.old.pop() {
                Some((i, m)) => {
                    cues.push(Cue::Effect(FX_MEDAL + m as i16));
                    // Colours 24-31 come up from black to those of the medal.
                    self.palette[24] = 0;
                    self.palette.copy_within(m * 8 + 1..m * 8 + 8, 25);
                    let mut c = self.ground.clone();
                    self.piece(art, &mut c, i, 3, 0);
                    self.shown = c;
                    self.fade = 0;
                    Step::Appear(i, m, 0)
                }
                None => Step::Ready(false, 0),
            },
            Step::Ready(alone, t) if t < 33 => {
                self.fade = t / 2;
                Step::Ready(alone, t + 1)
            }
            Step::Ready(..) => {
                let mut c = self.ground.clone();
                self.piece(art, &mut c, self.new.0, self.new.1.unwrap_or(3), FAR);
                self.shown = c;
                Step::Fly(FAR, 0)
            }
            Step::Appear(i, m, t) => {
                self.fade = t / 2;
                if t < 33 {
                    Step::Appear(i, m, t + 1)
                } else {
                    let mut c = std::mem::take(&mut self.ground);
                    self.piece(art, &mut c, i, m, 0);
                    self.shown = c.clone();
                    self.ground = c;
                    Step::Rest(0)
                }
            }
            Step::Rest(t) if t < 50 => Step::Rest(t + 1),
            Step::Rest(_) => return self.tick_next(art, click, cues),
            Step::Fly(far, 0) => Step::Fly(far, 1),
            Step::Fly(0, _) => {
                cues.push(Cue::Effect(FX_MEDAL + self.new.1.map_or(-1, |m| m as i16)));
                Step::Lies
            }
            Step::Fly(far, _) => {
                let mut c = self.ground.clone();
                self.piece(art, &mut c, self.new.0, self.new.1.unwrap_or(3), far - 1);
                self.shown = c;
                Step::Fly(far - 1, 0)
            }
            Step::Lies => return click,
        };
        false
    }

    fn tick_next(&mut self, art: &Art, click: bool, cues: &mut Vec<Cue>) -> bool {
        self.state = Step::Next;
        self.tick(art, click, cues)
    }

    pub fn draw(&self) -> Canvas {
        let mut p = self.palette;
        let from = match self.state {
            Step::Appear(..) => 24,
            Step::Ready(true, _) => 0,
            _ => 32,
        };
        for c in &mut p[from..] {
            *c = Fade::In(self.fade).apply(*c);
        }
        Canvas { px: self.shown.clone(), palettes: vec![(0, p)], ..Default::default() }
    }
}

/// The film of the lemmings leaving, and the pages of the credits.
pub struct Ending {
    film: Anim,
    palette: Palette,
    /// The picture on screen and the one before it, which is drawn over next.
    shown: Image,
    back: Image,
    part: Part,
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    /// The window opens by a line up and down; ticks.
    Open(usize),
    /// Picture and ticks.
    Film(usize, u16),
    /// The next page, and the ticks since the last came.
    Page(usize, u16),
    Close(usize),
}

impl Ending {
    pub fn load(src: &dyn Source, art: &Art) -> Result<Ending> {
        let film = Anim::parse(src.load("endseq.dat")?)?;
        let mut palette = [0; 32];
        palette.copy_from_slice(&film.colours);
        let none = Image::new(W, H, 0);
        let mut shown = film.frame(0, &none, &none)?;
        page(art, &mut shown, CAPTION, true);
        Ok(Ending { back: none, film, palette, shown, part: Part::Open(0) })
    }

    /// Draws into the hidden picture and shows it.
    fn turn(&mut self, draw: impl FnOnce(&mut Image)) {
        draw(&mut self.back);
        std::mem::swap(&mut self.back, &mut self.shown);
    }

    /// 1/50 s. `held` is the left button. True when the ending is over.
    pub fn tick(&mut self, art: &Art, held: bool, cues: &mut Vec<Cue>) -> Result<bool> {
        self.part = match self.part {
            Part::Open(100) => {
                cues.push(Cue::Music(Some(Tune::End)));
                Part::Film(0, 0)
            }
            Part::Open(n) => Part::Open(n + 1),
            // The program waits five refreshes for each picture.
            Part::Film(n, t) if t < 4 => Part::Film(n, t + 1),
            Part::Film(n, _) if n + 1 < self.film.frames => {
                let next = self.film.frame(n + 1, &self.shown, &self.back)?;
                self.turn(|b| *b = next);
                Part::Film(n + 1, 0)
            }
            Part::Film(..) => {
                self.turn(|b| page(art, b, PROMPT, false));
                Part::Page(0, 41)
            }
            Part::Page(n, t) if t < 41 || !held => Part::Page(n, (t + 1).min(41)),
            Part::Page(n, _) => match art.prog.u32((PAGES + n * 4) as u32) as usize {
                0 => Part::Close(0),
                at => {
                    self.turn(|b| page(art, b, at, true));
                    Part::Page(n + 1, 0)
                }
            },
            Part::Close(100) => {
                cues.push(Cue::Music(None));
                return Ok(true);
            }
            Part::Close(n) => Part::Close(n + 1),
        };
        Ok(false)
    }

    pub fn draw(&self) -> Canvas {
        let open = match self.part {
            Part::Open(n) => n,
            Part::Close(n) => 100 - n,
            _ => 100,
        };
        // The picture hangs from the upper edge of its window.
        let mut px = Image::new(W, H, 0);
        px.px[(100 - open) * W..(100 + open) * W].copy_from_slice(&self.shown.px[..2 * open * W]);
        Canvas { px, palettes: vec![(0, self.palette)], ham: true, ..Default::default() }
    }
}

/// A text in the right half of the ending's picture, on black if asked.
fn page(art: &Art, out: &mut Image, script: usize, clear: bool) {
    if clear {
        out.blit(&Image::new(W / 2, H, 0), W as i32 / 2, 0);
    }
    text::run(art, out, art.prog.tail(script as u32 + 1), &[]);
}

/// "A brave attempt": all levels are finished, but not well enough for the ending.
pub fn brave(art: &Art) -> Canvas {
    let mut c = Canvas { px: art.menu_screen.clone(), palettes: vec![(0, art.palette(0x4cea8))], ..Default::default() };
    text::run(art, &mut c.px, art.prog.tail(BRAVE as u32 + 1), &[]);
    c
}

/// The publisher's logo, which the disk's loader shows between the intro and the game.
pub fn logo(src: &dyn Source) -> Result<Canvas> {
    let d = src.load("psygnosis")?;
    Ok(Canvas { px: gfx::screen(&d, 64)?, palettes: vec![(0, palette_at(&d, 0)?)], ..Default::default() })
}
