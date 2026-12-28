//! C64-udgavens skaermbilleder udenom selve banerne: hovedmenu, stammekort, banens
//! forhaandsvisning og resultatet. De tegnes med pc'ens egen kode og regnes om til C64'ens
//! bitmap i `c64/build/front.bin`, som `c64/pack.py` laegger efter musikken. Menu og kort er
//! multicolour, forhaandsvisning og resultat hires. `c64/front.c` viser dem.
//!
//!   cargo run --release -p l2-app --no-default-features --example c64-front -- [--png mappe]
//!
//! En skaerm er 8000 byte bitmap, 1000 byte skaermfarver, 1000 byte farveram, baggrunden
//! og $D016. Det, der skifter (tal, medalje, pil, tekststrimmel), er lapper: et rektangel
//! af tegnceller oven paa skaermen.
//! Alt ligger to gange: foerst regnet til Colodore-paletten (VICE og maskiner uden
//! palet-kommandoen), saa til egne paletter, som C64 Ultimate selv kan saette
//! (menu, kort, sider). Det andet saet slutter med de tre paletter a 48 byte.
//! Numrene nedenfor skal passe med `c64/front.c`.

use l2_app::{
    art::{Art, draw},
    canvas::{Canvas, H, W},
    menus::{self, Map, Outcome},
    save::{LEVELS, Results, TRIBES},
    text,
};
use l2_data::{gfx::{CLEAR, Image}, level::Level, program::Program, source::find_folder};
use l2_sim::{Assets, Medal, Sim};
use std::sync::Arc;

const MAIN: usize = 0;
const NOTICE: usize = 1; // 1..8
const MAP: usize = 8;
const MAP_DATA: usize = 9;
const MAP_PIXELS: usize = 10;
const RESULT_NONE: usize = 23;
const RESULT: usize = 24; // + (kommentar - 1) * 2 + faerdig
const SAVED: usize = 52; // + antal - 1
const POINTER: usize = 112;
const PREVIEW: usize = 120;
const LEVEL_PATCH: usize = 240; // + bane * 5: bronze, soelv, guld, naeste-pil
const COUNT: usize = 840; // + stamme * 60 + antal - 1
const PALETTES: usize = 1560; // kun i det andet saet: menu, kort, sider
const ENTRIES: usize = 1561;

/// Colodore-paletten, som c64-gfx.
const C64: [[u8; 3]; 16] = [
    [0x00, 0x00, 0x00], [0xff, 0xff, 0xff], [0x81, 0x33, 0x38], [0x75, 0xce, 0xc8],
    [0x8e, 0x3c, 0x97], [0x56, 0xac, 0x4d], [0x2e, 0x2c, 0x9b], [0xed, 0xf1, 0x71],
    [0x8e, 0x50, 0x29], [0x55, 0x38, 0x00], [0xc4, 0x6c, 0x71], [0x4a, 0x4a, 0x4a],
    [0x7b, 0x7b, 0x7b], [0xa9, 0xff, 0x9f], [0x70, 0x6d, 0xeb], [0xb2, 0xb2, 0xb2],
];

fn linear(v: u8) -> f32 {
    let v = v as f32 / 255.0;
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn gamma(v: f32) -> u8 {
    let v = if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    (v * 255.0).round().clamp(0.0, 255.0) as u8
}

/// Oklab, saa afstande svarer nogenlunde til det oejet ser.
fn lab(c: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = c.map(linear);
    let l = (0.4122215 * r + 0.5363325 * g + 0.0514460 * b).cbrt();
    let m = (0.2119035 * r + 0.6806995 * g + 0.1073970 * b).cbrt();
    let s = (0.0883025 * r + 0.2817188 * g + 0.6299787 * b).cbrt();
    [
        0.2104543 * l + 0.7936178 * m - 0.0040720 * s,
        1.9779985 * l - 2.4285922 * m + 0.4505937 * s,
        0.0259040 * l + 0.7827718 * m - 0.8086758 * s,
    ]
}

/// Afstand, hvor kuloeren vejer `chroma` gange lysheden.
fn weighed(a: [f32; 3], b: [f32; 3], chroma: f32) -> f32 {
    let d = [0, 1, 2].map(|i| (a[i] - b[i]) * (a[i] - b[i]));
    d[0] + chroma * (d[1] + d[2])
}

/// Med C64'ens faste farver vejer kuloeren tungt, ellers bliver farverne til graat.
fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    weighed(a, b, CHROMA)
}

/// Kuloerens vaegt. Menuens og kortets egne farver ligger taet paa i forvejen, saa dér betyder
/// lys og moerke mere end med C64'ens faste farver eller paa siderne.
const CHROMA: f32 = 4.0;
const OWN_MULTI_CHROMA: f32 = 1.0;

/// Hvor meget hvert kildepunkt taeller: kanter mere end flader, og sorte omrids mest.
fn weights(rgba: &[u8]) -> Vec<f32> {
    let p: Vec<[f32; 3]> = rgba.chunks(4).map(|c| lab([c[0], c[1], c[2]])).collect();
    (0..W * H).map(|i| {
        let (x, y) = (i % W, i / W);
        let near = [(x > 0).then(|| i - 1), (x + 1 < W).then(|| i + 1), (y > 0).then(|| i - W), (y + 1 < H).then(|| i + W)];
        let (mut edge, mut lighter) = (0f32, 0f32);
        for j in near.into_iter().flatten() {
            edge = edge.max(weighed(p[i], p[j], 1.0).sqrt());
            lighter = lighter.max(p[j][0] - p[i][0]);
        }
        let w = if edge > 0.22 { 2.2 } else if edge > 0.12 { 1.48 } else { 1.0 };
        if p[i][0] < 0.35 && lighter > 0.2 { w * 1.8 } else { w }
    }).collect()
}

