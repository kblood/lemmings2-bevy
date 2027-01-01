//! Pictures of the screens around a level. They use the program's own tables and text scripts.

use crate::{art::{Art, draw}, canvas::Canvas, save::{LEVELS, Results, TRIBES}, text};
use l2_data::gfx::{self, Image, TribeCard};
use l2_sim::{Medal, Sim};

/// Program tables, as offsets.
const TARGETS_OF_TRIBES: usize = 0xf032;
const PIECES: usize = 0xefc6;
const SCENERY: usize = 0xef5a;
const TRIBE_OF_SECTOR: usize = 0xf026;

/// Line of the preview below which the lower palette counts: the map in the level's colours.
const PREVIEW_SPLIT: usize = 56;

fn script(art: &Art, out: &mut Canvas, at: usize) {
    run(art, out, art.prog.tail(at as u32), &[]);
}

/// Runs a script that starts with the number of its surface.
fn run(art: &Art, out: &mut Canvas, s: &[u8], numbers: &[u32]) {
    text::run(art, &mut out.px, s.get(1..).unwrap_or(&[]), numbers);
}

/// The first `n` bytes of a script, other text, and its end.
fn filled(art: &Art, at: usize, n: usize, text: &[u8]) -> Vec<u8> {
    let mut s = art.prog.bytes(at as u32, n).unwrap_or(&[]).to_vec();
    s.extend(text.iter().take_while(|c| **c != 0));
    s.push(0);
    s
}

fn page(art: &Art, palette: usize) -> Canvas {
    Canvas { px: art.menu_screen.clone(), palettes: vec![(0, art.palette(palette))], ..Default::default() }
}

/// `$d662`.
pub fn main(art: &Art) -> Canvas {
    let mut c = Canvas { px: art.main_screen.clone(), palettes: vec![(0, art.palette(0x4cc9c))], ..Default::default() };
    for i in 0..4 {
        draw(&mut c.px, &art.menu, 9, 2, 4 + i * 16, 180);
    }
    c
}

/// The world map: pieces of the talisman lie further inside the more levels their tribe has finished.
#[derive(Clone, Default)]
pub struct Map {
    dist: [i32; TRIBES],
    goal: [i32; TRIBES],
    scenery: [(i32, usize); 5],
}

impl Map {
    pub fn new(art: &Art, results: &Results) -> Map {
        let mut m = Map { dist: [0x46; TRIBES], ..Default::default() };
        for tribe in 0..TRIBES {
            m.goal[piece_of(art, tribe)] = 50 - 5 * results.done(tribe) as i32;
        }
        m
    }

    pub fn step(&mut self, art: &Art) {
        for (d, goal) in self.dist.iter_mut().zip(self.goal) {
            *d -= (*d != goal) as i32;
        }
        for (i, (wait, frame)) in self.scenery.iter_mut().enumerate() {
            let at = SCENERY + i * 12;
            *wait -= 1;
            if *wait < 0 {
                *wait = art.prog.u16((at + 6) as u32) as i32;
                *frame = (*frame + 1) % (art.prog.u16((at + 4) as u32) as usize).max(1);
            }
        }
    }

    pub fn draw(&self, art: &Art, mouse: (i16, i16)) -> Canvas {
        let mut c = self.ground(art);
        for (i, d) in self.dist.iter().enumerate() {
            let (x, y) = piece_at(art, i, *d);
            draw(&mut c.px, &art.world.sprites, 0, i, x, y);
        }
        name(art, &mut c, mouse);
        c
    }

    /// The map with its scenery, without the talisman and the name.
    pub fn ground(&self, art: &Art) -> Canvas {
        let (p, w) = (&art.prog, &art.world);
        let mut c = Canvas { px: w.screen.clone(), palettes: vec![(0, w.palette)], ..Default::default() };
        for (i, &(_, frame)) in self.scenery.iter().enumerate() {
            let at = SCENERY + i * 12;
            draw(&mut c.px, &w.sprites, i + 1, frame, p.u16(at as u32) as i32, p.u16((at + 2) as u32) as i32);
        }
        c
    }
}

