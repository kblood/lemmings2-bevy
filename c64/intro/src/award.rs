//! Talisman-scenen efter "Award me!" ($16e0e): hver stammes stykke er bronze, soelv, guld eller
//! mangler, saa billedet saettes sammen paa C64'en. Stykkerne deler ingen punkter, men gerne
//! tegnceller; for hver celle ligger der en faerdig celle for alt, der kan staa i den. Det stykke,
//! der flyver ind, er sprites. Beskeden ($1777c), naar ikke alt er guld, er et billede for sig.
//!
//! Et saet (afspilleren er award.c): palet (48); +48 grundbilledet, +51 beskeden, +54 lydene
//! (afstande paa tre byte); +64 tolv poster a 16 byte, i den raekkefoelge stykkerne laegges:
//! stammen, antal celler, cellerne (3), spritene (3), vejen (3).
//! Celle: nummer (2), tabellen (3), antal andre stykker (1), hvilke (2). Tabellen har 16 celler a
//! 10 byte (`own`) for hver kombination af de andre: 0 intet, 1-3 metallet, 4 + 4 * (metal - 1) + n
//! toningen. Sprites, 1024 byte for hvert metal: antal, de tre farver ($D025, spritens, $D026), fra
//! +64 64 byte pr. sprite. Vejen: se `sprites`.

use crate::amiga::{Amiga, H, Picture, Sound, W};
use crate::convert::{C64, Converter, Frame, SCREEN, COLOR, rgb12};
use crate::dither::{Dither, Seen, Tuning, picture, put};
use crate::slut::*;
use std::collections::BTreeSet;
use std::path::Path;

const SCENE: u32 = 0x16e0e;
/// scenen er sat op; talismanens grund ligger ved `BACK`
const SCENE_READY: u32 = 0x16e54;
const BACK: u32 = 0x81908;
/// tolv stykker: x, y, vx, vy; og hver stammes stykke
const PIECES: u32 = 0x17112;
const PIECE_OF: u32 = 0x171b4;
const SOUNDS: u32 = 0x36;
const TRIBES: usize = 12;
/// 4 + 4 * metal + n: toningen fra sort, n / 4 af farven
const STATES: usize = 16;
const FADES: usize = 4;
/// det indfloejnes skridt ($50 ned til 0)
const PATH: usize = 81;
/// et punkt i stykket, der er sort i alle metaller
const BLACK: u8 = 8;

const FIXED: Tuning = Tuning { gamma: 1.0, saturation: 1.0, chroma: 2.0, noise: 0.1, colors: 0b1001_1111_1000_0011 };
/// beskeden: graat og groent
const FIXED_TEXT: Tuning = Tuning { colors: 0b1001_1000_0010_0001, ..FIXED };
const OWN: Tuning = Tuning { gamma: 1.0, saturation: 1.0, chroma: 1.0, noise: 0.3, colors: !0 };

struct Piece {
    tribe: usize,
    at: [i16; 4],
    /// punkterne, og hvilken af metallets otte farver de har
    mask: Vec<Option<u8>>,
    cells: Vec<usize>,
}

struct Scene {
    back: Vec<u16>,
    colors: Vec<u16>,
    pieces: Vec<Piece>,
    message: Vec<u16>,
}

/// Koerer scenen til den venter; `only`: kun den stamme har baner, ellers har stammen
/// t % 3 + 1 som metal. `fill`: grunden males med de bits.
fn last(a: &mut Amiga, only: Option<(usize, u16)>, tribe: usize, fill: Option<u16>) -> Picture {
    for i in 0..120usize {
        let medal = match only {
            Some((t, m)) => if i / 10 == t { m } else { 0 },
            None => (i / 10 % 3 + 1) as u16,
        };
        a.poke(RESULTS + i as u32 * 4, if medal > 0 { 60 } else { 0 });
        a.poke(RESULTS + i as u32 * 4 + 2, medal);
    }
    a.poke(A5 + 0x14c, tribe as u16);
    a.call(SCENE, START_DONE);
    let to = |a: &mut Amiga, pc: u32| while a.pc() != pc {
        assert!(a.frame < 50000, "scenen blev ikke faerdig");
        step(a);
    };
    a.stop_at = Some(SCENE_READY);
    to(a, SCENE_READY);
    if let Some(v) = fill {
        for i in 0..20000 {
            a.poke(BACK + i * 2, v);
        }
    }
    a.stop_at = Some(START_DONE);
    let mut p = step(a);
    while !CLICK.contains(&a.pc()) {
        p = step(a);
    }
    a.mouse(true);
    to(a, START_DONE);
    a.mouse(false);
    p
}

