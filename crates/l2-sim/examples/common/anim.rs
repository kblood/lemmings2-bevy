//! Objekternes billeder til C64 (c64/common/anim.s): animerede celler, regnet
//! om til multicolour med fast farve-RAM pr. tegn, og sprites, der flytter sig
//! (gyngeled, kanonloeb, katapulter), som lemmingbilleder.
use super::{C64, Mc, dist, lab, near, sprite};
use l2_data::gfx::CLEAR;
use l2_sim::{Sim, Sprite, mem::*};
use std::collections::HashMap;

/// "L2AN", antal (u8), felternes bank, tabellens adresse (u24), listernes bank.
pub const HEAD: usize = 0x30c00;
const RUNS: u16 = 0x1000;
const SPRITE: u16 = 0x2000;
const COMMON: u16 = 0x4000;
const BITS_ONLY: u16 = 0x8000;
const FREE: u8 = 0;
const MOVED: u8 = 1;
const RECORD: u8 = 2;
const HATCH: u8 = 3;
const BOB: u8 = 0x80;

pub struct Anims {
    pub head: [u8; 10],
    /// hvor `data` skal ligge i REU'en: lemmingbillederne maa naa hertil
    pub at: usize,
    pub data: Vec<u8>,
}

/// Et objekts del.
struct Part {
    kind: i16,
    linked: bool,
    at: u32,
    x: i32,
    y: i32,
    g: u16,
}

fn parts(s: &Sim) -> Vec<Part> {
    let links: Vec<u32> = (0..64).map(|i| s.m.l(LINKS + i * 6)).filter(|&r| r != 0).collect();
    let mut out = Vec::new();
    let mut r = OBJECTS;
    while s.m.w(r) != 0 {
        for i in 0..s.m.w(r) as u32 {
            let p = r + 0x16 + i * 8;
            let g = s.m.u(p + 4);
            if g != BITS_ONLY {
                let [x, y] = [0, 2].map(|k| s.m.w(p + k));
                out.push(Part { kind: s.m.w(r + 4), linked: links.contains(&r), at: p, x: x as i32, y: y as i32, g });
            }
        }
        r += s.m.u(r + 2) as u32;
    }
    out
}

/// Sprites, der skifter sted med musen (kanoner og katapulter, art 1 og 7).
fn movable(p: &Part) -> bool {
    matches!(p.kind, 1 | 7) && p.g & (SPRITE | COMMON) == SPRITE
}

/// Tegnes spriten af C64'en selv hver gang (og derfor ikke i banebilledet)?
pub fn moves(s: &Sim, sp: &Sprite) -> bool {
    parts(s).iter().any(|p| movable(p) && (p.x, p.y) == (sp.x as i32, sp.y as i32) && p.g & 0xff == sp.anim)
}

/// Et billede fra stilens sprites i banebilledet (farvenumre).
pub fn blit(s: &Sim, img: &mut [u8], anim: usize, frame: usize, x: i16, y: i16) {
    let Some(f) = s.a.style.sprites.frame(anim, frame) else { return };
    let (w, h) = ((s.cols * 16) as i32, (s.rows * 8) as i32);
    let (left, top) = (x as i32 + f.dx as i32, y as i32 + f.dy as i32);
    for (i, &v) in f.image.px.iter().enumerate() {
        let (x, y) = (left + (i % f.image.w) as i32, top + (i / f.image.w) as i32);
        if v != CLEAR && (0..w).contains(&x) && (0..h).contains(&y) {
            img[(y * w + x) as usize] = v;
        }
    }
}

/// En celle paa 16x8 punkter med en tilstand (farvenumre) pr. billede.
struct Cell {
    col: usize,
    row: usize,
    mode: u8,
    rec: u16,
    frames: Vec<[u8; 128]>,
}

/// Afstandene fra et tegns 32 punkter til de 16 farver.
type Dists = [[f32; 16]; 32];