/// The name of the tribe the pointer is on, on the sign at the bottom.
pub fn name(art: &Art, c: &mut Canvas, mouse: (i16, i16)) {
    let name = art.prog.bytes((0xf04a + sector(mouse) * 8) as u32, 8).unwrap_or(b"");
    run(art, c, &filled(art, 0xf0aa, 12, name), &[]);
}

/// Where piece `i` of the talisman is drawn at a distance from its place.
pub fn piece_at(art: &Art, i: usize, d: i32) -> (i32, i32) {
    let [x, y, vx, vy] = std::array::from_fn(|k| art.prog.s16((PIECES + i * 8 + k * 2) as u32) as i32);
    (x + (vx * d >> 8), y + (vy * d >> 8))
}

/// The piece that belongs to a tribe.
pub fn piece_of(art: &Art, tribe: usize) -> usize {
    art.prog.u16((TARGETS_OF_TRIBES + tribe * 2) as u32) as usize / 2 % TRIBES
}

/// Which of the twelve directions from the middle of the map a point lies in (`$eeb6`).
fn sector((x, y): (i16, i16)) -> usize {
    let x = if x == 160 { 1 } else { x as i32 - 160 };
    let y = y as i32 - 96;
    let steep = (y * 16 / x).abs();
    let pick = |near, far, [a, b, c]: [usize; 3]| if steep <= near { a } else if steep <= far { b } else { c };
    match (x < 0, y < 0) {
        (false, false) => pick(8, 0x14, [4, 5, 6]),
        (true, false) => pick(7, 0x16, [9, 8, 7]),
        (true, true) => pick(8, 0x1a, [10, 11, 0]),
        (false, true) => pick(7, 0x14, [3, 2, 1]),
    }
}

pub fn tribe_at(art: &Art, mouse: (i16, i16)) -> usize {
    art.prog.u8((TRIBE_OF_SECTOR + sector(mouse)) as u32) as usize % TRIBES
}

/// What the preview shows (`$d942`). `sim` is the level before its first pass.
pub fn preview(art: &Art, card: &TribeCard, results: &Results, tribe: usize, level: usize, sim: &Sim, frame: usize) -> Canvas {
    let mut c = page(art, 0x4cd48);
    let mut top = art.palette(0x4cd48);
    for (to, rgb) in top[16..].iter_mut().zip(&card.colours[16..]) {
        *to = rgb.iter().fold(0, |v, c| v << 4 | *c as u16 / 17);
    }
    let mut low = top;
    low[16..].copy_from_slice(&sim.a.style.colours);
    c.palettes = vec![(0, top), (PREVIEW_SPLIT, low)];

    c.px.blit(&card.picture, 240, 8);
    c.px.blit(&card.name, 144, 24);
    let l = &sim.level;
    run(art, &mut c, &filled(art, 0xea63, 11, format!("{:24}", l.title).as_bytes()), &[]);
    run(art, &mut c, &filled(art, 0xea87, 6, format!("Time {}:{:02}", l.minutes, l.seconds).as_bytes()), &[]);
    for i in 0..8 {
        let (id, y) = (l.skills[i] as usize, i as i32 * 25);
        if id == 0 {
            continue;
        }
        for (at, dy, words) in [(0xe6dc, 12, art.skill_name(id)), (0xe6f3, 1, format!("{:02}", l.counts[i]).as_bytes())] {
            let mut s = filled(art, at, 8, words);
            s[7] = (y + dy) as u8;
            run(art, &mut c, &s, &[]);
        }
        if l.counts[i] != 0 {
            draw(&mut c.px, &art.panel, 2, 2, 0, y);
            draw(&mut c.px, &art.panel, 1, id - 1, 0, y);
        }
    }
    minimap(sim, &mut c.px);
    let step = frame % 32 / 4;
    let (tens, ones) = (sim.total as i32 / 10, sim.total as i32 % 10);
    for i in 0..tens {
        draw(&mut c.px, &art.menu, 6, step, 0x8d + i * 8, 8);
    }
    for i in 0..ones {
        draw(&mut c.px, &art.menu, 7, step, 0x8d + tens * 8 + 5 + i * 6, 16);
    }
    let coin = match results.levels[tribe][level].1 {
        Medal::None => None,
        Medal::Bronze => Some((0xa4, 0x48)),
        Medal::Silver => Some((0xae, 0x46)),
        Medal::Gold => Some((0xa9, 0x42)),
    };
    if let Some((x, y)) = coin {
        draw(&mut c.px, &art.menu, 10, 0, 160, 64);
        draw(&mut c.px, &art.menu, 8, step, x, y);
    }
    if level > 0 {
        draw(&mut c.px, &art.menu, 9, 0, 160, 130);
    }
    if level + 1 < LEVELS && results.open(tribe, level + 1) {
        draw(&mut c.px, &art.menu, 9, 1, 288, 130);
    }
    c
}