fn capture() -> Scene {
    let mut a = started();
    let piece_of: Vec<usize> = (0..TRIBES as u32).map(|t| a.peek(PIECE_OF + 2 * t) as usize).collect();
    // stykkets punkter er dem, der er ens, hvad grunden saa er
    let mut pieces: Vec<Piece> = (0..TRIBES).map(|j| {
        let tribe = piece_of.iter().position(|&p| p == j).expect("hvert stykke har en stamme");
        let on: [Picture; 2] = [0, 0xffff].map(|v| last(&mut a, Some((tribe, 3)), tribe, Some(v)));
        let mask: Vec<Option<u8>> = on[0].pix.iter().zip(&on[1].pix).map(|(p, q)| (p == q).then(|| (*p as u8).checked_sub(16).unwrap_or(BLACK))).collect();
        let cells: BTreeSet<usize> = (0..W * H).filter(|&i| mask[i].is_some()).map(|i| i / W / 8 * 40 + i % W / 8).collect();
        Piece { tribe, at: std::array::from_fn(|k| a.peek(PIECES + j as u32 * 8 + k as u32 * 2) as i16), mask, cells: cells.into_iter().collect() }
    }).collect();
    // to stykker om samme punkt: det sidste ligger oeverst
    for j in 0..TRIBES {
        for i in 0..W * H {
            if pieces[j].mask[i].is_some() && pieces[j + 1..].iter().any(|p| p.mask[i].is_some()) {
                pieces[j].mask[i] = None;
            }
        }
    }
    let all = last(&mut a, None, 11, None);
    // grunden: hvor det ene stykke ligger, tages den fra billedet med et andet
    let [one, other] = [0, 5].map(|j: usize| last(&mut a, Some((pieces[j].tribe, 3)), pieces[j].tribe, None));
    let back = (0..W * H).map(|i| if pieces[0].mask[i].is_some() { &other } else { &one }.pix[i]).map(|p| all.colors[p as usize]).collect();
    let scene = Scene {
        back,
        colors: all.colors.clone(),
        pieces,
        message: {
            let film = ending(20, 1);
            let p = &film.frames[film.waits[0]];
            readable(&p.pix.iter().map(|&i| p.colors[i as usize]).collect::<Vec<_>>())
        },
    };
    // det, vi saetter sammen, er det, originalen viser
    let ours = scene.compose(&std::array::from_fn(|j| scene.pieces[j].tribe % 3 + 1));
    let theirs: Vec<u16> = all.pix.iter().map(|&i| all.colors[i as usize]).collect();
    let wrong = ours.iter().zip(&theirs).filter(|(a, b)| a != b).count();
    if wrong > 0 {
        let rgb: Vec<u8> = ours.iter().chain(&theirs).flat_map(|&c| rgb12(c)).collect();
        crate::write_png(&std::env::temp_dir().join("award-fejl.png"), W, H * 2, &rgb);
    }
    // et enkelt punkt hoerer til to stykker; originalen har det indfloejne oeverst
    assert!(wrong <= 1, "talismanen: {wrong} punkter er ikke originalens");
    scene
}

fn is_text(c: u16) -> bool {
    let [r, g, b] = [8, 4, 0].map(|s| c >> s & 15);
    g > r + 2 && g > b + 2
}

fn mean(colors: &[u16]) -> u16 {
    let n = colors.len().max(1);
    [8, 4, 0].iter().map(|s| ((colors.iter().map(|c| (c >> s & 15) as usize).sum::<usize>() + n / 2) / n) as u16 * (1 << s)).sum()
}