/// Pc'ens farve som en C64-farve eller to, der skiftes som skakbraet. Valget sker her, een
/// gang for alle skaerme, og efter kuloeren: saa bliver moerkegroent groent og roedt roedt, og
/// samme farve ser ens ud i alle tegnceller. (Naermeste farve gjorde bogstaver brune.)
fn colour([r, g, b]: [u8; 3]) -> (u8, u8) {
    let (max, min) = (r.max(g).max(b) as f32, r.min(g).min(b) as f32);
    let (v, s) = (max / 255.0, if max == 0.0 { 0.0 } else { (max - min) / max });
    let one = |c| (c, c);
    if v < 0.17 {
        return one(0);
    }
    if s < 0.18 {
        return match v {
            v if v < 0.25 => (0, 11),
            v if v < 0.40 => one(11),
            v if v < 0.58 => one(12),
            v if v < 0.88 => one(15),
            _ => one(1),
        };
    }
    let d = max - min;
    let (r, g, b) = (r as f32, g as f32, b as f32);
    let hue = 60.0 * if max == r { ((g - b) / d).rem_euclid(6.0) } else if max == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    match hue {
        // roed
        h if !(14.0..335.0).contains(&h) => match v {
            v if v < 0.30 => (0, 2),
            v if v < 0.65 || s > 0.6 => one(2),
            _ => one(10),
        },
        // orange og brun
        h if h < 40.0 => match v {
            v if v < 0.25 => (0, 9),
            v if v < 0.50 => one(9),
            v if v < 0.90 => one(8),
            _ if s < 0.6 => one(10),
            _ => one(8),
        },
        // gul
        h if h < 70.0 => match v {
            v if v < 0.45 => one(9),
            v if v < 0.65 => one(8),
            v if v < 0.82 => (8, 7),
            _ => one(7),
        },
        // groen
        h if h < 165.0 => match v {
            v if v < 0.24 => (0, 5),
            v if v < 0.80 || s > 0.75 => one(5),
            _ => one(13),
        },
        h if h < 195.0 => one(if v < 0.45 { 11 } else { 3 }),
        // blaa
        h if h < 260.0 => match v {
            v if v < 0.22 => one(0),
            v if v < 0.30 => (0, 6),
            v if v < 0.60 => one(6),
            _ if s < 0.45 => (14, 15),
            _ => one(14),
        },
        // violet
        h if h < 290.0 => match v {
            v if v < 0.30 => (0, 6),
            v if v < 0.60 => (6, 4),
            _ if s < 0.45 => (14, 15),
            _ => one(4),
        },
        // lilla: C64'en har ingen moerk lilla, saa den blandes
        _ => match v {
            v if v < 0.22 => (0, 6),
            v if v < 0.36 => (2, 6),
            v if v < 0.50 => (4, 11),
            v if v < 0.75 => one(4),
            _ => one(10),
        },
    }
}

/// Siderne faar altid en gul: den fylder for lidt til at blive valgt, og uden den bliver
/// skiltenes og rammernes gule til orange.
const YELLOW: [u8; 3] = [0xf0, 0xd0, 0x10];

/// Et billede i C64-farver: 160 punkter brede i multicolour, ellers 320.
#[derive(Clone)]
struct Chunky {
    w: usize,
    px: Vec<u8>,
    /// Hvad det koster at vise hvert punkt med hver af de 16 farver.
    cost: Vec<[f32; 16]>,
}

impl Chunky {
    /// Et billede, der allerede er i palettens farver.
    fn plain(pal: &Palette, w: usize, px: Vec<u8>) -> Chunky {
        let step = (W / w) as f32;
        let cost = px.iter().map(|&v| pal.dist[v as usize].map(|d| d * step)).collect();
        Chunky { w, px, cost }
    }

    /// Punktet skal have farven `v`, uanset hvad billedet viser.
    fn set(&mut self, pal: &Palette, i: usize, v: u8) {
        let step = (W / self.w) as f32;
        self.px[i] = v;
        self.cost[i] = pal.dist[v as usize].map(|d| d * step);
    }
}

fn chunky(pal: &Palette, rgba: &[u8], multi: bool) -> Chunky {
    let w = if multi { W / 2 } else { W };
    let step = W / w;
    let px = (0..w * H).map(|i| {
        let (x, y) = (i % w, i / w);
        let at = (y * W + x * step) * 4;
        let c = std::array::from_fn(|k| ((0..step).map(|p| rgba[at + p * 4 + k] as usize).sum::<usize>() / step) as u8);
        let (a, b) = pal.pick(c);
        // I hires er der kun to farver i cellen, saa dér blandes ikke.
        if !multi { if a == 0 { b } else { a } } else if (x + y) % 2 == 0 { a } else { b }
    }).collect();
    // I hires daekker et punkt kun eet kildepunkt, og dér gjorde reglerne skilte og dragter
    // mattere. De bruges kun i multicolour (menu og kort).
    if !multi {
        return Chunky::plain(pal, w, px);
    }
    // Omkostningen regnes paa begge de kildepunkter, det brede punkt daekker, hver for sig, saa
    // en tynd streg ikke forsvinder i en blandingsfarve, og kanter vejer mere end flader.
    let weight = weights(rgba);
    let cost = (0..w * H).map(|i| {
        let at = i / w * W + i % w * step;
        let mut cost = [0f32; 16];
        for j in at..at + step {
            let src = [rgba[j * 4], rgba[j * 4 + 1], rgba[j * 4 + 2]];
            let want = if !pal.table {
                let p = lab(src);
                pal.c64.map(|c| pal.d(p, c))

            } else {
                let (a, b) = colour(src);
                pal.dist[if (i % w + i / w) % 2 == 0 { a } else { b } as usize]
            };
            for (sum, d) in cost.iter_mut().zip(want) {
                *sum += weight[j] * d;
            }
        }
        cost
    }).collect::<Vec<[f32; 16]>>();
    let px = cost.iter().map(|c| (0..16).min_by(|&a, &b| c[a].total_cmp(&c[b])).expect("a colour") as u8).collect();
    Chunky { w, px, cost }
}

/// Forhaandsvisning og resultat i hires, saa teksten kan laeses. Pc'ens stenbaggrund er
/// udeladt (sort): C64'en har ingen moerk lilla, og stenene tog opmaerksomheden fra teksten.
/// Evneikonerne staar paa panelets felt, som i hires bliver til stoej: feltet goeres sort.
fn bare_icons(art: &Art, c: &mut Canvas) {
    let mut tile = Image::new(W, H, CLEAR);
    for i in 0..8 {
        draw(&mut tile, &art.panel, 2, 2, 0, i * 25);
    }
    for (to, &v) in c.px.px.iter_mut().zip(&tile.px) {
        if v != CLEAR && *to == v {
            *to = CLEAR;
        }
    }
}

/// Banens navneskilt, stammens billede og banekortet (i tegnceller: x0, y0, x1, y1). Dér tages
/// de to farver, der passer bedst til billedet, i stedet for farvetabellens.
const ART: [[usize; 4]; 2] = [[18, 1, 39, 10], [18, 8, 40, 19]];