/// Two pixels of every tile, for the part of the map the view can reach (`$e41c`, `$e670`).
pub fn minimap(sim: &Sim, out: &mut Image) {
    // The whole map; the frame is 22 bytes by 88 lines, and a byte holds four tiles.
    const WIDE: i32 = 22;
    let (cols, rows) = (sim.cols as i32, sim.rows as i32);
    let pixel = |x: i32, y: i32| {
        if !(0..cols).contains(&(x / 2)) || !(0..rows).contains(&y) {
            return 16;
        }
        let tile = sim.cells.get((y * cols + x / 2) as usize).unwrap_or(0) & 0x3ff;
        match sim.a.style.tiles.get(tile as usize) {
            Some(t) if tile != 0 => (0..4).fold(16, |v, p| v | ((t[p * 8 + 3] >> (7 - x % 2) & 1) as u8) << p),
            _ => 16,
        }
    };
    // `$e48a` centres the whole map and `$e578` takes off what the view cannot reach. Both count in bytes,
    // and the blitter drops an odd one.
    let (lo, hi) = (sim.level.min_scroll, sim.level.max_scroll);
    let (lo, hi) = ((lo.0 as i32, lo.1 as i32), (hi.0 as i32, hi.1 as i32));
    let wide = ((cols + 3) / 4) & !1;
    let left = lo.0 >> 7;
    let spare = ((cols + 3 - (hi.0 >> 4) - 20) >> 3).max(1) - 1;
    let words = wide / 2 - left - spare;
    let x = (18 + (WIDE - wide) / 2 + spare) & !1;
    let below = rows - ((hi.1 + 0xc0) >> 3);
    let top = lo.1 >> 3;
    let y = 64 + ((84 - rows) >> 1) + (below >> 1) + (top >> 1);
    let lines = rows - below - top;
    for r in 0..lines.max(0) {
        for c in 0..words.max(0) * 16 {
            let (tx, ty) = (x * 8 + c, y + r);
            if (0..out.w as i32).contains(&tx) && (0..out.h as i32).contains(&ty) {
                out.px[(ty * out.w as i32 + tx) as usize] = pixel(left * 16 + c, top + r);
            }
        }
    }
}

pub struct Outcome {
    pub total: usize,
    pub saved: usize,
    pub gold_loss: i16,
    pub medal: Medal,
    /// All ten levels of the tribe are finished.
    pub complete: bool,
}

