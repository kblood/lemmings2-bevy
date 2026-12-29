//! Slutningen, talisman-scenen og beskeden "Congratulations ...": spillets eget program (`Lemmings2`)
//! koeres i efterligningen fra resultatsidens knap "Award me!" og frem.

use crate::amiga::{Amiga, H, Picture, W};
use crate::convert::{SCREEN, BYTES, C64, COLOR, Converter, Frame};
use crate::dither::{Dither, Seen, Tuning, picture};
use std::path::Path;

/// Programmets variable (a5), resultaterne (120 gange reddede og medalje) og de steder, vi bruger.
pub const A5: u32 = 0x1_340e;
pub const RESULTS: u32 = 0xd_78a4;
pub const START_DONE: u32 = 0x8c; // alt er sat op; herefter kommer hovedmenuen
const AWARD: u32 = 0xdc2e; // resultatsiden, efter klik paa "Award me!"
const ENDING: u32 = 0x1_721c; // er alle baner klaret med 30 og guld? ellers beskeden
pub const CLICK: std::ops::Range<u32> = 0x14ee..0x14fa; // venter paa museknappen

pub struct Film {
    pub frames: Vec<Picture>,
    /// Rammer, hvor originalen venter paa et klik.
    pub waits: Vec<usize>,
    /// Saa mange linjer nede begynder billedet (vinduet aabner og lukker).
    pub tops: Vec<usize>,
    /// Rammen, hvor slutmelodien begynder.
    pub tune: usize,
}

/// Spillet, naar det er startet og skal til at vise hovedmenuen.
pub fn started() -> Amiga {
    let folder = l2_data::source::find_folder().expect("saet L2_DATA til mappen med spillet");
    let mut a = Amiga::game(folder).expect("Lemmings2");
    a.stop_at = Some(START_DONE);
    while a.pc() != START_DONE {
        assert!(a.frame < 5000, "spillet kom ikke i gang");
        step(&mut a);
    }
    a
}

pub fn step(a: &mut Amiga) -> Picture {
    a.run_frame().unwrap_or_else(|e| panic!("ramme {}: {e}", a.frame))
}

/// Alle 120 baner er klaret lige godt; koerer til `ENDING`; giver rammerne derfra, til programmet
/// er tilbage i en af sine menuer.
pub fn ending(saved: u16, medal: u16) -> Film {
    let mut a = started();
    for i in 0..120 {
        a.poke(RESULTS + i * 4, saved);
        a.poke(RESULTS + i * 4 + 2, medal);
    }
    a.poke(A5 + 0x14c, 11);
    a.poke(A5 + 0x120, 9);
    a.call(AWARD, START_DONE);
    a.stop_at = Some(ENDING);
    while a.pc() != ENDING {
        let at_click = CLICK.contains(&a.pc());
        a.mouse(at_click);
        step(&mut a);
        assert!(a.frame < 20000, "slutningen kom ikke");
    }
    a.stop_at = Some(START_DONE);
    a.mouse(false);
    let mut film = Film { frames: Vec::new(), waits: Vec::new(), tops: Vec::new(), tune: 0 };
    let mut held = 0;
    while a.pc() != START_DONE && film.frames.len() < 30000 {
        a.mouse(held > 0);
        held -= (held > 0) as u32;
        let p = step(&mut a);
        if film.tune == 0 && a.window_top() == 0 && !film.frames.is_empty() {
            film.tune = film.frames.len();
        }
        let black = p.pix.iter().all(|&i| p.colors[i as usize] == 0);
        if black && film.waits.is_empty() {
            film.frames.clear();
            film.tops.clear();
            film.tune = 0;
            continue;
        }
        film.frames.push(p);
        film.tops.push(a.window_top());
        if held == 0 && CLICK.contains(&a.pc()) {
            // siden skal have staaet et helt billede
            if film.waits.last().is_none_or(|&w| film.frames.len() - w > 20) {
                film.waits.push(film.frames.len() - 1);
            }
            held = 3;
        }
    }
    film
}


/// Spritenes tekst paa en side (se player.c): baand a syv sprites, hvert med to af tekstens linjer.
struct Text {
    color: u8,
    bands: Vec<[u8; 8]>,
    sprites: Vec<[u8; 63]>,
}

/// Foerste linje, hvor "Click Left Button" staar; den tegnes i bitmappen i de to nederste raekker.
const LABEL: usize = 189;
const LABEL_ROWS: u32 = 3 << 23;
const HALF: usize = W / 2;