fn best_two(pal: &Palette, rgba: &[u8], at: &[usize]) -> Vec<u8> {
    let d: Vec<[f32; 16]> = at.iter().map(|&i| {
        let p = lab([rgba[i * 4], rgba[i * 4 + 1], rgba[i * 4 + 2]]);
        std::array::from_fn(|c| dist(p, pal.c64[c]))
    }).collect();
    let (_, a, b) = (0..16).flat_map(|a| (a..16).map(move |b| (a, b)))
        .map(|(a, b)| (d.iter().map(|d| d[a].min(d[b])).sum::<f32>(), a, b))
        .min_by(|x, y| x.0.total_cmp(&y.0)).expect("a pair");
    d.iter().map(|d| if d[a] <= d[b] { a as u8 } else { b as u8 }).collect()
}

fn page(pal: &Palette, c: &Canvas, under: &[u8]) -> Chunky {
    let rgba = c.rgba();
    let mut img = chunky(pal, &rgba, false);
    for cell in 0..1000 {
        let at = |i: usize| (cell / 40 * 8 + i / 8) * W + cell % 40 * 8 + i % 8;
        let bare = (0..64).all(|i| c.px.px[at(i)] == under[at(i)]);
        let (x, y) = (cell % 40, cell / 40);
        if !bare && ART.iter().any(|&[x0, y0, x1, y1]| (x0..x1).contains(&x) && (y0..y1).contains(&y)) {
            let all: Vec<usize> = (0..64).map(at).collect();
            for (&i, v) in all.iter().zip(best_two(pal, &rgba, &all)) {
                img.set(pal, i, v);
            }
        }
        for i in (0..64).map(at).filter(|&i| c.px.px[i] == under[i]) {
            img.set(pal, i, 0);
        }
        // Evneikonerne (de foerste 40 punkter) har panelets lilla korn og moerke skygger med
        // sig. I en celle med to farver vandt de over dragtens blaa, saa lemmingen blev lilla.
        for i in (0..64).map(at).filter(|&i| i % W < 40) {
            let [r, g, b] = [rgba[i * 4], rgba[i * 4 + 1], rgba[i * 4 + 2]];
            if (r > b && b > g) || (r <= 70 && g < 20 && b < 20) {
                img.set(pal, i, 0);
            }
        }
    }
    img
}

/// Et skaermbillede: bitmap, skaermfarver, farveram (kun multicolour) og baggrunden.
#[derive(Clone)]
struct Screen {
    multi: bool,
    bg: u8,
    bitmap: Vec<u8>,
    screen: Vec<u8>,
    cram: Vec<u8>,
}

struct Palette {
    rgb: [[u8; 3]; 16],
    /// Egne farver: pc'ens farve tages som den naermeste i stedet for `colour`s tabel.
    own: bool,
    /// Multicolour med C64'ens farver: ram `colour`s tabel. Menuen goer det ikke: uden den
    /// bliver fladerne rolige og bogstaverne tydelige (lilla bliver graat, roedt lyseroedt).
    /// Kortet skal bruge tabellen, ellers bliver det groenne brunt.
    table: bool,
    chroma: f32,
    c64: [[f32; 3]; 16],
    dist: [[f32; 16]; 16],
}

impl Palette {
    fn new(rgb: [[u8; 3]; 16], own: bool, chroma: f32) -> Palette {
        let c64 = rgb.map(lab);
        Palette { rgb, own, table: !own, chroma, c64, dist: std::array::from_fn(|a| std::array::from_fn(|b| weighed(c64[a], c64[b], chroma))) }
    }

    fn d(&self, a: [f32; 3], b: [f32; 3]) -> f32 {
        weighed(a, b, self.chroma)
    }

    fn near(&self, c: [u8; 3]) -> u8 {
        let p = lab(c);
        (0..16).min_by(|&a, &b| self.d(p, self.c64[a]).total_cmp(&self.d(p, self.c64[b]))).expect("a colour") as u8
    }

    /// Pc'ens farve som en eller to farver i paletten.
    fn pick(&self, c: [u8; 3]) -> (u8, u8) {
        if self.own { let n = self.near(c); (n, n) } else { colour(c) }
    }

    /// Den af vores faste farver (Colodore), som den vises i denne palet.
    fn like(&self, c: u8) -> u8 {
        if self.own { self.near(C64[c as usize]) } else { c }
    }

    /// Seksten farver til billederne: sort og hvid er laast (markoeren og teksten), resten
    /// flyttes skiftevis til gennemsnittet af de punkter, cellerne viser med dem.
    fn fit(pictures: &[(Vec<u8>, bool)], kept: &[[u8; 3]]) -> Palette {
        let mut best: Option<(f32, Palette)> = None;
        let chroma = if pictures.iter().all(|p| p.1) { OWN_MULTI_CHROMA } else { CHROMA };
        // To udgangspunkter: C64'ens farver og de hyppigste i billederne.
        let mut common = std::collections::HashMap::<[u8; 3], usize>::new();
        for (rgba, _) in pictures {
            for p in rgba.chunks(4) {
                *common.entry([p[0] & 0xf0, p[1] & 0xf0, p[2] & 0xf0]).or_default() += 1;
            }
        }
        let mut common: Vec<_> = common.into_iter().collect();
        common.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let mut spread = C64;
        let locked: Vec<[u8; 3]> = [[0u8; 3], [255; 3]].iter().chain(kept).copied().collect();
        let mut chosen = locked.clone();
        for (c, _) in &common {
            if chosen.len() < 16 && chosen.iter().all(|&o| dist(lab(o), lab(*c)) > 0.008) {
                chosen.push(*c);
            }
        }
        spread[..chosen.len()].copy_from_slice(&chosen);
        for mut start in [C64, spread] {
            start[..locked.len()].copy_from_slice(&locked);
            let mut pal = Palette::new(start, true, chroma);
            for round in 0..8 {
                let mut sum = [[0f64; 4]; 16];
                let mut error = 0f32;
                for (rgba, multi) in pictures {
                    let img = chunky(&pal, rgba, *multi);
                    let bg = if *multi { pal.background(&img) } else { 0 };
                    let shown = Palette::shown(&pal.encode(&img, bg));
                    for i in 0..W * H {
                        let v = shown.px[i / W * shown.w + i % W * shown.w / W] as usize;
                        let c = [rgba[i * 4], rgba[i * 4 + 1], rgba[i * 4 + 2]];
                        error += pal.d(lab(c), pal.c64[v]);
                        for k in 0..3 {
                            sum[v][k] += linear(c[k]) as f64;
                        }
                        sum[v][3] += 1.0;
                    }
                }
                if best.as_ref().is_none_or(|b| error < b.0) {
                    best = Some((error, Palette::new(pal.rgb, true, chroma)));
                }
                if round == 7 {
                    break;
                }
                let mut rgb = pal.rgb;
                for (c, s) in sum.iter().enumerate().skip(locked.len()) {
                    if s[3] > 0.0 {
                        rgb[c] = std::array::from_fn(|k| gamma((s[k] / s[3]) as f32));
                    }
                }
                pal = Palette::new(rgb, true, chroma);
            }
        }
        best.expect("a palette").1
    }