/// `by_line`: stammens farvetabel er i brug; saa blandes de to punkter ikke, men
/// faar hver to linjer, ligesom i banebilledet (c64-gfx).
fn dists(px: &[u8; 128], half: usize, colours: &[[f32; 3]; 16], by_line: bool) -> Dists {
    let c64 = C64.map(|c| lab(c.map(f32::from)));
    std::array::from_fn(|i| {
        let (x, y) = (half * 8 + i % 4 * 2, i / 4);
        let [a, b] = [0, 1].map(|k| colours[px[y * 16 + x + k] as usize]);
        let p = lab(match by_line {
            _ if super::own_colours() => super::egne::halve([0, 1].map(|k| px[y * 16 + x + k]), colours),
            true => [a, b][y >> 1 & 1],
            false => [0, 1, 2].map(|k| (a[k] + b[k]) / 2.0),
        });
        c64.map(|c| dist(p, c))
    })
}

/// Det bedste par til skaerm-RAM, naar baggrunden og farve-RAM ligger fast.
fn pair(d: &Dists, bg: usize, third: usize, pick: &[usize]) -> (f32, usize, usize) {
    let mut best = (f32::MAX, 0, 0);
    for (i, &a) in pick.iter().enumerate() {
        for &b in &pick[i..] {
            let e: f32 = d.iter().map(|d| d[bg].min(d[third]).min(d[a]).min(d[b])).sum();
            if e < best.0 {
                best = (e, a, b);
            }
        }
    }
    best
}

/// Et tegns farve-RAM, faelles for alle billeder, og pr. billede 8 byte bitmap
/// og skaerm-byten.
fn chars(frames: &[Dists], bg: usize, lem: [usize; 3], fixed: Option<usize>) -> (usize, Vec<([u8; 8], u8)>) {
    let mut pick = vec![lem[2]];
    for d in frames.iter().flatten() {
        let c = (0..16).min_by(|&a, &b| d[a].total_cmp(&d[b])).unwrap();
        if c != bg && !pick.contains(&c) {
            pick.push(c);
        }
    }
    let third = fixed.unwrap_or_else(|| {
        let cost = |c| frames.iter().map(|d| pair(d, bg, c, &pick).0).sum::<f32>();
        *pick.iter().min_by(|&&a, &&b| cost(a).total_cmp(&cost(b))).unwrap()
    });
    let out = frames
        .iter()
        .map(|d| {
            let (_, a, b) = pair(d, bg, third, &pick);
            // ubrugte pladser faar lemmingens farve, ellers den naermeste
            let used = |c: usize| {
                d.iter().any(|d| [bg, third, a, b].into_iter().min_by(|&i, &j| d[i].total_cmp(&d[j])) == Some(c)) && c != bg && c != third
            };
            let c64 = C64.map(|c| lab(c.map(f32::from)));
            let far = |x: usize, y: usize| dist(c64[x], c64[y]);
            let (hi, lo) = match (used(a), used(b) && a != b) {
                (true, true) if far(a, lem[0]) + far(b, lem[1]) <= far(b, lem[0]) + far(a, lem[1]) => (a, b),
                (true, true) => (b, a),
                (true, false) if far(a, lem[0]) <= far(a, lem[1]) => (a, lem[1]),
                (true, false) => (lem[0], a),
                (false, true) if far(b, lem[0]) <= far(b, lem[1]) => (b, lem[1]),
                (false, true) => (lem[0], b),
                _ => (lem[0], lem[1]),
            };
            let four = [bg, hi, lo, third];
            let bitmap = std::array::from_fn(|y| {
                (0..4).fold(0u8, |v, x| {
                    let d = &d[y * 4 + x];
                    v << 2 | (0..4).min_by(|&i, &j| d[four[i]].total_cmp(&d[four[j]])).unwrap() as u8
                })
            });
            (bitmap, (hi << 4 | lo) as u8)
        })
        .collect();
    (third, out)
}

fn cell_of(img: &[u8], w: usize, col: usize, row: usize) -> [u8; 128] {
    std::array::from_fn(|i| img[(row * 8 + i / 16) * w + col * 16 + i % 16])
}