fn colors(p: &Picture) -> Vec<u16> {
    p.pix.iter().map(|&i| p.colors[i as usize]).collect()
}

fn luma(c: u16) -> u32 {
    3 * (c >> 8 & 15) as u32 + 6 * (c >> 4 & 15) as u32 + (c & 15) as u32
}

fn text(src: &[u16], color: impl Fn(u16) -> u8) -> Text {
    let mut count = std::collections::BTreeMap::new();
    for y in 0..LABEL {
        for &c in src[y * W + HALF..(y + 1) * W].iter().filter(|&&c| c != 0) {
            *count.entry(c).or_insert(0u32) += 1;
        }
    }
    let main = count.iter().max_by_key(|e| e.1).map_or(0xfff, |e| *e.0);
    let mut t = Text { color: color(main), bands: Vec::new(), sprites: Vec::new() };
    for k in 0..8 {
        // spritens foerste linje: tekstlinjens oeverste er kun omridset
        let top = 24 * k + 1;
        let mut row = [[0u8; 63]; 7];
        for y in (top..top + 21).filter(|&y| y < LABEL) {
            for x in HALF..W {
                // bogstavernes moerke kant er kun skygge
                if luma(src[y * W + x]) * 2 > luma(main) {
                    let i = x - HALF;
                    row[i / 24][(y - top) * 3 + i % 24 / 8] |= 0x80 >> (i % 8);
                }
            }
        }
        if row.iter().flatten().all(|&b| b == 0) {
            continue;
        }
        let mut band = [0u8; 8];
        band[0] = (50 + top) as u8;
        for (i, s) in row.iter().enumerate() {
            let n = t.sprites.iter().position(|o| o == s).unwrap_or_else(|| {
                t.sprites.push(*s);
                t.sprites.len() - 1
            });
            band[i + 1] = 0x40 + n as u8;
        }
        t.bands.push(band);
    }
    assert!(!t.bands.is_empty() && t.sprites.len() <= 56, "{} sprites", t.sprites.len());
    t
}

const PALETTE: u8 = 1;
const WAIT: u8 = 2;
const TEXT: u8 = 4;
const SAME: u8 = 8;
const TEXT_OFF: u8 = 16;

/// Skiftet til hires over knappens raekker kan ikke ramme samme sted hver gang: teksten kan naa derned,
/// og dens sprites stjaeler tid. Cellernes oeverste linje faar derfor een farve, som er ens i begge tilstande,
/// og det samme gaelder de tomme celler til hoejre i raekken over, hvor skiftet begynder (player.c: text_irq).
fn seam(mut f: Frame) -> Frame {
    let row = LABEL_ROWS.trailing_zeros() as usize;
    for at in row * 40..row * 40 + 20 {
        if f.data[at * 8].count_ones() < 4 {
            f.data[at * 8..at * 8 + 8].iter_mut().for_each(|b| *b = !*b);
            f.data[SCREEN + at] = f.data[SCREEN + at].rotate_left(4);
        }
        f.data[at * 8] = 0xff;
        f.data[COLOR + at] = f.data[SCREEN + at] >> 4;
    }
    for at in row * 40 - 20..row * 40 {
        assert!(f.data[at * 8..at * 8 + 8] == [0; 8], "hoejre halvdel er ikke tom over knappens tekst");
        f.data[SCREEN + at] = f.background;
    }
    f
}

struct Encoder {
    data: Vec<u8>,
    shadow: [Vec<u8>; 2],
    color: Vec<u8>,
    /// den skaerm, der vises
    buffer: usize,
    since: usize,
    /// det viste, til proeven (ramme.py/tjek.py)
    shown: Vec<(usize, Vec<u8>)>,
}

impl Encoder {
    fn new() -> Encoder {
        Encoder {
            data: Vec::new(),
            shadow: [vec![0; COLOR], vec![0; COLOR]],
            color: vec![0; BYTES - COLOR],
            buffer: 0,
            since: 0,
            shown: Vec::new(),
        }
    }

    fn head(&mut self, n: usize, f: &Frame, flags: u8) {
        self.data.push((n - self.since).clamp(1, 255) as u8);
        self.since = n;
        self.data.push(f.background);
        self.data.extend_from_slice(&f.hires.to_le_bytes());
        self.data.push(flags);
    }

    /// Glem, hvad der staar paa skaermene: de naeste to billeder sendes hele.
    fn forget(&mut self, f: &Frame) {
        let other: Vec<u8> = f.data.iter().map(|b| !b).collect();
        self.shadow = [other[..COLOR].to_vec(), other[..COLOR].to_vec()];
        self.color = other[COLOR..].to_vec();
    }

