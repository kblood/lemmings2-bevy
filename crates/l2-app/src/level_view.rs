//! A level on the screen: the map, the lemmings, the panel and the pointer.

use crate::{art::{Art, draw}, canvas::{Canvas, H, Palette, W}, text};
use l2_data::gfx::{CLEAR, Image, SpriteBank};
use l2_sim::{Bank, Mode, PANEL, Sim, lem::{Lem, stat}, terrain::PLANE};

const VIEW: usize = PANEL as usize;

/// The map pixel under screen pixel (0, 0).
fn origin(sim: &Sim) -> (i32, i32) {
    (sim.scroll.0 as i32 + 16, sim.scroll.1 as i32 + 16)
}

/// The map with everything on it, without the pointer.
pub fn view(art: &Art, sim: &Sim) -> Image {
    let mut view = terrain(sim);
    let (ox, oy) = origin(sim);
    for (i, &from) in sim.paths.iter().enumerate() {
        let to = sim.paths.get(i + 1).map_or(sim.dots.len(), |&n| n);
        path(&mut view, sim, &sim.dots[from..to]);
    }
    if sim.mode != Mode::Fast {
        for l in sim.lems.iter().filter(|l| !l.gone() && l.state == 0x18 && l.stat & stat::HIDDEN != 0) {
            particles(art, &mut view, l, ox, oy);
        }
    }
    for &(x, y) in &sim.drops {
        let (x, y) = (x as i32 - ox, y as i32 - oy);
        if (0..W as i32).contains(&x) && (0..VIEW as i32).contains(&y) {
            view.px[y as usize * W + x as usize] |= 4;
        }
    }
    for s in &sim.sprites {
        let bank: &SpriteBank = if s.bank == Bank::Style { &sim.a.style.sprites } else { &art.common };
        draw(&mut view, bank, s.anim as usize, s.frame.max(0) as usize, s.x as i32 - ox, s.y as i32 - oy);
    }
    for b in sim.bobs.iter().filter(|b| b.anim >= 0 && b.frame >= 0) {
        draw(&mut view, &art.common, b.anim as usize, b.frame as usize, b.x as i32 - ox, b.y as i32 - oy);
    }
    for walkers in [true, false] {
        let shown = |l: &&Lem| !l.gone() || sim.leaving.contains(&l.id);
        for l in sim.lems.iter().filter(shown).filter(|l| (l.state == 0) == walkers) {
            lemming(art, &mut view, l, ox, oy);
        }
    }
    view
}

pub fn render(art: &Art, sim: &Sim, mouse: (i16, i16), fan_frame: usize, out: &mut Canvas) {
    // Drawn apart, so that nothing of the map reaches the panel.
    out.px.blit(&view(art, sim), 0, 0);
    panel(art, sim, &mut out.px);
    out.palettes = palettes(sim);
    let (sx, sy, frame) = match sim.mode {
        Mode::Normal => (sim.slot as i32 * 32, 10, &art.skill_frame),
        Mode::Paused => (256, 0, &art.button_frame),
        Mode::Fan => (256, 20, &art.button_frame),
        Mode::Armed => (288, 0, &art.button_frame),
        Mode::Fast => (288, 20, &art.button_frame),
    };
    for (i, half) in frame.iter().enumerate() {
        out.sprite(half, sx + i as i32 * 16, VIEW as i32 + sy, 2);
    }
    let p = &art.pointers;
    let pointer = match sim.mode {
        Mode::Fan => &p.fan[fan_frame % p.fan.len()],
        _ if sim.over_lemming() => &p.square,
        _ => &p.cross,
    };
    out.sprite(pointer, mouse.0 as i32 - 8, mouse.1 as i32 - 8, 0);
}

/// The map's bitplanes on the screen as colour numbers.
fn terrain(sim: &Sim) -> Image {
    let mut out = Image::new(W, VIEW, 0);
    let (ox, oy) = origin(sim);
    for (y, row) in out.px.chunks_exact_mut(W).enumerate() {
        let my = oy as usize + y;
        if my >= sim.rows * 8 {
            break;
        }
        for (x, v) in row.iter_mut().enumerate() {
            let mx = ox as usize + x;
            if mx >= sim.cols * 16 {
                break;
            }
            let (at, bit) = (my * sim.cols + mx / 16, 15 - mx % 16);
            *v = (0..4).fold(0, |v, p| v | (sim.shown[p * PLANE + at] >> bit & 1) << p) as u8;
        }
    }
    out
}

fn dot(view: &mut Image, x: i32, y: i32, v: u8) {
    if (0..view.w as i32).contains(&x) && (0..view.h as i32).contains(&y) {
        view.px[y as usize * view.w + x as usize] = v;
    }
}

/// A line or curve. The program notes when one is past the right or lower edge and looks again only
/// at a step further that way into the next 16 pixels (`$1d86`, `$1dd8`), so a path that comes in
/// over these edges stays invisible.
fn path(view: &mut Image, sim: &Sim, points: &[(i16, i16)]) {
    let (ox, oy) = origin(sim);
    let Some(&first) = points.first() else { return };
    let (mut x, mut y) = (first.0 - sim.scroll.0, first.1 - sim.scroll.1);
    let (mut right, mut below) = (x > 0x160, y > 0xc0);
    let mut last = first;
    for &at in points {
        let step = ((at.0 >> 4) - (last.0 >> 4), (at.1 >> 4) - (last.1 >> 4));
        (x, y) = (x + 16 * step.0, y + 16 * step.1);
        if step.0 > 0 {
            right = x > 0x160;
        }
        if step.1 > 0 {
            below = y > 0xc0;
        }
        if !right && !below {
            dot(view, at.0 as i32 - ox, at.1 as i32 - oy, 4);
        }
        last = at;
    }
}