    /// De `n` farver foruden `fixed`, der giver mindst fejl i cellen, og fejlen.
    fn choose(&self, px: &[[f32; 16]], fixed: Option<u8>, n: usize) -> (f32, Vec<u8>) {
        // I multicolour proeves alle farver: en, der ikke er bedst for noget punkt, kan vaere
        // det bedste kompromis for flere.
        if let (3, Some(bg)) = (n, fixed) {
            return Self::triple(px, bg);
        }
        // Kandidaterne er de farver, der passer bedst til et af punkterne (med egne farver de
        // to bedste i multicolour, for et punkt daekker to kildefarver).
        let mut used = [false; 16];
        for cost in px {
            let mut order: [u8; 16] = std::array::from_fn(|c| c as u8);
            order.sort_by(|&a, &b| cost[a as usize].total_cmp(&cost[b as usize]));
            order[..1].iter().for_each(|&c| used[c as usize] = true);
        }
        let used: Vec<u8> = (0..16).filter(|&c| used[c as usize] && Some(c) != fixed).collect();
        let error = |set: &[u8]| -> f32 {
            px.iter().map(|cost| set.iter().chain(&fixed).map(|&s| cost[s as usize]).fold(f32::MAX, f32::min)).sum()
        };
        if used.len() <= n {
            let mut set = used;
            set.resize(n, 0);
            return (error(&set), set);
        }
        // Alle udvalg af n af kandidaterne.
        (0u32..1 << used.len()).filter(|m| m.count_ones() as usize == n).map(|m| {
            let set: Vec<u8> = (0..used.len()).filter(|i| m >> i & 1 == 1).map(|i| used[i]).collect();
            (error(&set), set)
        }).min_by(|a, b| a.0.total_cmp(&b.0)).expect("a set")
    }

    fn triple(px: &[[f32; 16]], bg: u8) -> (f32, Vec<u8>) {
        // Fejlen pr. punkt for hver farve, naar baggrunden ogsaa kan bruges.
        let mut m = [[0f32; 32]; 16];
        for (i, cost) in px.iter().enumerate() {
            for c in 0..16 {
                m[c][i] = cost[c].min(cost[bg as usize]);
            }
        }
        let others: Vec<usize> = (0..16).filter(|&c| c != bg as usize).collect();
        let mut best = (f32::MAX, [0usize; 3]);
        for (x, &a) in others.iter().enumerate() {
            for (y, &b) in others.iter().enumerate().skip(x + 1) {
                let ab: [f32; 32] = std::array::from_fn(|i| m[a][i].min(m[b][i]));
                for &c in &others[y + 1..] {
                    let mut sum = 0.0;
                    for i in 0..32 {
                        sum += ab[i].min(m[c][i]);
                    }
                    if sum < best.0 {
                        best = (sum, [a, b, c]);
                    }
                }
            }
        }
        (best.0, best.1.map(|c| c as u8).to_vec())
    }

    fn cell(img: &Chunky, c: usize) -> Vec<[f32; 16]> {
        let cw = img.w / 40;
        (0..8 * cw).map(|i| img.cost[(c / 40 * 8 + i / cw) * img.w + c % 40 * cw + i % cw]).collect()
    }

    /// Multicolour-baggrunden, der giver mindst fejl.
    fn background(&self, img: &Chunky) -> u8 {
        let cells: Vec<Vec<[f32; 16]>> = (0..1000).map(|c| Self::cell(img, c)).collect();
        (0..16).map(|bg| (cells.iter().map(|p| self.choose(p, Some(bg), 3).0).sum::<f32>(), bg))
            .min_by(|a, b| a.0.total_cmp(&b.0)).expect("a colour").1
    }

    fn encode(&self, img: &Chunky, bg: u8) -> Screen {
        let multi = img.w == W / 2;
        let mut out = Screen { multi, bg: if multi { bg } else { 0 }, bitmap: Vec::new(), screen: Vec::new(), cram: Vec::new() };
        for c in 0..1000 {
            let px = Self::cell(img, c);
            let near = |p: &[f32; 16], set: &[u8]| {
                (0..set.len()).min_by(|&a, &b| p[set[a] as usize].total_cmp(&p[set[b] as usize])).expect("a colour") as u8
            };
            if multi {
                let (_, s) = self.choose(&px, Some(bg), 3);
                let set = [bg, s[0], s[1], s[2]];
                for row in px.chunks(4) {
                    out.bitmap.push(row.iter().fold(0, |v, &p| v << 2 | near(&p, &set)));
                }
                out.screen.push(s[0] << 4 | s[1]);
                out.cram.push(s[2]);
            } else {
                let (_, s) = self.choose(&px, None, 2);
                for row in px.chunks(8) {
                    out.bitmap.push(row.iter().fold(0, |v, &p| v << 1 | (near(&p, &s) ^ 1)));
                }
                out.screen.push(s[0] << 4 | s[1]);
                out.cram.push(0);
            }
        }
        out
    }

    /// Farven paa hvert punkt, som skaermen viser det (i billedets egen bredde).
    fn shown(s: &Screen) -> Chunky {
        let w = if s.multi { W / 2 } else { W };
        let px = (0..w * H).map(|i| {
            let (x, y) = (i % w, i / w);
            let cw = w / 40;
            let c = y / 8 * 40 + x / cw;
            let byte = s.bitmap[c * 8 + y % 8];
            if s.multi {
                [s.bg, s.screen[c] >> 4, s.screen[c] & 15, s.cram[c]][(byte >> (6 - x % 4 * 2) & 3) as usize]
            } else if byte >> (7 - x % 8) & 1 == 1 {
                s.screen[c] >> 4
            } else {
                s.screen[c] & 15
            }
        }).collect();
        Chunky { w, px, cost: Vec::new() }
    }
}