/// `under` er banen uden sprites, `img` med de faste; `mc` faar de animerede
/// cellers tegn skrevet om. `colours` er banens 16 farver, som de vises (se
/// `dists` om `by_line`). `end` er enden af lemmingernes omraade.
#[allow(clippy::too_many_arguments)]
pub(super) fn build(s: &Sim, under: &[u8], img: &[u8], mc: &mut Mc, colours: [[f32; 3]; 16], by_line: bool, bg: usize, lem: [usize; 3], end: usize) -> Anims {
    let parts = parts(s);
    // objects.s taeller de linkede dele, naar banen har en link af dens arter
    let objects = (0..64).any(|i| s.m.l(LINKS + i * 6) != 0 && matches!(s.m.w(LINKS + i * 6 + 4), 1 | 2 | 4..=12));
    let classic = s.a.index == 0;
    let mode = |p: &Part| {
        let runs = p.g & RUNS != 0;
        match () {
            _ if p.kind == 2 && !runs => Some(HATCH),
            // gyngens maaler og dens loebende dele
            _ if p.kind == 0 => Some(if runs && !(p.linked && objects) { FREE } else { RECORD }),
            _ if runs && p.linked && (objects || classic) => Some(RECORD),
            _ if runs => Some(FREE),
            _ if p.linked => Some(MOVED),
            _ => None,
        }
    };
    let (w, cols, rows) = (s.cols * 16, s.cols, s.rows);
    let mut cells: Vec<Cell> = Vec::new();
    for p in &parts {
        let Some(mode) = mode(p) else { continue };
        let rec = (p.at + 6 - OBJECTS) as u16;
        let anim = (p.g & 0xff) as usize;
        if p.g & SPRITE == 0 {
            let Some(a) = s.a.style.anims.get(anim) else { continue };
            for k in 0..a.w * a.h {
                let c = (p.y >> 3) as i64 * cols as i64 + (k / a.w * cols) as i64 + (p.x >> 4) as i64 + (k % a.w) as i64;
                if c < 0 || c as usize >= cols * rows {
                    continue;
                }
                let (col, row) = (c as usize % cols, c as usize / cols);
                let now = cell_of(img, w, col, row);
                let frames: Vec<[u8; 128]> = a
                    .frames
                    .iter()
                    .map(|f| {
                        let t = s.a.style.tiles.get(f[k] as usize).copied().unwrap_or([0; 32]);
                        std::array::from_fn(|i| {
                            let (x, y) = (i % 16, i / 16);
                            // faste sprites bliver liggende oven paa feltet
                            if now[i] != under[(row * 8 + y) * w + col * 16 + x] {
                                return now[i];
                            }
                            (0..4).fold(0, |v, b| v | ((t[b * 8 + y] >> (15 - x) & 1) as u8) << b)
                        })
                    })
                    .collect();
                if frames.iter().all(|f| *f == now) {
                    continue;
                }
                cells.push(Cell { col, row, mode, rec, frames });
            }
        } else if p.g & COMMON == 0 && !movable(p) {
            // en sprite, der animeres paa stedet: tegnet ind i banen pr. billede
            let n = s.a.style.sprites.anims.get(anim).map_or(0, Vec::len);
            let pictures: Vec<Vec<u8>> = (0..n)
                .map(|f| {
                    let mut v = under.to_vec();
                    blit(s, &mut v, anim, f, p.x as i16, p.y as i16);
                    v
                })
                .collect();
            for row in 0..rows {
                for col in 0..cols {
                    let bare = cell_of(under, w, col, row);
                    let frames: Vec<[u8; 128]> = pictures.iter().map(|v| cell_of(v, w, col, row)).collect();
                    if frames.iter().any(|f| *f != bare) {
                        cells.push(Cell { col, row, mode, rec, frames });
                    }
                }
            }
        }
    }

    // Tegnene: farve-RAM vaelges en gang pr. tegn paa banen, ud fra alle billeder.
    let mut dists_at: HashMap<usize, Vec<Dists>> = HashMap::new();
    for c in &cells {
        for half in 0..2 {
            let at = c.row * cols * 2 + c.col * 2 + half;
            let v = dists_at.entry(at).or_default();
            // en del, der kun sjaeldent loeber, skal passe, naar den staar stille
            let idle = if c.mode == FREE { 1 } else { c.frames.len() };
            let still = dists(&cell_of(img, w, c.col, c.row), half, &colours, by_line);
            v.extend(std::iter::repeat_n(still, idle));
            v.extend(c.frames.iter().map(|f| dists(f, half, &colours, by_line)));
        }
    }
    let mut third: HashMap<usize, usize> = HashMap::new();
    for (&at, frames) in &dists_at {
        let (c, out) = chars(frames, bg, lem, None);
        third.insert(at, c);
        // banebilledet faar samme farve-RAM (listens foerste er banebilledet)
        mc.bitmap[at * 8..at * 8 + 8].copy_from_slice(&out[0].0);
        mc.screen[at] = out[0].1;
        mc.colour[at] = c as u8;
    }

    let mut blobs: Vec<u8> = Vec::new();
    let mut seen: HashMap<[u8; 18], u16> = HashMap::new();
    // tabellens poster; billedlisterne og spriternes poster ligger i `lists`,
    // og deres adresser rettes til sidst
    let mut table: Vec<[u8; 10]> = Vec::new();
    let mut lists: Vec<u8> = Vec::new();
    for c in &cells {
        let n = c.frames.len();
        assert!(n >= 1 && n <= if c.mode == FREE { 32 } else { 64 }, "{n} billeder");
        let at = (c.row * 40 + c.col * 2) as u16;
        let list = lists.len() as u16;
        let mut e = [(c.col * 2) as u8, c.row as u8, c.mode, n as u8, 0, 0, 0, 0, 0, 0];
        e[4..6].copy_from_slice(&at.to_le_bytes());
        e[6..8].copy_from_slice(&c.rec.to_le_bytes());
        e[8..10].copy_from_slice(&list.to_le_bytes());
        table.push(e);
        for f in &c.frames {
            let mut blob = [0u8; 18];
            for half in 0..2 {
                let at = c.row * cols * 2 + c.col * 2 + half;
                let (_, out) = chars(&[dists(f, half, &colours, by_line)], bg, lem, Some(third[&at]));
                blob[half * 8..half * 8 + 8].copy_from_slice(&out[0].0);
                blob[16 + half] = out[0].1;
            }
            let id = *seen.entry(blob).or_insert_with(|| {
                blobs.extend(blob);
                u16::try_from(blobs.len() - 18).expect("for mange felter")
            });
            lists.extend(id.to_le_bytes());
        }
    }

    // Sprites, der flytter sig: brikker paa 24x21 i lemmingernes farvekoder. De
    // lyse farver faar figurernes lyseste. I kanoner og katapulter bliver de, der
    // ligner en sort baggrund mest, til huller, saa formen kan ses (kanonen var een
    // groen plet); gyngernes tynde kaeder holdes hele.
    let code = |v: u8, holes: bool| -> u8 {
        let c64 = C64.map(|c| lab(c.map(f32::from)));
        let p = lab(C64[near(colours[(v & 15) as usize])].map(f32::from));
        let bright = (0..3).max_by(|&a, &b| c64[lem[a]][0].total_cmp(&c64[lem[b]][0])).unwrap();
        let (i, d) = (0..3).map(|i| (i, dist(p, c64[lem[i]]))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        match () {
            _ if holes && c64[bg][0] < 0.2 && dist(p, c64[bg]) < d => 0,
            _ if p[0] > 0.8 => 1 + bright as u8,
            _ => 1 + i as u8,
        }
    };
    let codes = [false, true].map(|holes| std::array::from_fn::<u8, 16, _>(|v| code(v as u8, holes)));
    let mut bobs: Vec<[u8; 64]> = Vec::new();
    let mut bob_blocks = Vec::new();
    // (bank, anim) -> foerste blok, brikker i bredden og hoejden, (dx, dy)
    let mut done: HashMap<(bool, usize), (u16, usize, usize, Vec<(i8, i8)>)> = HashMap::new();
    for p in parts.iter().filter(|p| p.g & SPRITE != 0 && (p.g & COMMON != 0 || movable(p))) {
        let common = p.g & COMMON != 0;
        let anim = (p.g & 0xff) as usize;
        let bank = if common { &s.a.common } else { &s.a.style.sprites };
        let n = bank.anims.get(anim).map_or(0, Vec::len).min(64);
        if n == 0 {
            continue;
        }
        let (first, tw, th, offsets) = done.entry((common, anim)).or_insert_with(|| {
            let frames: Vec<_> = (0..n).filter_map(|f| bank.frame(anim, f)).collect();
            let tw = frames.iter().map(|f| f.image.w.div_ceil(24)).max().unwrap_or(1).max(1);
            let th = frames.iter().map(|f| f.image.h.div_ceil(21)).max().unwrap_or(1).max(1);
            let first = bobs.len() as u16;
            let mut offsets = Vec::new();
            for f in &frames {
                offsets.push((f.dx as i8, f.dy as i8));
                for ty in 0..th {
                    for tx in 0..tw {
                        let mut win = [0u8; 24 * 21];
                        for (i, v) in win.iter_mut().enumerate() {
                            let (x, y) = (tx * 24 + i % 24, ty * 21 + i / 24);
                            if x < f.image.w && y < f.image.h && f.image.px[y * f.image.w + x] != CLEAR {
                                *v = codes[!common as usize][(f.image.px[y * f.image.w + x] & 15) as usize];
                            }
                        }
                        bobs.push(sprite(&win));
                    }
                }
            }
            (first, tw, th, offsets)
        });
        let n = offsets.len();
        let mut e = [0, 0xff, BOB | RECORD, 0, 0, 0, 0, 0, 0, 0];
        e[4..6].copy_from_slice(&(lists.len() as u16).to_le_bytes());
        table.push(e);
        lists.extend([0, BOB, *tw as u8, *th as u8]);
        lists.extend(((p.at - OBJECTS) as u16).to_le_bytes());
        lists.extend([n as u8, 0]);
        bob_blocks.push(lists.len());
        lists.extend(first.to_le_bytes());
        for &(dx, dy) in offsets.iter() {
            lists.extend([dx as u8, dy as u8]);
        }
    }

    let count = u8::try_from(table.len()).expect("for mange poster");
    // oeverst bobblokkene (paa 64 byte), saa felterne, saa tabel og lister;
    // hverken felter eller tabel og lister maa krydse en 64 KB-graense
    let below = |end: usize, len: usize| {
        let at = (end - len) & !63;
        if len > 0 && at >> 16 != (at + len - 1) >> 16 { (((at + len) & !0xffff) - len) & !63 } else { at }
    };
    let bobs_at = (end - bobs.len() * 64) & !63;
    let blobs_at = below(bobs_at, blobs.len());
    let size = table.len() * 10 + lists.len();
    let at = below(blobs_at, size);
    let lists_at = at + table.len() * 10;
    for at in bob_blocks {
        let b = u16::from_le_bytes([lists[at], lists[at + 1]]) + ((bobs_at - 0x5c400) / 64) as u16;
        lists[at..at + 2].copy_from_slice(&b.to_le_bytes());
    }
    let move_to = |v: &mut [u8], base: usize| {
        let a = u16::from_le_bytes([v[0], v[1]]).wrapping_add(base as u16);
        v.copy_from_slice(&a.to_le_bytes());
    };
    for e in &mut table {
        if e[1] == 0xff {
            move_to(&mut e[4..6], lists_at);
        } else {
            let list = u16::from_le_bytes([e[8], e[9]]) as usize;
            for f in 0..e[3] as usize {
                move_to(&mut lists[list + f * 2..list + f * 2 + 2], blobs_at);
            }
            move_to(&mut e[8..10], lists_at);
        }
    }
    let mut data = vec![0u8; end - at];
    for (i, e) in table.iter().enumerate() {
        data[i * 10..i * 10 + 10].copy_from_slice(e);
    }
    data[lists_at - at..lists_at - at + lists.len()].copy_from_slice(&lists);
    data[blobs_at - at..blobs_at - at + blobs.len()].copy_from_slice(&blobs);
    for (i, b) in bobs.iter().enumerate() {
        data[bobs_at - at + i * 64..bobs_at - at + i * 64 + 64].copy_from_slice(b);
    }
    let mut head = [0u8; 10];
    head[..4].copy_from_slice(b"L2AN");
    head[4] = count;
    head[5] = (blobs_at >> 16) as u8;
    head[6..9].copy_from_slice(&(at as u32).to_le_bytes()[..3]);
    head[9] = (at >> 16) as u8;
    println!("objekter: {count} poster ({size} byte), {} felter, {} bevaegelige billeder", blobs.len() / 18, bobs.len());
    Anims { head, at, data }
}