/// Which of the program's fourteen comments fits (`$ddb8`).
pub fn comment(o: &Outcome) -> usize {
    let lost = o.total as i32 - o.saved as i32;
    match o.medal {
        Medal::None => 0,
        Medal::Gold => 14,
        // Where gold allows a loss this can reach the comments for bronze, as in the program. Below the
        // table, where it reads an address from its own text, no level can come (see the tests).
        Medal::Silver if lost - (o.gold_loss as i32) < 7 => (14 - lost).max(0) as usize,
        Medal::Silver => 7,
        Medal::Bronze => match lost - o.total as i32 / 2 {
            d if d < 6 => (7 - d) as usize,
            _ => 1,
        },
    }
}

/// `$dad6`.
pub fn result(art: &Art, o: &Outcome, frame: usize) -> Canvas {
    let mut c = page(art, 0x4cea8);
    if o.saved == 0 {
        script(art, &mut c, 0xe756);
        for x in [0x40, 0xc0] {
            draw(&mut c.px, &art.menu, 5, 0, x, 0x98);
        }
        script(art, &mut c, 0xea97);
        return c;
    }
    let mut s = filled(art, 0xe6fe, 5, art.prog.tail(0xe703));
    if o.saved == 1 && s.len() > 2 {
        let plural = s.len() - 2;
        s[plural] = b' ';
    }
    run(art, &mut c, &s, &[o.saved as u32]);
    script(art, &mut c, art.prog.u32((0xe71a + comment(o) * 4) as u32) as usize);
    for x in [0x20, 0x80, 0xe0] {
        draw(&mut c.px, &art.menu, 5, 0, x, 0x98);
    }
    script(art, &mut c, if o.complete { 0xeae6 } else { 0xeab7 });
    for i in 0..32 {
        let [x, y, anim, frame] = std::array::from_fn(|k| art.prog.s16((0xeb14 + i * 8 + k * 2) as u32) as i32);
        if x < 0 {
            break;
        }
        draw(&mut c.px, &art.menu, anim as usize, frame as usize, x, y);
    }
    let (x, y, anim) = match o.medal {
        Medal::Gold => (0x40, 0x2c, Some(3)),
        Medal::Silver => (0x55, 0x36, Some(4)),
        _ => (0x2b, 0x40, None),
    };
    for anim in [Some(0), anim].into_iter().flatten() {
        draw(&mut c.px, &art.menu, anim, frame.min(0x14), x, y);
    }
    c
}

/// Tribes of the four practice levels are named by the program's script.
#[derive(Clone, Default)]
pub struct Practice {
    pub skills: [u16; 8],
    pub slot: usize,
    /// Eight skills are chosen; the tribe is next.
    pub ready: bool,
}

impl Practice {
    /// The skill whose picture is at a point.
    pub fn skill_at((x, y): (i16, i16)) -> Option<u16> {
        let id = y / 24 * 10 + x / 32 + 1;
        ((0..120).contains(&y) && (0..320).contains(&x)).then_some(id as u16)
    }

    /// A click in the first step (`$15fee`).
    pub fn click(&mut self, at: (i16, i16)) {
        if let Some(id) = Practice::skill_at(at) {
            if !self.skills.contains(&id) {
                self.skills[self.slot] = id;
                self.slot = (self.slot + 1) % 8;
                self.ready = self.slot == 0;
            }
        } else if at.1 >= 0xaa && (32..288).contains(&at.0) {
            let slot = at.0 as usize / 32 - 1;
            if self.skills[slot] != 0 {
                self.slot = slot;
            }
        }
    }

    pub fn draw(&self, art: &Art, mouse: (i16, i16)) -> Canvas {
        let mut c = page(art, 0x4cee8);
        for i in 0..50 {
            draw(&mut c.px, &art.panel, 1, i, i as i32 % 10 * 32, i as i32 / 10 * 24);
        }
        if self.ready {
            script(art, &mut c, 0x161ba);
            script(art, &mut c, 0x1622d);
            for x in [8, 88, 168, 248] {
                draw(&mut c.px, &art.menu, 5, 0, x, 0xa8);
            }
            script(art, &mut c, 0x161de);
            return c;
        }
        for (i, &id) in self.skills.iter().enumerate() {
            let x = 32 + i as i32 * 32;
            draw(&mut c.px, &art.panel, 2, 0, x, 0xaa);
            if id != 0 {
                draw(&mut c.px, &art.panel, 1, id as usize - 1, x, 0xaa + 4);
            }
        }
        script(art, &mut c, 0x161ba);
        if let Some(id) = Practice::skill_at(mouse) {
            run(art, &mut c, &filled(art, 0x1624b, 7, art.skill_name(id as usize)), &[]);
        }
        for (i, half) in art.skill_frame.iter().enumerate() {
            c.sprite(half, 32 + self.slot as i32 * 32 + i as i32 * 16, 0xaa, 2);
        }
        c
    }
}