/// Et rektangel af celler.
#[derive(Clone, Copy, Debug, Default)]
struct Rect {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}

impl Rect {
    fn union(self, o: Rect) -> Rect {
        if self.w == 0 {
            return o;
        }
        if o.w == 0 {
            return self;
        }
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        Rect { x, y, w: (self.x + self.w).max(o.x + o.w) - x, h: (self.y + self.h).max(o.y + o.h) - y }
    }

    fn overlaps(self, o: Rect) -> bool {
        self.w > 0 && o.w > 0 && self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }
}

/// De celler, hvor `b` afviger fra `a`.
fn changed(a: &Screen, b: &Screen) -> Rect {
    (0..1000).filter(|&c| a.screen[c] != b.screen[c] || a.cram[c] != b.cram[c] || a.bitmap[c * 8..][..8] != b.bitmap[c * 8..][..8])
        .fold(Rect::default(), |r, c| r.union(Rect { x: c % 40, y: c / 40, w: 1, h: 1 }))
}

/// En lap: x, y, bredde, hoejde, bitmap raekke for raekke, skaermfarver, farveram.
fn patch(from: &Screen, r: Rect) -> Vec<u8> {
    let mut out = vec![r.x as u8, r.y as u8, r.w as u8, r.h as u8];
    for y in r.y..r.y + r.h {
        out.extend(&from.bitmap[(y * 40 + r.x) * 8..][..r.w * 8]);
    }
    for part in [&from.screen, &from.cram] {
        for y in r.y..r.y + r.h {
            out.extend(&part[y * 40 + r.x..][..r.w]);
        }
    }
    out
}

fn apply(to: &mut Screen, p: &[u8]) {
    let [x, y, w, h] = [p[0], p[1], p[2], p[3]].map(usize::from);
    for r in 0..h {
        to.bitmap[((y + r) * 40 + x) * 8..][..w * 8].copy_from_slice(&p[4 + r * w * 8..][..w * 8]);
        to.screen[(y + r) * 40 + x..][..w].copy_from_slice(&p[4 + w * h * 8 + r * w..][..w]);
        to.cram[(y + r) * 40 + x..][..w].copy_from_slice(&p[4 + w * h * 9 + r * w..][..w]);
    }
}

/// Et helt billede: bitmap, skaermfarver, farveram, baggrund og $D016.
fn whole(s: &Screen) -> Vec<u8> {
    [&s.bitmap[..], &s.screen, &s.cram, &[s.bg, if s.multi { 0xd8 } else { 0xc8 }]].concat()
}

/// En strimmel med tekst i panelets skrift fra raekke `row`, midt om kolonne `middle`. I
/// multicolour er hvert af skriftens punkter to brede og to hoeje, ellers kan det ikke laeses,
/// saa en linje er hoejst 19 tegn og to tegnceller hoej; `words` deles ved `|`.
fn notice(pal: &Palette, art: &Art, (multi, bg): (bool, u8), (middle, row): (usize, usize), words: &str) -> Vec<u8> {
    let lines: Vec<String> = if multi { words.split('|').map(str::to_owned).collect() } else { vec![words.replace('|', " ")] };
    let chars = lines.iter().map(String::len).max().unwrap_or(0);
    let cw = if multi { 2 } else { 1 };
    let w = chars * cw + 2;
    let x = middle - w / 2;
    // Skriftens bund er den farve, et mellemrum er fyldt med; den og resten af raekken er sort.
    let bottom = art.panel_font[0].px[0];
    let px = if multi { W / 2 } else { W };
    let mut img = Chunky::plain(pal, px, vec![0; px * H]);
    for (n, line) in lines.iter().enumerate() {
        let mut c = Canvas::default();
        text::panel(art, &mut c.px, 0, 0, format!("{line:^chars$}").as_bytes());
        for y in 0..8 * cw {
            for i in 0..chars * 8 {
                let v = c.px.px[y / cw * W + i];
                if v != bottom && v != 0 {
                    img.set(pal, ((row + n * cw) * 8 + y) * px + (x + 1) * (px / 40) + i, if pal.own { 1 } else { 15 });
                }
            }
        }
    }
    patch(&pal.encode(&img, bg), Rect { x, y: row, w, h: lines.len() * cw })
}

fn save_png(dir: &str, name: &str, s: &Screen, rgb: &[[u8; 3]; 16]) {
    let img = Palette::shown(s);
    let mut out = vec![0u8; W * H * 3];
    for i in 0..W * H {
        let (x, y) = (i % W, i / W);
        out[i * 3..][..3].copy_from_slice(&rgb[img.px[y * img.w + x * img.w / W] as usize]);
    }
    let file = std::fs::File::create(format!("{dir}/{name}.png")).unwrap();
    let mut e = png::Encoder::new(file, W as u32, H as u32);
    e.set_color(png::ColorType::Rgb);
    e.write_header().unwrap().write_image_data(&out).unwrap();
}

/// Markoeren som to sprites: det lyse og omridset. Spidsen (8, 8) i pc'ens billede
/// laegges i spritens punkt (11, 10), hvor `irq.s` regner sigtekornets midte.
fn pointer(art: &Art, palette: &l2_app::canvas::Palette) -> Vec<u8> {
    let hand = &art.pointers.hand;
    let mut out = vec![0u8; 128];
    for (i, &v) in hand.px.iter().enumerate() {
        if v == CLEAR {
            continue;
        }
        let (x, y) = ((i % hand.w) as i32 + 3, (i / hand.w) as i32 + 2);
        if !(0..24).contains(&x) || !(0..21).contains(&y) {
            continue;
        }
        // Et haardwaresprites farver: oeverste halvdel af paletten.
        let [r, g, b] = l2_data::gfx::rgb(palette[16 + v as usize]);
        let light = (r as u32 * 3 + g as u32 * 6 + b as u32) / 10 > 96;
        out[usize::from(!light) * 64 + (y * 3 + x / 8) as usize] |= 0x80 >> (x % 8);
    }
    out
}