    fn picture(&mut self, n: usize, f: &Frame, flags: u8, palette: &[[u8; 3]; 16], t: Option<&Text>) {
        self.head(n, f, flags | if t.is_some() { TEXT } else { 0 });
        if flags & PALETTE != 0 {
            self.data.extend(palette.iter().flatten());
        }
        self.buffer ^= 1;
        crate::encode::runs(&mut self.data, &mut self.shadow[self.buffer], &f.data[..COLOR], 0, self.buffer);
        if let Some(t) = t {
            assert!(t.sprites.len() <= 34, "teksten til begge skaerme: {} sprites", t.sprites.len());
            self.text(t);
        }
        let want = &f.data[COLOR..];
        let changed: Vec<usize> = (0..want.len()).filter(|&i| self.color[i] != want[i]).collect();
        let (at, end) = changed.first().map_or((0, 0), |&a| (a, changed[changed.len() - 1] + 1));
        self.data.extend_from_slice(&crate::encode::address(COLOR + at, 0).to_le_bytes());
        self.data.extend_from_slice(&((end - at) as u16).to_le_bytes());
        self.data.extend_from_slice(&want[at..end]);
        self.color.copy_from_slice(want);
    }

    fn text(&mut self, t: &Text) {
        self.data.extend([t.color, t.bands.len() as u8, t.sprites.len() as u8]);
        self.data.extend(t.bands.iter().flatten());
        for s in &t.sprites {
            self.data.extend_from_slice(s);
            self.data.push(0);
        }
    }

    fn show(&mut self, conv: &Converter, n: usize, f: &Frame, t: Option<&Text>) {
        let mut out = conv.numbers(f);
        for b in t.iter().flat_map(|t| &t.bands) {
            for i in 0..7 * 24 * 21 {
                let (x, y) = (i % 168, i / 168);
                let s = &t.unwrap().sprites[b[x / 24 + 1] as usize - 0x40];
                if s[y * 3 + x % 24 / 8] << (x % 8) & 0x80 != 0 {
                    out[(b[0] as usize - 50 + y) * W + HALF + x] = t.unwrap().color;
                }
            }
        }
        self.shown.push((n, out));
    }
}

pub struct Stream {
    pub data: Vec<u8>,
    /// hertil springer et tryk under filmen, og skaermen, der saa skal staa som den viste
    pub jump: u32,
    pub jump_buffer: u8,
    pub palette: [[u8; 3]; 16],
    pub shown: Vec<(usize, Vec<u8>)>,
}