/// Beskeden er hires med to farver pr. celle: hvor der er skrift, faar grunden bag den een farve.
fn readable(src: &[u16]) -> Vec<u16> {
    let mut out = src.to_vec();
    for cell in 0..1000 {
        let at: Vec<usize> = (0..64).map(|i| (cell / 40 * 8 + i / 8) * W + cell % 40 * 8 + i % 8).collect();
        let (text, stone): (Vec<usize>, Vec<usize>) = at.iter().partition(|&&i| is_text(src[i]));
        if !text.is_empty() {
            let m = [&text, &stone].map(|l| mean(&l.iter().map(|&i| src[i]).collect::<Vec<_>>()));
            text.iter().for_each(|&i| out[i] = m[0]);
            stone.iter().for_each(|&i| out[i] = m[1]);
        }
    }
    out
}

/// Metallernes farver paa C64'ens faste palet, fra moerk til lys (bronze, soelv, guld). Paletten har
/// ingen kobber og kun een gul, saa de er valgt i haanden: ellers bliver bronze og guld ens.
const RAMPS: [&[usize]; 3] = [&[9, 8, 10], &[11, 12, 15, 1], &[9, 8, 7]];
/// de syv farvers sted paa skalaen
const STEPS: [f32; 7] = [0.0, 0.2, 0.4, 0.5, 0.7, 0.85, 1.0];

impl Scene {
    /// Scenen med de faste farver: metallerne efter RAMPS, grund og sten i graat.
    fn fixed(&self) -> Scene {
        let c12 = |c: [f32; 3]| c.iter().fold(0u16, |v, x| v << 4 | (x / 17.0).round() as u16);
        let pure = |n: usize| c12(C64[n].map(f32::from));
        let luma = |c: u16| 3 * (c >> 8 & 15) + 6 * (c >> 4 & 15) + (c & 15);
        let mut colors = self.colors.clone();
        for (m, ramp) in RAMPS.iter().enumerate() {
            for (s, t) in STEPS.iter().enumerate() {
                let t = t * (ramp.len() - 1) as f32;
                let i = (t as usize).min(ramp.len() - 2);
                let f = t - i as f32;
                colors[m * 8 + 1 + s] = c12(std::array::from_fn(|k| C64[ramp[i]][k] as f32 * (1.0 - f) + C64[ramp[i + 1]][k] as f32 * f));
            }
        }
        Scene {
            back: self.back.iter().map(|&c| if luma(c) < 15 { 0 } else { pure(11) }).collect(),
            colors,
            pieces: self.pieces.iter().map(|p| Piece { tribe: p.tribe, at: p.at, mask: p.mask.clone(), cells: p.cells.clone() }).collect(),
            message: self.message.iter().map(|&c| if is_text(c) { pure(5) } else { luma(c) * 14 / 100 * 0x111 }).collect(),
        }
    }

    fn color(&self, shade: u8, state: usize) -> u16 {
        let (medal, part) = if state < 4 { (state, FADES) } else { ((state - 4) / FADES + 1, (state - 4) % FADES) };
        if shade == BLACK {
            return 0;
        }
        let c = self.colors[(medal - 1) * 8 + shade as usize];
        [8, 4, 0].iter().map(|s| ((c >> s & 15) * part as u16 / FADES as u16) << s).sum()
    }

    fn pixel(&self, i: usize, state: &[usize; TRIBES]) -> u16 {
        for (p, &s) in self.pieces.iter().zip(state) {
            if let Some(shade) = p.mask[i].filter(|_| s > 0) {
                return self.color(shade, s);
            }
        }
        self.back[i]
    }

    fn compose(&self, state: &[usize; TRIBES]) -> Vec<u16> {
        (0..W * H).map(|i| self.pixel(i, state)).collect()
    }
}

fn u24(v: usize) -> [u8; 3] {
    [v as u8, (v >> 8) as u8, (v >> 16) as u8]
}

/// Saa mange rasterlinjer har afspilleren til at flytte en sprite (award.c).
const MOVE_LINES: usize = 4;