/// En skrift til multicolour: store bogstaver, tre punkter brede (M og W fem) og fem linjer,
/// der tegnes dobbelt saa hoeje. `name` skrives midt om `at`.
fn narrow(img: &mut [u8], name: &str, at: (usize, usize), colour: u8) {
    let glyph = |c: char| -> [&str; 5] {
        match c {
            'A' => [".#.", "#.#", "###", "#.#", "#.#"],
            'B' => ["##.", "#.#", "##.", "#.#", "##."],
            'C' => [".##", "#..", "#..", "#..", ".##"],
            'D' => ["##.", "#.#", "#.#", "#.#", "##."],
            'E' => ["###", "#..", "##.", "#..", "###"],
            'G' => [".##", "#..", "#.#", "#.#", ".##"],
            'H' => ["#.#", "#.#", "###", "#.#", "#.#"],
            'I' => ["###", ".#.", ".#.", ".#.", "###"],
            'L' => ["#..", "#..", "#..", "#..", "###"],
            'M' => ["#...#", "##.##", "#.#.#", "#...#", "#...#"],
            'N' => ["##.", "#.#", "#.#", "#.#", "#.#"],
            'O' => [".#.", "#.#", "#.#", "#.#", ".#."],
            'P' => ["##.", "#.#", "##.", "#..", "#.."],
            'R' => ["##.", "#.#", "##.", "#.#", "#.#"],
            'S' => [".##", "#..", ".#.", "..#", "##."],
            'T' => ["###", ".#.", ".#.", ".#.", ".#."],
            'U' => ["#.#", "#.#", "#.#", "#.#", "###"],
            'V' => ["#.#", "#.#", "#.#", "#.#", ".#."],
            'W' => ["#...#", "#...#", "#.#.#", "##.##", "#...#"],
            'Y' => ["#.#", "#.#", ".#.", ".#.", ".#."],
            _ => panic!("no glyph for {c}"),
        }
    };
    let width: usize = name.chars().map(|c| glyph(c)[0].len() + 1).sum::<usize>() - 1;
    let mut x = at.0 - width / 2;
    for c in name.chars() {
        let g = glyph(c);
        for y in 0..10 {
            for (i, b) in g[y / 2].bytes().enumerate() {
                if b == b'#' {
                    img[(at.1 - 5 + y) * W / 2 + x + i] = colour;
                }
            }
        }
        x += g[0].len() + 1;
    }
}