/// A few words in the panel's letters on a dark ground, over any screen: in the brightest and the darkest
/// colour it has on that line.
pub fn label(art: &Art, c: &mut Canvas, x: i32, y: i32, words: &str) {
    let Some((_, colours)) = c.palettes.iter().rev().find(|p| p.0 as i32 <= y) else { return };
    let light = |i: &usize| (0..12).step_by(4).map(|s| colours[*i] >> s & 15).sum::<u16>();
    // Those of the frame around a skill take turns.
    let steady = || (0..32).filter(|i| !(25..28).contains(i));
    let (Some(dark), Some(bright)) = (steady().min_by_key(light), steady().max_by_key(light)) else { return };
    c.px.blit(&Image::new(words.len() * 8 + 4, 12, dark as u8), x - 2, y - 2);
    let Some(ground) = art.panel_font.first().map(|space| space.px[0]) else { return };
    for (i, b) in words.bytes().enumerate() {
        if let Some(img) = (b as usize).checked_sub(32).and_then(|n| art.panel_font.get(n)) {
            c.px.blit_map(img, x + i as i32 * 8, y, |v| if v == ground { dark as u8 } else { bright as u8 });
        }
    }
}

/// A notice in the panel's letters, for errors.
pub fn notice(art: Option<&Art>, message: &str) -> Canvas {
    let mut c = Canvas::default();
    c.palettes = vec![(0, std::array::from_fn(|i| if i == 0 { 0 } else { 0xccc }))];
    if let Some(art) = art {
        for (i, line) in message.as_bytes().chunks(38).enumerate() {
            text::panel(art, &mut c.px, 8, 60 + i as i32 * 10, line);
        }
    }
    c
}

pub fn card(src: &dyn l2_data::source::Source, tribe: usize) -> l2_data::Result<TribeCard> {
    gfx::tribe_card(src, tribe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_direction_of_the_map_is_a_sector() {
        let mut seen = [false; 12];
        for x in 0..320 {
            for y in 0..200 {
                seen[sector((x, y))] = true;
            }
        }
        assert_eq!(seen, [true; 12]);
    }

    #[test]
    fn comments_stay_in_the_table() {
        for total in 1..=60 {
            for saved in 0..=total {
                for gold_loss in [0, 1, 5, 20] {
                    let medal = l2_sim::medal(total, saved, gold_loss);
                    let n = comment(&Outcome { total, saved, gold_loss, medal, complete: false });
                    let range = match medal {
                        Medal::None => 0..=0,
                        Medal::Bronze => 1..=6,
                        Medal::Silver => 0..=13,
                        Medal::Gold => 14..=14,
                    };
                    assert!(range.contains(&n), "{total} {saved} {gold_loss}: {n}");
                }
            }
        }
    }

    #[test]
    fn practice_takes_eight_different_skills() {
        let mut p = Practice::default();
        for x in [0, 0, 40, 70, 100, 130, 170, 200] {
            p.click((x, 5));
        }
        assert!(!p.ready && p.slot == 7);
        p.click((0, 0xb0));
        assert_eq!(p.slot, 7);
        p.click((319, 119));
        assert!(p.ready && p.skills == [1, 2, 3, 4, 5, 6, 7, 50]);
    }
}