/// Colours of the bits by their number from the end (`$11314`).
const BITS: [u8; 16] = [4, 2, 6, 7, 8, 9, 10, 11, 8, 9, 10, 11, 12, 13, 14, 15];

/// The bits of an exploding lemming (`$11278`).
fn particles(art: &Art, view: &mut Image, l: &Lem, ox: i32, oy: i32) {
    let at = 0x49f42 + (l.frame as usize - 0x10) * 0xa0;
    let Ok(table) = art.prog.bytes(at as u32, 0xa0) else { return };
    for (i, p) in table.chunks_exact(2).enumerate().filter(|(_, p)| p[0] != 0x80) {
        dot(view, l.x as i32 - ox + p[0] as i8 as i32, l.y as i32 - oy + p[1] as i8 as i32, BITS[(0x4f - i) & 15]);
    }
}

fn lemming(art: &Art, view: &mut Image, l: &Lem, ox: i32, oy: i32) {
    let left = l.dir < 0;
    // Lemmings with a permanent skill have hair and clothes swapped.
    let swap = |v: u8| if l.abil != 0 { v & !3 | (v & 1) << 1 | v >> 1 & 1 } else { v };
    if l.state == 0 {
        // Each frame is drawn for one place within 16 pixels, so the walk goes with the position.
        let x = l.x as i32 - 2;
        if let Some(img) = art.walker.get((x & 15) as usize + left as usize * 16) {
            view.blit_map(img, (x & !15) - ox, l.y as i32 - 10 - oy, swap);
        }
        return;
    }
    if l.stat & stat::HIDDEN != 0 {
        return;
    }
    let state = match l.state {
        0x87 => 0x1e,
        0x88 => 0x0d,
        s => s,
    };
    let Some(anim) = art.lemmings.get(state as usize) else { return };
    let frame = l.frame.max(0) as usize + if left { l.left.max(0) as usize / 4 } else { 0 };
    if let Some(img) = anim.frames.get(frame) {
        let (x, y) = ((l.x + l.hot_x) as i32 - ox, (l.y + l.hot_y) as i32 - oy);
        if l.stat & stat::COLOURFUL != 0 {
            view.blit_map(img, x, y, swap);
        } else {
            // The program leaves out the third plane, also of pictures that have one (`$10e24`).
            let two = |v: u8| if v == CLEAR || v & 3 == 0 { CLEAR } else { v & 3 };
            let px = img.px.iter().map(|&v| two(v)).collect();
            view.blit_map(&Image { w: img.w, h: img.h, px }, x, y, swap);
        }
    }
}

/// `$f5b4`.
fn panel(art: &Art, sim: &Sim, out: &mut Image) {
    let top = VIEW as i32;
    out.blit(&Image::new(W, H - VIEW, 15), 0, top);
    let p = &art.prog;
    for i in 0..19 {
        let [x, y, anim, frame] = std::array::from_fn(|k| p.s16((0xfcba + i * 8 + k * 2) as u32).max(0) as usize);
        draw(out, &art.panel, anim, frame, x as i32, top + y as i32);
    }
    for (i, (&id, &n)) in sim.skills.iter().zip(&sim.counts).enumerate() {
        let x = i as i32 * 32;
        if id != 0 {
            draw(out, &art.panel, 1, id as usize - 1, x, top + 14);
        }
        if n != 0 || sim.level.counts[i] != 0 {
            count(art, out, n.clamp(0, 99) as usize, x, top + 12);
        }
    }
    let name = match sim.skills[sim.slot] {
        0 => p.bytes(0xfc90, 14).unwrap_or(b""),
        id => art.skill_name(id as usize),
    };
    text::panel(art, out, 0, top + 1, name);
    let mut number = |x: i32, s: String| text::panel(art, out, x * 8, top + 1, s.as_bytes());
    number(0x12, format!("{:02}", sim.alive.max(0)));
    number(0x17, format!("{:02}", sim.saved));
    number(0x1c, format!("{}:{:02}", sim.minutes.max(0), sim.seconds.max(0)));
}

/// Two digits over their ground, which shows where the digits' third plane is clear (`$f6f6`).
fn count(art: &Art, out: &mut Image, n: usize, x: i32, y: i32) {
    let [ground, tens, ones] = [0, 1 + n / 10, 11 + n % 10].map(|i| &art.digits[i]);
    let px = ground.px.iter().zip(&tens.px).zip(&ones.px);
    let px = px.map(|((g, t), o)| if (t | o) & 4 == 0 { g | t | o } else { t | o }).collect();
    out.blit(&Image { w: ground.w, h: ground.h, px }, x, y);
}

fn palettes(sim: &Sim) -> Vec<(usize, Palette)> {
    let p = &sim.a.prog;
    let mut view = [0; 32];
    view[..16].copy_from_slice(&sim.a.style.colours);
    for (i, c) in view[16..].iter_mut().enumerate() {
        *c = p.u16((0x4ccfc + i * 2) as u32);
    }
    // The frame around the selected button is made of three colours that take turns (`$232`).
    let turn = if sim.frame_no > 8 { (sim.frame_no - 8) as usize % 3 } else { 0 };
    view[25..28].rotate_right(turn);
    let mut panel = view;
    panel[0] = 0;
    panel[15] = p.u16(0x4cd2a);
    for i in 2..15 {
        panel[i] = p.u16((0x4cd2c + (i - 2) * 2) as u32);
    }
    panel[1] = p.u16(0x4cd46);
    vec![(0, view), (VIEW, panel)]
}