/// Alle numrene, regnet til paletterne for menu, kort og sider.
fn build(src: &l2_data::source::Folder, prog: &Arc<Program>, art: &Art, pals: [&Palette; 3], dir: Option<&str>) -> Vec<Vec<u8>> {
    let [menu_pal, map_pal, page_pal] = pals;
    let mut entries: Vec<Vec<u8>> = vec![Vec::new(); ENTRIES];
    let shot = |name: &str, h: &Screen, pal: &Palette| {
        if let Some(d) = dir {
            save_png(d, name, h, &pal.rgb);
        }
    };

    // Hovedmenuen og dens beskeder.
    let main_img = chunky(&menu_pal, &menus::main(&art).rgba(), true);
    let main = menu_pal.encode(&main_img, menu_pal.background(&main_img));
    shot("main", &main, &menu_pal);
    entries[MAIN] = whole(&main);
    // Paa forhaandsvisningen er der plads over banekortet, til hoejre for evnerne.
    for (i, (multi, at, words)) in [
        (true, (20, 13), "OEVEBANERNE ER|IKKE MED ENDNU"),
        (true, (20, 15), "INTET GEMT SPIL"),
        (true, (20, 15), "SPILLET ER GEMT"),
        (true, (20, 15), "SPILLET ER HENTET"),
        (false, (29, 7), "INGEN BANEDATA"),
        (false, (29, 7), "IKKE SPILBAR|ENDNU"),
        (true, (20, 13), "KUNNE IKKE GEMME|PAA SD/USB"),
    ].into_iter().enumerate() {
        let (pal, bg) = if multi { (&menu_pal, main.bg) } else { (&page_pal, 0) };
        entries[NOTICE + i] = notice(pal, &art, (multi, bg), at, words);
    }

    // Stammekortet: grunden, og talismanens stykker og navnene som stempler, C64'en laegger paa.
    // Grunden gemmes, som cellerne viser den, saa C64'en faar det samme, naar den tegner en om.
    let ground_canvas = Map::default().ground(&art);
    let ground_img = chunky(&map_pal, &ground_canvas.rgba(), true);
    let map = map_pal.encode(&ground_img, map_pal.background(&ground_img));
    shot("map", &map, &map_pal);
    entries[MAP] = whole(&map);
    let ground = Palette::shown(&map).px;
    entries[MAP_PIXELS] = ground.clone();

    // MAP_DATA: farveafstande 16x16, stammen under hver celle og talismanens stempler. Alt er
    // lagt paa tegnceller paa forhaand, saa C64'en kun skal kopiere 64 byte pr. celle: 12
    // stykker x 0-10 klarede baner i tegneraekkefoelge, saa 12 navne. En post er 8 byte:
    // cellerne x, y, bredde, hoejde, u24 plads (fra MAP_DATA) og stammen. 255 er klart.
    let mut data = Vec::new();
    for a in 0..16 {
        for b in 0..16 {
            data.push((map_pal.dist[a][b].sqrt() * 110.0).min(255.0) as u8);
        }
    }
    for cell in 0..1000 {
        data.push(menus::tribe_at(&art, ((cell % 40 * 8 + 4) as i16, (cell / 40 * 8 + 4) as i16)) as u8);
    }
    let table = data.len() + (TRIBES * (LEVELS + 1) + TRIBES) * 8;
    let mut pixels: Vec<u8> = Vec::new();
    // `at` giver farven paa et multicolour-punkt, `area` er stemplets x0, y0, x1, y1 paa skaermen.
    let mut stamp = |tribe: usize, area: [i32; 4], at: &dyn Fn(i32, i32) -> u8| {
        let [x0, y0, x1, y1] = area;
        let (x0, y0, x1, y1) = (x0.max(0) / 8, y0.max(0) / 8, (x1.min(W as i32) + 7) / 8, (y1.min(H as i32) + 7) / 8);
        let off = ((table + pixels.len()) as u32).to_le_bytes();
        data.extend([x0 as u8, y0 as u8, (x1 - x0).max(0) as u8, (y1 - y0).max(0) as u8, off[0], off[1], off[2], tribe as u8]);
        for cy in y0..y1 {
            for cx in x0..x1 {
                pixels.extend((0..32).map(|i| at(cx * 4 + i % 4, cy * 8 + i / 4)));
            }
        }
    };
    for i in 0..TRIBES {
        let tribe = (0..TRIBES).find(|&t| menus::piece_of(&art, t) == i).expect("every piece has a tribe");
        let f = art.world.sprites.frame(0, i).expect("piece");
        for done in 0..=LEVELS {
            let (x, y) = menus::piece_at(&art, i, 50 - 5 * done as i32);
            let (x, y) = (x + f.dx as i32, y + f.dy as i32);
            stamp(tribe, [x, y, x + f.image.w as i32, y + f.image.h as i32], &|mx, py| {
                // Multicolour-punktets to skaermpunkter; det foerste, stykket daekker.
                (mx * 2..mx * 2 + 2).find_map(|px| {
                    let (u, v) = (px - x, py - y);
                    if u < 0 || v < 0 || u >= f.image.w as i32 || v >= f.image.h as i32 {
                        return None;
                    }
                    let c = f.image.px[v as usize * f.image.w + u as usize];
                    (c != CLEAR).then(|| {
                        let (a, b) = map_pal.pick(l2_data::gfx::rgb(art.world.palette[c as usize & 31]));
                        if (mx + py) % 2 == 0 { a } else { b }
                    })
                }).unwrap_or(0xff)
            });
        }
    }
    // pc'ens navne finder skiltets plads; i multicolour er punkterne dobbelt saa brede, og
    // pc'ens bogstaver bliver ulaeselige, saa navnene skrives med `narrow` i stedet.
    let pc_names: Vec<Vec<u8>> = (0..TRIBES).map(|t| {
        let p = (0..200).flat_map(|y| (0..320).map(move |x| (x, y))).find(|&p| menus::tribe_at(&art, p) == t).unwrap();
        let mut c = ground_canvas.clone();
        menus::name(&art, &mut c, p);
        Palette::shown(&map_pal.encode(&chunky(&map_pal, &c.rgba(), true), map.bg)).px
    }).collect();
    let marked: Vec<usize> = (0..W / 2 * H).filter(|&i| pc_names.iter().any(|n| n[i] != ground[i])).collect();
    let middle = |f: fn(usize) -> usize| {
        (marked.iter().map(|&i| f(i)).min().unwrap() + marked.iter().map(|&i| f(i)).max().unwrap() + 1) / 2
    };
    let (mx, my) = (middle(|i| i % 160), middle(|i| i / 160));
    let named: Vec<Vec<u8>> = (0..TRIBES).map(|t| {
        // navnet staar i programmet, et pr. felt paa kortet (menus.rs: name)
        let sector = (0..TRIBES as u32).find(|&s| art.prog.u8(0xf026 + s) as usize % TRIBES == t).expect("a sector");
        let name = String::from_utf8_lossy(art.prog.bytes(0xf04a + sector * 8, 8).expect("a name")).to_uppercase();
        let mut n = ground.clone();
        narrow(&mut n, name.trim_matches(|c: char| !c.is_ascii_uppercase()), (mx, my), map_pal.like(1));
        n
    }).collect();
    // Rektanglet, der rummer alle navnene.
    let marked: Vec<usize> = (0..W / 2 * H).filter(|&i| named.iter().any(|n| n[i] != ground[i])).collect();
    let (x0, x1) = (marked.iter().map(|i| i % 160).min().unwrap(), marked.iter().map(|i| i % 160).max().unwrap() + 1);
    let label = [x0 as i32 * 2, (marked[0] / 160) as i32, x1 as i32 * 2, (marked[marked.len() - 1] / 160 + 1) as i32];
    for (t, n) in named.iter().enumerate() {
        stamp(t, label, &|x, y| {
            let i = y as usize * 160 + x as usize;
            if n[i] == ground[i] { 0xff } else { n[i] }
        });
    }
    assert_eq!(data.len(), table);
    data.extend(pixels);
    entries[MAP_DATA] = data;

    // Forhaandsvisningen.
    let mut assets: Vec<Option<Arc<Assets>>> = vec![None; TRIBES];
    for n in 0..TRIBES * LEVELS {
        let (tribe, level) = (n / LEVELS, n % LEVELS);
        let card = menus::card(src, tribe).unwrap();
        let l = Level::load(&prog, n).unwrap();
        let a = assets[l.style].get_or_insert_with(|| Arc::new(Assets::load(src, prog.clone(), l.style).unwrap())).clone();
        let mut sim = Sim::new(a, Arc::new(l), 60);
        sim.total = 0;
        let preview = |results: &Results, sim: &Sim| {
            let mut c = menus::preview(&art, &card, results, tribe, level, sim, 0);
            bare_icons(&art, &mut c);
            c
        };
        let draw_page = |results: &Results, sim: &Sim| page(&page_pal, &preview(results, sim), &art.menu_screen.px);
        let first = draw_page(&Results::default(), &sim);
        let render = |results: &Results, sim: &Sim| page_pal.encode(&draw_page(results, sim), 0);
        let base = page_pal.encode(&first, 0);
        entries[PREVIEW + n] = whole(&base);
        let mut rects = Vec::new();
        let mut shown = base.clone();
        for (i, medal) in [Medal::Bronze, Medal::Silver, Medal::Gold].into_iter().enumerate() {
            let mut r = Results::default();
            r.levels[tribe][level].1 = medal;
            // Lemmingen paa skamlen faar medaljens farve; ellers forsvinder den i kassen.
            let mut canvas = preview(&r, &sim);
            let mut figure = Image::new(W, H, CLEAR);
            let (x, y, colour) = [(0xa4, 0x48, 8), (0xae, 0x46, 15), (0xa9, 0x42, 7)][i];
            draw(&mut figure, &art.menu, 8, 0, x, y);
            for (to, &v) in canvas.px.px.iter_mut().zip(&figure.px) {
                if v != CLEAR {
                    *to = CLEAR;
                }
            }
            let mut img = page(&page_pal, &canvas, &art.menu_screen.px);
            let img_w = img.w;
            let step = W / img_w;
            for i in 0..img.px.len() {
                if (0..step).any(|p| figure.px[i / img_w * W + i % img_w * step + p] != CLEAR) {
                    img.set(page_pal, i, page_pal.like(colour));
                }
            }
            let h = page_pal.encode(&img, 0);
            let rect = changed(&base, &h);
            rects.push(rect);
            entries[LEVEL_PATCH + n * 5 + i] = patch(&h, rect);
        }
        let mut r = Results::default();
        r.levels[tribe][level].0 = 1;
        let h = render(&r, &sim);
        let arrow = changed(&base, &h);
        assert!(rects.iter().all(|m| !m.overlaps(arrow)), "level {n}: medal and arrow share cells");
        entries[LEVEL_PATCH + n * 5 + 3] = patch(&h, arrow);
        if level == 0 {
            for total in 1..=60 {
                sim.total = total;
                let h = render(&Results::default(), &sim);
                entries[COUNT + tribe * 60 + total - 1] = patch(&h, changed(&base, &h));
            }
        }
        if level == 0 || n == 3 {
            apply(&mut shown, &entries[LEVEL_PATCH + n * 5 + 2]);
            apply(&mut shown, &entries[LEVEL_PATCH + n * 5 + 3]);
            apply(&mut shown, &entries[COUNT + tribe * 60 + 59]);
            if tribe != 0 {
                apply(&mut shown, &entries[NOTICE + 5]);
            }
            shot(&format!("preview{n:03}"), &shown, &page_pal);
        }
    }

    // Resultatet: en skaerm pr. kommentar (den afgoer ogsaa medaljen).
    let drawn = |o: &Outcome| page(&page_pal, &menus::result(&art, o, 0x14), &art.menu_screen.px);
    let outcome = |saved, medal, complete| Outcome { total: 60, saved, gold_loss: 100, medal, complete };
    let result = |o: &Outcome| page_pal.encode(&drawn(o), 0);
    let none = result(&outcome(0, Medal::None, false));
    entries[RESULT_NONE] = whole(&none);
    shot("result-none", &none, &page_pal);
    for k in 1..=14usize {
        let (saved, medal) = match k {
            1..=6 => (60 - (37 - k), Medal::Bronze),
            7..=13 => (60 - (14 - k), Medal::Silver),
            _ => (60, Medal::Gold),
        };
        for complete in [false, true] {
            let o = outcome(saved, medal, complete);
            assert_eq!(menus::comment(&o), k);
            let h = result(&o);
            entries[RESULT + (k - 1) * 2 + complete as usize] = whole(&h);
            if !complete {
                shot(&format!("result{k:02}"), &h, &page_pal);
            }
        }
    }
    // Linjen "You saved N Lemmings": samme rektangel for alle tal.
    let lines: Vec<Screen> = (1..=60).map(|n| result(&outcome(n, Medal::Gold, false))).collect();
    let line = lines.iter().fold(Rect::default(), |r, h| r.union(changed(&lines[59], h)));
    for (i, h) in lines.iter().enumerate() {
        entries[SAVED + i] = patch(h, line);
    }
        entries[POINTER] = pointer(&art, &art.palette(0x4cc9c));

    entries
}