/// Stykket som multicolour-sprites i soejler, der hver begynder ved stykkets foerste punkt. De er
/// sorteret fra oven, og sprite k bruger maskinens k & 7: den, der havde den foer, skal vaere
/// tegnet faerdig i tide. Giver ogsaa vejen: for hvert af `PATH` skridt $D001, $D000 og $D010's
/// bit for hver sprite; $D001 = 0: den er uden for billedet.
fn sprites(scene: &Scene, d: &Dither, p: &Piece) -> (Vec<u8>, Vec<u8>) {
    let points: Vec<(usize, usize)> = (0..W * H).filter(|&i| p.mask[i].is_some()).map(|i| (i % W, i / W)).collect();
    let x0 = points.iter().map(|q| q.0).min().unwrap() & !1;
    let y0 = points.iter().map(|q| q.1).min().unwrap();
    // (y, x) i forhold til hjoernet; x kan vaere negativ, saa hjoernet staar 24 punkter til venstre
    let cover = |ox: usize| -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = Vec::new();
        for col in 0..8 {
            let left = 24 - ox + col * 24;
            let ys: BTreeSet<usize> = points.iter().filter(|q| (left..left + 24).contains(&(q.0 + 24 - x0))).map(|q| q.1 - y0).collect();
            let mut end = 0;
            for y in ys {
                if y >= end {
                    out.push((y, left));
                    end = y + 21;
                }
            }
        }
        out.sort();
        out
    };
    let slack = |list: &[(usize, usize)]| -> i32 {
        let (mut now, mut least) = (0, 99);
        for k in 8..list.len() {
            now = now.max(list[k - 8].0 + 21) + MOVE_LINES;
            least = least.min(list[k].0 as i32 - now as i32);
        }
        least
    };
    let list = (0..24).step_by(2).map(cover).filter(|l| slack(l) >= 0).min_by_key(|l| (l.len(), -slack(l))).expect("stykket kan ikke vaere sprites");
    let n = list.len();
    assert!(n <= 13, "{n} sprites");
    let mut out = Vec::new();
    for medal in 1..4 {
        // de tre farver vaelges for hele stykket: (sprite, x, y) for hvert brede punkt
        let mut at = Vec::new();
        let mut want = Vec::new();
        for (s, &(top, left)) in list.iter().enumerate() {
            for i in 0..12 * 21 {
                let (Some(x), y) = ((x0 + left + i % 12 * 2).checked_sub(24), y0 + top + i / 12) else { continue };
                if y >= H || x + 1 >= W {
                    continue;
                }
                let px: Vec<u16> = (0..2).filter_map(|k| p.mask[y * W + x + k].map(|s| scene.color(s, medal))).collect();
                if !px.is_empty() {
                    at.push((s, i % 12, i / 12, x / 2, y));
                    want.push(px);
                }
            }
        }
        let (set, numbers) = d.sprite(&want, &at.iter().map(|a| (a.3, a.4)).collect::<Vec<_>>());
        let mut head = [0u8; 64];
        head[0] = n as u8;
        head[1..4].copy_from_slice(&set);
        let mut data = vec![[0u8; 64]; n];
        for (&(s, x, y, _, _), c) in at.iter().zip(&numbers) {
            // 01 = $D025, 10 = spritens egen, 11 = $D026
            let bits = set.iter().position(|v| v == c).unwrap() as u8 + 1;
            data[s][y * 3 + x / 4] |= bits << (6 - x % 4 * 2);
        }
        out.extend(head);
        out.extend(data.iter().flatten());
        out.resize(out.len().next_multiple_of(1024), 0);
    }
    assert!(out.len() == 3 * 1024);
    let mut path = Vec::new();
    for d in (0..PATH).rev() {
        // $ee60
        let [dx, dy] = [2, 3].map(|k| (p.at[k] as i32 * d as i32) >> 8);
        for &(y, x) in &list {
            let (x, y) = ((x0 + x) as i32 - 24 + dx + 24, (y0 + y) as i32 + dy + 50);
            let on = x > 0 && x < 344 && y > 29 && y < 250;
            path.extend(if on { [y as u8, x as u8, (x >> 8) as u8] } else { [0; 3] });
        }
    }
    println!("  stykke {}: {n} sprites, {} linjer til overs", p.tribe, slack(&list));
    (out, path)
}