/// Balloner, solnedgang og rulletekster til C64.
pub fn encode(film: &Film, own: bool) -> Stream {
    let conv = Converter::new();
    let first = film.waits[0];
    let palette = if own {
        // een palet til det hele: nogle billeder fra filmen, og siderne med de andre tekstfarver
        let mut all = Picture { pix: Vec::new(), colors: (0..4096).collect() };
        for n in (film.tune..first).step_by(40).chain(film.waits[..4].iter().copied()) {
            all.pix.extend(colors(&film.frames[n]));
        }
        conv.own(&all, None).rgb
    } else {
        C64
    };
    let d = Dither::new(&palette, if own { OWN } else { FIXED });
    let color = |c: u16| match d.nearest(c) {
        2 if !own => 10, // moerkeroed skrift kan ikke laeses paa sort
        n => n,
    };
    let mut seen = Seen::new();
    let mut e = Encoder::new();
    let pal = if own { PALETTE } else { 0 };

    // vinduet aabner: hele billedet flytter sig, teksten med
    for n in (0..film.tune).step_by(4) {
        let f = picture(&d, &colors(&film.frames[n]), 0, &mut seen);
        e.picture(n, &f, if n == 0 { pal } else { 0 }, &palette, None);
        e.show(&conv, n, &f, None);
    }
    seen.clear();
    // filmen; teksten i sprites. Venstre halvdel alene, og nederst knappens tekst
    let label = colors(&film.frames[first]);
    let left = |n: usize, with_label: bool| -> Vec<u16> {
        let mut s = colors(&film.frames[n]);
        for y in 0..H {
            for x in HALF..W {
                let c = label[y * W + x];
                s[y * W + x] = if with_label && y >= LABEL && luma(c) > 60 { 0xeb5 } else { 0 };
            }
        }
        s
    };
    let opening = text(&colors(&film.frames[film.tune]), color);
    let mut last: Option<Vec<u16>> = None;
    for n in film.tune + 1..first {
        let src = left(n, false);
        if last.as_ref() == Some(&src) || n - e.since < 4 {
            continue;
        }
        let f = seam(picture(&d, &src, LABEL_ROWS, &mut seen));
        e.picture(n, &f, 0, &palette, last.is_none().then_some(&opening));
        e.show(&conv, n, &f, Some(&opening));
        last = Some(src);
    }
    // foerste side ligger altid i bank 3, hvor der er plads til en hel sides sprites
    let f = seam(picture(&d, &left(first, true), LABEL_ROWS, &mut seen));
    if e.buffer == 1 {
        let before = seam(picture(&d, &left(first - 1, false), LABEL_ROWS, &mut seen));
        e.picture(first - 4, &before, 0, &palette, None);
        e.show(&conv, first - 4, &before, Some(&opening));
    }
    let (jump, jump_buffer) = (e.data.len() as u32, e.buffer as u8);
    e.forget(&f);
    // teksten i en post for sig: den er der allerede, medmindre der blev sprunget fra vinduets aabning
    e.picture(first, &f, pal, &palette, None);
    e.head(first, &f, SAME | WAIT | TEXT);
    e.text(&opening);
    e.show(&conv, first, &f, Some(&opening));
    for &n in &film.waits[1..] {
        let t = text(&colors(&film.frames[n]), color);
        e.since = n - 4;
        e.head(n, &f, SAME | WAIT | TEXT);
        e.text(&t);
        e.show(&conv, n, &f, Some(&t));
    }
    // vinduet lukker
    let end = *film.waits.last().unwrap();
    let start = (end..film.frames.len()).find(|&n| film.tops[n] > 0).expect("slutningen lukker ikke");
    e.since = start - 4;
    for n in (start..film.frames.len()).step_by(4) {
        let f = picture(&d, &colors(&film.frames[n]), 0, &mut seen);
        e.picture(n, &f, if n == start { TEXT_OFF } else { 0 }, &palette, None);
        e.show(&conv, n, &f, None);
    }
    e.data.push(0);
    Stream { data: e.data, jump, jump_buffer, palette, shown: e.shown }
}

/// Farvevalget er lavet ved at se paa proevebilleder.
const FIXED: Tuning = Tuning { gamma: 0.8, saturation: 1.8, chroma: 6.0, noise: 0.05, colors: !0 };
const OWN: Tuning = Tuning { gamma: 1.0, saturation: 1.0, chroma: 1.0, noise: 0.3, colors: !0 };

pub fn run(dir: &Path, player: &Path, out: &Path) {
    let film = ending(60, 3);
    println!("slutningen: {} rammer, melodien fra {}, {} sider", film.frames.len(), film.tune, film.waits.len());
    let sets = [encode(&film, false), encode(&film, true)];
    let mut file = crate::file(&std::fs::read(player).expect("afspilleren"), &[], &sets[0].data, &sets[1].data, crate::SCENE_SET);
    file[32] = 0x08;
    file[33..35].copy_from_slice(&(film.tune as u16).to_le_bytes());
    for (i, (name, s)) in ["fast", "egen"].into_iter().zip(&sets).enumerate() {
        file[36 + i * 4..39 + i * 4].copy_from_slice(&s.jump.to_le_bytes()[..3]);
        file[39 + i * 4] = s.jump_buffer;
        println!("  {name}: {} billeder, {} byte", s.shown.len(), s.data.len());
        let rgb = |k: usize| -> Vec<u8> { s.shown[k].1.iter().flat_map(|&c| s.palette[c as usize]).collect() };
        let some: Vec<Vec<u8>> = (0..s.shown.len()).step_by(8).map(rgb).collect();
        crate::sheet(&dir.join(format!("slut-{name}.png")), &some);
        let page = s.shown.iter().position(|p| p.0 == film.waits[2]).unwrap();
        crate::write_png(&dir.join(format!("slut-{name}-side.png")), W, H, &rgb(page));
        if std::env::var_os("L2_INTRO_DUMP").is_some() {
            let mut dump = Vec::new();
            for (n, pix) in &s.shown {
                dump.extend_from_slice(&(*n as u32).to_le_bytes());
                dump.extend(s.palette.iter().flatten());
                dump.extend_from_slice(pix);
            }
            std::fs::write(dir.join(format!("slut-{name}.dump")), dump).expect("dump");
        }
    }
    std::fs::write(out, &file).expect("slut.bin");
    println!("{}: {} byte", out.display(), file.len());
}