fn main() {
    let src = find_folder().expect("set L2_DATA to the game directory");
    let prog = Arc::new(Program::load(&src).unwrap());
    let art = Art::load(&src, prog.clone()).unwrap();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = args.iter().position(|a| a == "--png").map(|i| args[i + 1].clone());
    if let Some(d) = &dir {
        std::fs::create_dir_all(d).unwrap();
    }
    let fixed = Palette::new(C64, false, CHROMA);
    // Billederne, de egne paletter vaelges efter.
    let menu = vec![(menus::main(&art).rgba(), true)];
    let map = vec![(Map::default().ground(&art).rgba(), true)];
    let mut pages = Vec::new();
    for tribe in 0..TRIBES {
        let n = tribe * LEVELS;
        let l = Level::load(&prog, n).unwrap();
        let a = Arc::new(Assets::load(&src, prog.clone(), l.style).unwrap());
        let sim = Sim::new(a, Arc::new(l), 60);
        let mut c = menus::preview(&art, &menus::card(&src, tribe).unwrap(), &Results::default(), tribe, 0, &sim, 0);
        bare_icons(&art, &mut c);
        // uden stenbaggrunden, som paa skaermen
        let mut rgba = c.rgba();
        for (i, (&v, &u)) in c.px.px.iter().zip(&art.menu_screen.px).enumerate() {
            if v == u {
                rgba[i * 4..i * 4 + 3].fill(0);
            }
        }
        pages.push((rgba, false));
    }
    // og resultatsiderne, ogsaa uden baggrunden
    for (saved, medal) in [(0, Medal::None), (60, Medal::Gold), (50, Medal::Silver)] {
        let c = menus::result(&art, &Outcome { total: 60, saved, gold_loss: 0, medal, complete: false }, 0x14);
        let mut rgba = c.rgba();
        for (i, (&v, &u)) in c.px.px.iter().zip(&art.menu_screen.px).enumerate() {
            if v == u {
                rgba[i * 4..i * 4 + 3].fill(0);
            }
        }
        pages.push((rgba, false));
        pages.push((pages.last().unwrap().0.clone(), false));
    }
    let own = [Palette::fit(&menu, &[]), Palette::fit(&map, &[]), Palette::fit(&pages, &[YELLOW])];
    let colodore = dir.as_ref().map(|d| format!("{d}/colodore"));
    if let Some(d) = &colodore {
        std::fs::create_dir_all(d).unwrap();
    }
    let fixed_menu = Palette { table: false, ..Palette::new(C64, false, CHROMA) };
    let mut entries = build(&src, &prog, &art, [&fixed_menu, &fixed, &fixed], colodore.as_deref());
    entries[PALETTES] = Vec::new();
    let mut second = build(&src, &prog, &art, [&own[0], &own[1], &own[2]], dir.as_deref());
    second[PALETTES] = own.iter().flat_map(|p| p.rgb.concat()).collect();
    for p in &own {
        println!("palet: {}", p.rgb.map(|c| format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2])).join(" "));
    }
    entries.extend(second);

    let mut out = b"L2FE".to_vec();
    let size = 16 + ENTRIES * 8 + entries.iter().map(Vec::len).sum::<usize>();
    out.extend((size as u32).to_le_bytes());
    out.resize(16, 0);
    let mut at = 16 + ENTRIES * 8;
    for e in &entries {
        out.extend((at as u32).to_le_bytes());
        at += e.len();
    }
    for e in &entries {
        out.extend(e);
    }
    assert_eq!(out.len(), size);
    std::fs::write("c64/build/front.bin", &out).unwrap();
    println!("c64/build/front.bin: {size} byte");
}