/// Talismanen; skriftens groenne i den egne palet er kun til beskeden.
fn stone(palette: &[[u8; 3]; 16], own: bool) -> Dither {
    let green = |c: &[u8; 3]| c[1] > c[0].saturating_add(24) && c[1] > c[2].saturating_add(24);
    let colors = (0..16).filter(|&n| !green(&palette[n])).map(|n| 1 << n).sum();
    Dither::new(palette, if own { Tuning { colors, ..OWN } } else { FIXED })
}

fn message(scene: &Scene, palette: &[[u8; 3]; 16], own: bool) -> Frame {
    picture(&Dither::new(palette, if own { OWN } else { FIXED_TEXT }), &scene.message, !0, &mut Seen::new())
}

fn encode(scene: &Scene, own: bool, sounds: &[u8]) -> (Vec<u8>, [[u8; 3]; 16]) {
    let conv = Converter::new();
    let palette = if own {
        let mut all = Picture { pix: Vec::new(), colors: (0..4096).collect() };
        for medal in 1..4 {
            all.pix.extend(scene.compose(&[medal; TRIBES]));
        }
        all.pix.extend(&scene.message);
        conv.own(&all, None).rgb
    } else {
        C64
    };
    let d = stone(&palette, own);
    let mut out = vec![0u8; 256];
    out[..48].copy_from_slice(palette.as_flattened());
    let place = |out: &mut Vec<u8>, at: usize, data: &[u8]| {
        let start = out.len();
        out[at..at + 3].copy_from_slice(&u24(start));
        out.extend_from_slice(data);
    };
    let mut seen = Seen::new();
    let back = picture(&d, &scene.compose(&[0; TRIBES]), 0, &mut seen);
    place(&mut out, 48, &back.data);
    place(&mut out, 51, &message(scene, &palette, own).data);
    place(&mut out, 54, sounds);
    // cellerne: alt, der kan staa i dem
    let mut jobs: Vec<(usize, usize, Vec<usize>)> = Vec::new();
    for (j, p) in scene.pieces.iter().enumerate() {
        for &cell in &p.cells {
            let others = (0..TRIBES).filter(|&k| k != j && scene.pieces[k].cells.contains(&cell)).collect();
            jobs.push((j, cell, others));
        }
    }
    let tables: Vec<Vec<u8>> = std::thread::scope(|s| {
        let work: Vec<_> = jobs.chunks(jobs.len().div_ceil(4)).map(|part| {
            let d = &d;
            s.spawn(move || part.iter().map(|(j, cell, others)| {
                assert!(others.len() <= 2, "{} stykker i en celle", others.len() + 1);
                let mut t = Vec::new();
                for mix in 0..1usize << (2 * others.len()) {
                    for own in 0..STATES {
                        let mut state = [0; TRIBES];
                        state[*j] = own;
                        for (k, &o) in others.iter().enumerate() {
                            state[o] = mix >> (2 * k) & 3;
                        }
                        let src: [u16; 64] = std::array::from_fn(|i| scene.pixel((cell / 40 * 8 + i / 8) * W + cell % 40 * 8 + i % 8, &state));
                        t.extend(d.multi(&src, 0, 0));
                    }
                }
                t
            }).collect::<Vec<_>>())
        }).collect();
        work.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    for (j, p) in scene.pieces.iter().enumerate() {
        let mine: Vec<usize> = (0..jobs.len()).filter(|&i| jobs[i].0 == j).collect();
        let mut list = Vec::new();
        for &i in &mine {
            let (_, cell, others) = &jobs[i];
            list.extend_from_slice(&(*cell as u16).to_le_bytes());
            list.extend(u24(out.len()));
            list.push(others.len() as u8);
            list.extend((0..2).map(|k| others.get(k).map_or(0, |&o| o as u8)));
            out.extend_from_slice(&tables[i]);
        }
        let at = 64 + j * 16;
        out[at] = p.tribe as u8;
        out[at + 1] = mine.len() as u8;
        place(&mut out, at + 2, &list);
        let (sprites, path) = sprites(scene, &d, p);
        place(&mut out, at + 5, &sprites);
        place(&mut out, at + 8, &path);
    }
    // cellerne giver samme billede som hele billedet omsat paa een gang
    let state = std::array::from_fn(|j| j * 7 % 4);
    let whole = picture(&d, &scene.compose(&state), 0, &mut seen);
    let mut pieced = back.data.clone();
    for (i, (j, cell, others)) in jobs.iter().enumerate() {
        let mix: usize = others.iter().enumerate().map(|(k, &o)| state[o] << (2 * k)).sum();
        let c: [u8; 10] = tables[i][(mix * STATES + state[*j]) * 10..][..10].try_into().unwrap();
        put(&mut pieced, cell / 40, cell % 40, &c);
    }
    assert!(pieced[..] == whole.data[..]);
    (out, palette)
}

/// De tre lyde: afstande paa to byte, saa rammer som introens lyd; 255 slutter.
fn sounds() -> Vec<u8> {
    let folder = l2_data::source::find_folder().expect("L2_DATA");
    let program = l2_data::program::Program::load(&folder).expect("Lemmings2");
    let effects = l2_data::sfx::load(&folder, &program).expect("lydene");
    let mut out = vec![0u8; 6];
    for k in 0..3 {
        let e = &effects[SOUNDS as usize + k];
        let frames = (e.samples.len() as f32 / e.rate as f32 * 50.0).ceil() as u32 + 2;
        let sound = Sound {
            frame: 0, ch: 0, words: (e.samples.len() / 2) as u16, volume: 64, looped: false,
            period: (l2_data::sfx::PAULA_CLOCK / e.rate as f64).round() as u16,
            data: std::sync::Arc::new(e.samples.clone()),
        };
        let at = out.len() as u16;
        out[k * 2..k * 2 + 2].copy_from_slice(&at.to_le_bytes());
        out.extend(crate::encode::sound(&crate::sound::render(&[sound], frames)));
        out.push(255);
        println!("  lyd {:#x}: {frames} rammer", SOUNDS as usize + k);
    }
    out
}

pub fn run(dir: &Path, player: &Path, out: &Path) {
    let scene = capture();
    let sounds = sounds();
    let mut sets = Vec::new();
    let plain = scene.fixed();
    for (name, own) in [("fast", false), ("egen", true)] {
        let scene = if own { &scene } else { &plain };
        let (data, palette) = encode(scene, own, &sounds);
        println!("talismanen, {name}: {} byte", data.len());
        let conv = Converter::new();
        let d = stone(&palette, own);
        let mut seen = Seen::new();
        let mut show: Vec<Vec<u8>> = [[0; 12], [1; 12], [2; 12], [3; 12], std::array::from_fn(|j| j % 3 + 1), [9; 12]]
            .iter().map(|s| conv.show(&picture(&d, &scene.compose(s), 0, &mut seen), &palette)).collect();
        show.push(conv.show(&message(scene, &palette, own), &palette));
        for (i, s) in show.iter().enumerate() {
            crate::write_png(&dir.join(format!("award-{name}-{i}.png")), W, H, s);
        }
        sets.push(data);
    }
    let o: Vec<u8> = scene.compose(&std::array::from_fn(|j| j % 3 + 1)).iter().chain(&scene.message).flat_map(|&c| rgb12(c)).collect();
    crate::write_png(&dir.join("award-amiga.png"), W, H * 2, &o);
    let mut file = crate::file(&std::fs::read(player).expect("afspilleren"), &[], &sets[0], &sets[1], crate::SCENE_SET);
    file[32] = 0x10;
    std::fs::write(out, &file).expect("award.bin");
    println!("{}: {} byte", out.display(), file.len());
}

const _: () = assert!(SCREEN == 8000 && COLOR == 9000);
