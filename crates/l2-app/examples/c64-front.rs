//! C64-udgavens skaermbilleder udenom selve banerne: hovedmenu, stammekort, banens
//! forhaandsvisning og resultatet. De tegnes med pc'ens egen kode og regnes om til C64'ens
//! bitmap i `c64/build/front.bin`, som `c64/pack.py` laegger efter musikken. Menu og kort er
//! multicolour, forhaandsvisning og resultat hires. `c64/front.c` viser dem.
//!
//!   cargo run --release -p l2-app --no-default-features --example c64-front -- [--png mappe]
//!
//! En skaerm er 8000 byte bitmap, 1000 byte skaermfarver, 1000 byte farveram, baggrunden
//! og $D016. Det, der skifter (tal, medalje, pil, tekststrimmel), er lapper: et rektangel
//! af tegnceller oven paa skaermen, evt. i flere billeder (animationerne).
//! Alt ligger to gange: foerst regnet til Colodore-paletten (VICE og maskiner uden
//! palet-kommandoen), saa til egne paletter, som C64 Ultimate selv kan saette
//! (menu, kort, sider). Det andet saet slutter med de tre paletter a 48 byte.
//! Intet nummer ligger hen over en 512 KB-graense (front.c deler ikke overfoersler).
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
const NOTICE: usize = 1; // 1..6
const MAP: usize = 8;
const MAP_DATA: usize = 9; // hoved, stammer, navne, steder og stykker (map_data)
const MAP_UNDER: usize = 10; // landskabet i stykkernes farver
const MAP_SCENERY: usize = 11; // det, der bevaeger sig, og navneskiltet
const PRACTICE: usize = 12; // valg af evner
const PRACTICE_TRIBE: usize = 13; // valg af stamme
const ICONS: usize = 14; // evnerne paa pladserne
const SKILL_NAMES: usize = 15;
const PODIUM: usize = 16; // bronze, soelv, guld: 21 billeder
const COIN: usize = 19; // bronze, soelv, guld: 8 billeder
const NEXT_ARROW: usize = 22;
const RESULT_NONE: usize = 23;
const RESULT: usize = 24; // + (kommentar - 1) * 2 + faerdig
const SAVED: usize = 52; // + antal - 1
const POINTER: usize = 112;
const PREVIEW: usize = 120;
const COUNT: usize = 240; // + antal - 1: 8 billeder
const PALETTES: usize = 300; // kun i det andet saet: menu, kort, sider
const ENTRIES: usize = 301;
/// Her ligger filen i REU'en (front.h FRONT_DATA).
const REU: usize = 0x100000;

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

/// Pc'ens billeder til siderne: uden stenene og med C64'ens skrift, og det samme uden
/// skrift, saa teksten kan kendes fra resten.
struct Pens {
    text: Art,
    blank: Art,
}

impl Pens {
    fn load(src: &l2_data::source::Folder, prog: &Arc<Program>) -> Pens {
        let load = |f: &dyn Fn(u8, &Image) -> Image| {
            let mut art = Art::load(src, prog.clone()).unwrap();
            art.font = art.font.iter().enumerate().map(|(i, g)| f(i as u8 + 33, g)).collect();
            art.menu_screen.px.fill(CLEAR);
            // rammen om pladsen er sprites
            art.skill_frame = std::array::from_fn(|_| Image::new(16, 1, CLEAR));
            art
        };
        Pens { text: load(&glyph), blank: load(&|_, g| Image::new(g.w, 1, CLEAR)) }
    }

    fn both(&self, f: &dyn Fn(&Art) -> Canvas) -> [Canvas; 2] {
        [f(&self.text), f(&self.blank)]
    }
}

/// Pc'ens skrift har tre toner; i en celle med to farver flyder de sammen, og smaa huller
/// lukkes ("g" blev til "s"). Her er alt skrift een farve uden omrids. g, p, q og y er
/// klemt over linjen paa pc og er tegnet om med hale (der er 12 linjer til hver), og b, n,
/// B, D, E, F, M og 5, som lignede t, m, N og S, har faaet deres huller tilbage.
fn glyph(c: u8, g: &Image) -> Image {
    const TOP: usize = 1;
    let rows: &[&str] = match c {
        b'g' => &["", "", "", " ### ##", "## ####", "##   ##", "##   ##", "##  ###", " ### ##", "     ##", "##  ###", " ##### "],
        b'p' => &["", "", "", "## ### ", "### ###", " ##  ##", " ##  ##", " ### ##", " ## ## ", " ##    ", " ##    ", "####   "],
        b'q' => &["", "", "", " ### ##", "### ###", "##  ## ", "##  ## ", "## ### ", " ## ## ", "    ## ", "    ## ", "   ####"],
        b'y' => &["", "", "", "##   ##", "##   ##", " ## ## ", " ## ## ", "  ###  ", "  ###  ", "   ##  ", "   #   ", "###    "],
        b'B' => &[" ###### ", " ##  ###", " ##   ##", " ##  ## ", " #####  ", " ##  ## ", " ##   ##", " ##  ###", " ###### "],
        b'E' => &[" #######", " #######", " ##    ", " ##    ", " #####  ", " ##    ", " ##    ", " #######", " #######"],
        b'F' => &[" #######", " #######", " ##    ", " ##    ", " #####  ", " ##    ", " ##    ", " ##    ", " ##    "],
        b'D' => &[" ###### ", " ##  ###", " ##   ##", " ##   ##", " ##   ##", " ##   ##", " ##   ##", " ##  ###", " ###### "],
        b'M' => &[" ##   ##", " ### ###", " #######", " ## # ##", " ## # ##", " ##   ##", " ##   ##", " ##   ##", " ##   ##"],
        b'n' => &["", "", "", " #####  ", " ##  ## ", " ##  ## ", " ##  ## ", " ##  ## ", " ##  ## "],
        b'b' => &[" ###    ", "  ##    ", "  ##    ", "  ####  ", "  ## ## ", "  ##  ##", "  ##  ##", "  ##  ##", " ###### "],
        b'5' => &[" #######", " ##     ", " ##     ", " ###### ", "     ###", "      ##", " ##   ##", " ### ###", "  ##### "],
        _ => {
            let px = g.px.iter().map(|&v| if v != CLEAR && v & 2 != 0 { 3 } else { CLEAR }).collect();
            return Image { px, ..g.clone() };
        }
    };
    let w = rows.iter().map(|r| r.len()).max().unwrap();
    let mut out = Image::new(w, TOP + rows.len(), CLEAR);
    for (y, row) in rows.iter().enumerate() {
        for (x, b) in row.bytes().enumerate() {
            if b == b'#' {
                out.px[(TOP + y) * w + x] = 3;
            }
        }
    }
    out
}

/// Banens navneskilt, stammens billede og banekortet (i tegnceller: x0, y0, x1, y1). Dér tages
/// de to farver, der passer bedst til billedet, i stedet for farvetabellens.
const ART: [[usize; 4]; 2] = [[18, 1, 39, 10], [18, 8, 40, 19]];
/// Evneikonerne paa forhaandsvisningen og paa oevesidens to steder, ogsaa i tegnceller.
const PREVIEW_ICONS: [[usize; 4]; 1] = [[0, 0, 5, 25]];
const PRACTICE_ICONS: [[usize; 4]; 2] = [[0, 0, 40, 15], [4, 21, 36, 25]];
const NONE: [[usize; 4]; 0] = [];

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

/// En side i hires. `c` er siden med og uden skrift; `art` og `icons` er i tegnceller.
fn page(pal: &Palette, [c, plain]: &[Canvas; 2], art: &[[usize; 4]], icons: &[[usize; 4]]) -> Chunky {
    let rgba = c.rgba();
    let mut img = chunky(pal, &rgba, false);
    let within = |list: &[[usize; 4]], cell: usize| list.iter().any(|&[x0, y0, x1, y1]| (x0..x1).contains(&(cell % 40)) && (y0..y1).contains(&(cell / 40)));
    for cell in 0..1000 {
        let all: [usize; 64] = std::array::from_fn(|i| (cell / 40 * 8 + i / 8) * W + cell % 40 * 8 + i % 8);
        let ink = |i: usize| c.px.px[i] != plain.px.px[i];
        if let Some(&i) = all.iter().find(|&&i| ink(i)) {
            // Skrift: bogstaverne i een farve paa det, der fylder mest bag dem.
            let text = pal.solid([rgba[i * 4], rgba[i * 4 + 1], rgba[i * 4 + 2]]);
            let mut count = [0usize; 16];
            all.iter().filter(|&&i| !ink(i)).for_each(|&i| count[if c.px.px[i] == CLEAR { 0 } else { img.px[i] as usize }] += 1);
            let ground = (0..16u8).max_by_key(|&v| (count[v as usize], v)).expect("a colour");
            all.iter().for_each(|&i| img.set(pal, i, if ink(i) { text } else { ground }));
            continue;
        }
        if within(art, cell) && all.iter().any(|&i| c.px.px[i] != CLEAR) {
            for (&i, v) in all.iter().zip(best_two(pal, &rgba, &all)) {
                img.set(pal, i, v);
            }
        }
        for &i in all.iter().filter(|&&i| c.px.px[i] == CLEAR) {
            img.set(pal, i, 0);
        }
        // Evneikonerne har panelets lilla korn og moerke skygger med sig. I en celle med to
        // farver vandt de over dragtens blaa, saa lemmingen blev lilla.
        if within(icons, cell) {
            for i in all {
                let [r, g, b] = [rgba[i * 4], rgba[i * 4 + 1], rgba[i * 4 + 2]];
                if (r > b && b > g) || (r <= 70 && g < 20 && b < 20) {
                    img.set(pal, i, 0);
                }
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

    /// Pc'ens farve som een farve i paletten.
    fn solid(&self, c: [u8; 3]) -> u8 {
        let (a, b) = self.pick(c);
        if a == 0 { b } else { a }
    }

    /// Den af vores faste farver (Colodore), som den vises i denne palet.
    fn like(&self, c: u8) -> u8 {
        if self.own { self.near(C64[c as usize]) } else { c }
    }

    /// Seksten farver til billederne: sort og hvid er laast (markoeren og teksten), resten
    /// flyttes skiftevis til gennemsnittet af de punkter, cellerne viser med dem.
    fn fit(pictures: &[(Vec<u8>, bool)], kept: &[[u8; 3]], ground: Option<u8>) -> Palette {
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
                    let bg = ground.unwrap_or_else(|| if *multi { pal.background(&img) } else { 0 });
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
#[derive(Clone, Copy, Debug, Default, PartialEq)]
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

/// Oeverste bit i en laps hoejde: farverammen er med.
const COLOURED: u8 = 0x80;

/// En lap: x, y, bredde, hoejde, og saa hvert billede: bitmap raekke for raekke, skaermfarver
/// og i multicolour farveram.
fn patches(r: Rect, frames: &[&Screen]) -> Vec<u8> {
    let multi = frames[0].multi;
    let mut out = vec![r.x as u8, r.y as u8, r.w as u8, r.h as u8 | if multi { COLOURED } else { 0 }];
    for from in frames {
        for y in r.y..r.y + r.h {
            out.extend(&from.bitmap[(y * 40 + r.x) * 8..][..r.w * 8]);
        }
        for part in [&from.screen, &from.cram].into_iter().take(1 + multi as usize) {
            for y in r.y..r.y + r.h {
                out.extend(&part[y * 40 + r.x..][..r.w]);
            }
        }
    }
    out
}

fn patch(from: &Screen, r: Rect) -> Vec<u8> {
    patches(r, &[from])
}

/// Laegger billede `frame` af en lap paa (kun hires: til proevebillederne).
fn apply(to: &mut Screen, p: &[u8], frame: usize) {
    let [x, y, w, h] = [p[0], p[1], p[2], p[3]].map(usize::from);
    let p = &p[4 + frame * w * h * 9..];
    for r in 0..h {
        to.bitmap[((y + r) * 40 + x) * 8..][..w * 8].copy_from_slice(&p[r * w * 8..][..w * 8]);
        to.screen[(y + r) * 40 + x..][..w].copy_from_slice(&p[w * h * 8 + r * w..][..w]);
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
    // Panelets skrift er engelsk: Aa er et A med ring over. B og D har dér saa smaa huller,
    // at "BANEDATA" lignede "HANEDATA".
    let own = |c: char| -> Option<[&str; 8]> {
        Some(match c {
            'Å' => ["  ##  ", " #  # ", "  ##  ", " #### ", "##  ##", "######", "##  ##", "      "],
            'B' => ["##### ", "##  ##", "##  ##", "##### ", "##  ##", "##  ##", "##### ", "      "],
            'D' => ["####  ", "## ## ", "##  ##", "##  ##", "##  ##", "## ## ", "####  ", "      "],
            _ => return None,
        })
    };
    let lines: Vec<String> = if multi { words.split('|').map(str::to_owned).collect() } else { vec![words.replace('|', " ")] };
    let chars = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    let cw = if multi { 2 } else { 1 };
    let w = chars * cw + 2;
    let x = middle - w / 2;
    // Skriftens bund er den farve, et mellemrum er fyldt med; den og resten af raekken er sort.
    let bottom = art.panel_font[0].px[0];
    let px = if multi { W / 2 } else { W };
    let mut img = Chunky::plain(pal, px, vec![0; px * H]);
    for (n, line) in lines.iter().enumerate() {
        let mut c = Canvas::default();
        let line: Vec<char> = format!("{line:^chars$}").chars().collect();
        text::panel(art, &mut c.px, 0, 0, &line.iter().map(|&c| if own(c).is_none() { c as u8 } else { b' ' }).collect::<Vec<u8>>());
        for (i, shape) in line.iter().enumerate().filter_map(|(i, &c)| own(c).map(|s| (i, s))) {
            for (y, row) in shape.iter().enumerate() {
                for (x, _) in row.bytes().enumerate().filter(|(_, b)| *b == b'#') {
                    c.px.px[y * W + i * 8 + x + 1] = if bottom == 1 { 2 } else { 1 };
                }
            }
        }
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
fn hand(hand: &Image, palette: &l2_app::canvas::Palette) -> Vec<u8> {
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

/// Haanden, haanden med tommel (mens der skiftes skaerm) og rammen om oevesidens plads:
/// to sprites i dobbelt hoejde, den hoejre otte punkter til hoejre for den venstre.
fn pointer(art: &Art) -> Vec<u8> {
    let palette = art.palette(0x4cc9c);
    let mut out = [hand(&art.pointers.hand, &palette), hand(&art.pointers.thumb, &palette)].concat();
    for right in [false, true] {
        let mut sprite = [0u8; 64];
        for y in 0..15 {
            for x in 0..24 {
                if y == 0 || y == 14 || if right { x >= 22 } else { x < 2 } {
                    sprite[y * 3 + x / 8] |= 0x80 >> (x % 8);
                }
            }
        }
        out.extend(sprite);
    }
    out
}

/// Pc'ens tabel over landskabets fem billeder: x, y, antal, ventetid.
fn scenery(art: &Art, k: usize) -> [usize; 4] {
    std::array::from_fn(|i| art.prog.u16((0xef5a + k * 12 + i * 2) as u32) as usize)
}

/// Stammekortet, saa C64'en kan bevaege det (c64/mapfront.s). Alle celler har sort baggrund,
/// og farverammen skifter aldrig. Hvor et af talismanens stykker er, faar cellen de to
/// skaermfarver `pair`, som stykkerne deler, og landskabet regnet om til dem.
struct Stage {
    pair: [u8; 2],
}

/// En celle i alle dens billeder: farveram og pr. billede skaermfarver, bitmap og "under".
type Cell = (u8, Vec<(u8, [u8; 8], [u8; 8])>);

impl Stage {
    fn error(px: &[[f32; 16]], set: [u8; 4]) -> f32 {
        px.iter().map(|c| set.iter().map(|&s| c[s as usize]).fold(f32::MAX, f32::min)).sum()
    }

    fn bits(px: &[[f32; 16]], set: [u8; 4]) -> [u8; 8] {
        std::array::from_fn(|y| px[y * 4..y * 4 + 4].iter().fold(0, |v, c| {
            v << 2 | (0..4).min_by(|&a, &b| c[set[a] as usize].total_cmp(&c[set[b] as usize])).expect("a colour") as u8
        }))
    }

    fn cell(&self, frames: &[Vec<[f32; 16]>], fixed: Option<u8>) -> Cell {
        let best = |px: &[[f32; 16]], c: u8| {
            let mut best = (f32::MAX, 0, 0);
            for a in 1..16u8 {
                // fejlen med sort, c og a er givet pr. punkt
                let have: [f32; 32] = std::array::from_fn(|i| px[i][0].min(px[i][c as usize]).min(px[i][a as usize]));
                for b in a..16u8 {
                    let e: f32 = (0..32).map(|i| have[i].min(px[i][b as usize])).sum();
                    if e < best.0 {
                        best = (e, a, b);
                    }
                }
            }
            best
        };
        let [p, q] = self.pair;
        let (_, c, sets) = fixed.map_or(0..16, |c| c..c + 1).map(|c| {
            let sets: Vec<_> = frames.iter().map(|px| best(px, c)).collect();
            let under: f32 = frames.iter().map(|px| Self::error(px, [0, p, q, c])).sum();
            (sets.iter().map(|s| s.0).sum::<f32>() + 0.25 * under, c, sets)
        }).min_by(|a, b| a.0.total_cmp(&b.0)).expect("a colour");
        (c, frames.iter().zip(sets).map(|(px, (_, a, b))| {
            // et par, der er stykkernes, skrives som deres: saa er cellen allerede "under"
            let (a, b) = if (a, b) == (q, p) { (p, q) } else { (a, b) };
            (a << 4 | b, Self::bits(px, [0, a, b, c]), Self::bits(px, [0, p, q, c]))
        }).collect())
    }
}

/// Kortets fire numre. Sider (256 byte) i MAP_DATA er regnet fra dets egen begyndelse, og
/// for landskabet fra MAP_SCENERY's; `main` lægger filens plads til (`relocate`).
fn world(pal: &Palette, art: &Art, show: &dyn Fn(&str, &Screen)) -> [Vec<u8>; 4] {
    let ground = Canvas { px: art.world.screen.clone(), palettes: vec![(0, art.world.palette)], ..Default::default() };
    let cost = |c: &Canvas| chunky(pal, &c.rgba(), true);
    let rect_of = |a: &Canvas, frames: &[Canvas]| {
        (0..W * H).filter(|&i| frames.iter().any(|f| f.px.px[i] != a.px.px[i]))
            .fold(Rect::default(), |r, i| r.union(Rect { x: i % W / 8, y: i / W / 8, w: 1, h: 1 }))
    };

    // Navnene. pc'ens finder skiltets midte; i multicolour er punkterne dobbelt saa brede, og
    // pc'ens bogstaver bliver ulaeselige, saa de skrives med `narrow` i stedet.
    let named: Vec<Canvas> = (0..TRIBES).map(|t| {
        let p = (0..200).flat_map(|y| (0..320).map(move |x| (x, y))).find(|&p| menus::tribe_at(art, p) == t).unwrap();
        let mut c = ground.clone();
        menus::name(art, &mut c, p);
        c
    }).collect();
    let marked: Vec<usize> = (0..W * H).filter(|&i| named.iter().any(|n| n.px.px[i] != ground.px.px[i])).collect();
    let middle = |f: fn(usize) -> usize| {
        (marked.iter().map(|&i| f(i)).min().unwrap() + marked.iter().map(|&i| f(i)).max().unwrap() + 1) / 2
    };
    // To punkter til hoejre for midten: i soejle 16 til venstre for skiltet er landskab, der
    // bevaeger sig.
    let at = (middle(|i| i % W) / 2 + 2, middle(|i| i / W));
    let names: Vec<Vec<u8>> = (0..TRIBES).map(|t| {
        // navnet staar i programmet, et pr. felt paa kortet (menus.rs: name)
        let sector = (0..TRIBES as u32).find(|&s| art.prog.u8(0xf026 + s) as usize % TRIBES == t).expect("a sector");
        let name = String::from_utf8_lossy(art.prog.bytes(0xf04a + sector * 8, 8).expect("a name")).to_uppercase();
        let mut n = vec![0; W / 2 * H];
        narrow(&mut n, name.trim_matches(|c: char| !c.is_ascii_uppercase()), at, 3);
        n
    }).collect();
    let label = (0..W / 2 * H).filter(|&i| names.iter().any(|n| n[i] != 0))
        .fold(Rect::default(), |r, i| r.union(Rect { x: i % 160 / 4, y: i / 160 / 8, w: 1, h: 1 }));

    // Landskabets billeder, og skiltet som et sjette, der aldrig skifter.
    let moving: Vec<Vec<Canvas>> = (0..5).map(|k| {
        let [x, y, n, _] = scenery(art, k);
        (0..n).map(|f| {
            let mut c = ground.clone();
            draw(&mut c.px, &art.world.sprites, k + 1, f, x as i32, y as i32);
            c
        }).collect()
    }).chain([vec![ground.clone()]]).collect();
    let rects: Vec<Rect> = (0..6).map(|k| {
        let mut r = if k == 5 { label } else { rect_of(&ground, &moving[k]) };
        if k < 5 && r.overlaps(label) {
            // boelgernes yderste punkter over skiltet staar stille
            r.w = label.x - r.x;
        }
        r
    }).collect();
    for (k, a) in rects.iter().enumerate() {
        assert!(a.w <= 9 || k == 5 && a.w * a.h * 8 <= 400, "{a:?}");
        assert!(rects[..k].iter().all(|b| !a.overlaps(*b)), "landskabets billeder ligger oven i hinanden: {rects:?}");
    }

    // Stykkernes punkter i multicolour: hvad de koster i hver farve; None er klart.
    let pieces: Vec<Vec<Option<[f32; 16]>>> = (0..TRIBES).map(|i| {
        let f = art.world.sprites.frame(0, i).expect("piece");
        assert!(f.dx == 0 && f.dy == 0 && f.image.w <= 32 && f.image.h <= 24);
        (0..16 * 24).map(|m| {
            let (x, y) = (m % 16 * 2, m / 16);
            let seen: Vec<u8> = (x..x + 2).filter(|&x| x < f.image.w && y < f.image.h).map(|x| f.image.px[y * f.image.w + x]).filter(|&v| v != CLEAR).collect();
            (!seen.is_empty()).then(|| {
                let c = seen.iter().map(|&v| lab(l2_data::gfx::rgb(art.world.palette[v as usize & 31])));
                c.fold([0.0; 16], |sum, p| std::array::from_fn(|k| sum[k] + pal.d(p, pal.c64[k])))
            })
        }).collect()
    }).collect();
    let all: Vec<[f32; 16]> = pieces.iter().flatten().flatten().copied().collect();
    let pair = (1..16u8).flat_map(|a| (a + 1..16).map(move |b| [a, b]))
        .min_by(|a, b| Stage::error(&all, [0, a[0], a[1], a[1]]).total_cmp(&Stage::error(&all, [0, b[0], b[1], b[1]]))).expect("a pair");
    let stage = Stage { pair };

    // Cellerne: landskabets i alle billeder paa en gang, resten hver for sig.
    let cells = |frames: &[Chunky], c: usize| frames.iter().map(|f| Palette::cell(f, c)).collect::<Vec<_>>();
    let still = [cost(&ground)];
    let mut screen = Screen { multi: true, bg: 0, bitmap: vec![0; 8000], screen: vec![0; 1000], cram: vec![0; 1000] };
    let mut under = vec![0u8; 8000];
    let mut put = |c: usize, (cram, frames): &Cell| {
        screen.cram[c] = *cram;
        screen.screen[c] = frames[0].0;
        screen.bitmap[c * 8..][..8].copy_from_slice(&frames[0].1);
        under[c * 8..][..8].copy_from_slice(&frames[0].2);
    };
    for c in 0..1000 {
        put(c, &stage.cell(&cells(&still, c), None));
    }
    let mut film = Vec::new();
    let mut head = Vec::new();
    for (k, r) in rects.iter().enumerate() {
        let frames: Vec<Chunky> = moving[k].iter().map(cost).collect();
        let made: Vec<Cell> = (0..r.w * r.h).map(|i| {
            let c = (r.y + i / r.w) * 40 + r.x + i % r.w;
            let cell = stage.cell(&cells(&frames, c), (k == 5).then_some(pal.like(1)));
            put(c, &cell);
            cell
        }).collect();
        film.resize(film.len().next_multiple_of(256), 0);
        let wait = if k == 5 { 0 } else { scenery(art, k)[3] };
        head.extend([r.x as u8, r.y as u8, r.w as u8, r.h as u8, frames.len() as u8, wait as u8]);
        head.extend(((film.len() / 256) as u16).to_le_bytes());
        for f in 0..frames.len() {
            for row in made.chunks(r.w) {
                film.extend(row.iter().flat_map(|c| c.1[f].1));
                film.extend(row.iter().map(|c| c.1[f].0));
                film.extend(row.iter().flat_map(|c| c.1[f].2));
            }
        }
    }

    // MAP_DATA: hovedet (front.c struct map_head), saa stammen under hver celle, navnene
    // (to sider hver), stedet for stykke i i afstand d (side 4 i, byte 8 d: celle + 8,
    // raekke + 8, linje, side) og stykkerne, forskudt 0-3 punkter: fem soejler a 40 linjer
    // (otte tomme foerst) og deres masker, to sider hver.
    const TRIBES_AT: usize = 1;
    const NAMES_AT: usize = TRIBES_AT + 4;
    const PLACES_AT: usize = NAMES_AT + 2 * TRIBES;
    const PIECES_AT: usize = PLACES_AT + 4 * TRIBES;
    assert_eq!(head.len(), 48);
    for at in [0, PLACES_AT, NAMES_AT, TRIBES_AT] {
        head.extend((at as u16).to_le_bytes());
    }
    head.extend([pair[0] << 4 | pair[1], 0, 0, 0]);
    let owner = |i: usize| (0..TRIBES).find(|&t| menus::piece_of(art, t) == i).expect("every piece has a tribe");
    head.extend((0..TRIBES).map(|i| owner(i) as u8));
    let mut data = head;
    data.resize(TRIBES_AT * 256, 0);
    data.extend((0..1000).map(|c| menus::tribe_at(art, ((c % 40 * 8 + 4) as i16, (c / 40 * 8 + 4) as i16)) as u8));
    data.resize(NAMES_AT * 256, 0);
    for (t, n) in names.iter().enumerate() {
        for i in 0..label.w * label.h * 8 {
            let (x, y) = (label.x + i / 8 % label.w, label.y * 8 + i / 8 / label.w * 8 + i % 8);
            data.push(n[y * 160 + x * 4..][..4].iter().fold(0, |v, p| v << 2 | p));
        }
        data.resize((NAMES_AT + (t + 1) * 2) * 256, 0);
    }
    for i in 0..TRIBES {
        for d in 0..128 {
            let (x, y) = menus::piece_at(art, i, d.min(70));
            let x = x & !1;
            let shape = PIECES_AT + (i * 4 + (x as usize >> 1 & 3)) * 2;
            data.extend([(x.div_euclid(8) + 8) as u8, (y.div_euclid(8) + 8) as u8, y.rem_euclid(8) as u8, shape as u8, (shape >> 8) as u8, 0, 0, 0]);
        }
    }
    assert_eq!(data.len(), PIECES_AT * 256);
    for piece in &pieces {
        for shift in 0..4 {
            let at = |x: usize, y: usize| (x >= shift && x < 16 + shift && (8..32).contains(&y)).then(|| piece[(y - 8) * 16 + x - shift]).flatten();
            for mask in [false, true] {
                for i in 0..200 {
                    data.push((0..4).fold(0, |v, x| v << 2 | match at(i / 40 * 4 + x, i % 40) {
                        Some(_) if mask => 0,
                        None if mask => 3,
                        Some(c) => (0..3).min_by(|&a, &b| c[[0, pair[0], pair[1]][a] as usize].total_cmp(&c[[0, pair[0], pair[1]][b] as usize])).expect("a colour") as u8,
                        None => 0,
                    }));
                }
            }
            data.resize(data.len().next_multiple_of(256), 0);
        }
    }
    show("map", &screen);
    for (name, d) in [("map-pieces", 25), ("map-gathered", 0)] {
        show(name, &composed(&screen, &under, &data, pair, [PLACES_AT, NAMES_AT], label, d));
    }
    println!("kort: stykkernes farver {pair:?}, landskab {rects:?}, {} + {} byte", data.len(), film.len());
    [whole(&screen), data, under, film]
}

/// Kortets numre skal begynde paa en side; siderne i hovedet og stedtabellen bliver
/// REU'ens.
fn relocate(entries: &mut [Vec<u8>], at: &[usize]) {
    for set in [0, ENTRIES] {
        let page = |n: usize| ((REU + at[set + n]) / 256) as u16;
        let (own, film, under) = (page(MAP_DATA), page(MAP_SCENERY), page(MAP_UNDER));
        let data = &mut entries[set + MAP_DATA];
        let mut add = |i: usize, by: u16| {
            let v = u16::from_le_bytes([data[i], data[i + 1]]) + by;
            data[i..i + 2].copy_from_slice(&v.to_le_bytes());
        };
        (0..6).for_each(|k| add(k * 8 + 6, film));
        add(48, under);
        (50..56).step_by(2).for_each(|i| add(i, own));
        let places = (u16::from_le_bytes([entries[set + MAP_DATA][50], entries[set + MAP_DATA][51]]) - own) as usize * 256;
        let data = &mut entries[set + MAP_DATA];
        for i in 0..TRIBES * 128 {
            let i = places + i * 8 + 3;
            let v = u16::from_le_bytes([data[i], data[i + 1]]) + own;
            data[i..i + 2].copy_from_slice(&v.to_le_bytes());
        }
    }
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

/// Kortet med stykkerne i afstanden `d` og et navn, sat sammen som c64/mapfront.s goer det.
fn composed(map: &Screen, under: &[u8], data: &[u8], pair: [u8; 2], [places, names]: [usize; 2], label: Rect, d: usize) -> Screen {
    let mut s = map.clone();
    let hues = pair[0] << 4 | pair[1];
    for i in 0..TRIBES {
        let p = &data[places * 256 + i * 1024 + d * 8..][..5];
        let shape = &data[(p[3] as usize | (p[4] as usize) << 8) * 256..][..400];
        for c in 0..20 {
            let (x, y) = ((p[0] as usize + c % 5).wrapping_sub(8), (p[1] as usize + c / 5).wrapping_sub(8));
            let from = c % 5 * 40 + c / 5 * 8 + 8 - p[2] as usize;
            let mask = &shape[200 + from..][..8];
            if x >= 40 || y >= 25 || mask.iter().all(|&m| m == 0xff) {
                continue;
            }
            let c = y * 40 + x;
            for k in 0..8 {
                let was = if s.screen[c] == hues { s.bitmap[c * 8 + k] } else { under[c * 8 + k] };
                s.bitmap[c * 8 + k] = was & mask[k] | shape[from + k];
            }
            s.screen[c] = hues;
        }
    }
    for i in 0..label.w * label.h * 8 {
        s.bitmap[((label.y + i / 8 / label.w) * 40 + label.x + i / 8 % label.w) * 8 + i % 8] |= data[names * 256 + i];
    }
    s
}

/// Alle numrene, regnet til paletterne for menu, kort og sider.
fn build(src: &l2_data::source::Folder, prog: &Arc<Program>, art: &Art, pens: &Pens, pals: [&Palette; 3], dir: Option<&str>) -> Vec<Vec<u8>> {
    let [menu_pal, map_pal, page_pal] = pals;
    let mut entries: Vec<Vec<u8>> = vec![Vec::new(); ENTRIES];
    let shot = |name: &str, h: &Screen, pal: &Palette| {
        if let Some(d) = dir {
            save_png(d, name, h, &pal.rgb);
        }
    };

    // Hovedmenuen og dens beskeder.
    let main_img = chunky(menu_pal, &menus::main(art).rgba(), true);
    let main = menu_pal.encode(&main_img, menu_pal.background(&main_img));
    shot("main", &main, menu_pal);
    entries[MAIN] = whole(&main);
    // Paa forhaandsvisningen er der plads over banekortet, til hoejre for evnerne.
    for (i, (multi, at, words)) in [
        (true, (20, 15), "INTET GEMT SPIL"),
        (true, (20, 15), "SPILLET ER GEMT"),
        (true, (20, 15), "SPILLET ER HENTET"),
        (false, (29, 7), "INGEN BANEDATA"),
        (true, (20, 13), "KUNNE IKKE GEMME|PÅ SD/USB"),
        (true, (20, 15), "INGEN BANEDATA"),
    ].into_iter().enumerate() {
        let (pal, bg) = if multi { (menu_pal, main.bg) } else { (page_pal, 0) };
        entries[NOTICE + i] = notice(pal, art, (multi, bg), at, words);
        if multi {
            // til proevebillederne: lappen lagt paa menuen
            let mut s = main.clone();
            let e = &entries[NOTICE + i];
            let [x, y, w, h] = [e[0], e[1], e[2], e[3] & !COLOURED].map(usize::from);
            for r in 0..h {
                let c = (y + r) * 40 + x;
                s.bitmap[c * 8..][..w * 8].copy_from_slice(&e[4 + r * w * 8..][..w * 8]);
                s.screen[c..][..w].copy_from_slice(&e[4 + w * h * 8 + r * w..][..w]);
                s.cram[c..][..w].copy_from_slice(&e[4 + w * h * 9 + r * w..][..w]);
            }
            shot(&format!("notice{}", i + 1), &s, menu_pal);
        }
    }

    [entries[MAP], entries[MAP_DATA], entries[MAP_UNDER], entries[MAP_SCENERY]] = world(map_pal, art, &|n, s| shot(n, s, map_pal));

    // Oevesiderne: de 50 evner, billederne til de otte pladser, navnet paa evnen under
    // markoeren, og valget af stamme.
    const AWAY: (i16, i16) = (0, 160);
    let encode = |c: &[Canvas; 2], art: &[[usize; 4]], icons: &[[usize; 4]]| page_pal.encode(&page(page_pal, c, art, icons), 0);
    let practice = |p: &menus::Practice, mouse: (i16, i16)| {
        let mut c = pens.both(&|a| p.draw(a, mouse));
        for c in &mut c {
            bare_icons(art, c);
            // pladserne ligesaa: deres felt bliver til en streg med hak
            let mut tile = Image::new(W, H, CLEAR);
            (0..8).for_each(|i| draw(&mut tile, &art.panel, 2, 0, 32 + i * 32, 0xaa));
            for (to, &v) in c.px.px.iter_mut().zip(&tile.px) {
                if v != CLEAR && *to == v {
                    *to = CLEAR;
                }
            }
        }
        // navnet to linjer op: saa rammer det kun to raekker celler
        for c in &mut c {
            c.px.px.copy_within(125 * W..137 * W, 123 * W);
            c.px.px[135 * W..137 * W].fill(CLEAR);
        }
        let mut img = page(page_pal, &c, &NONE, &PRACTICE_ICONS);
        for x in 32..288 {
            for y in 170..if x % 32 == 0 || x % 32 == 31 { 174 } else { 171 } {
                img.set(page_pal, y * W + x, page_pal.like(12));
            }
        }
        page_pal.encode(&img, 0)
    };
    let empty = practice(&menus::Practice::default(), AWAY);
    entries[PRACTICE] = whole(&empty);
    let slots: Vec<Screen> = (1..=50).map(|id| {
        practice(&menus::Practice { skills: std::array::from_fn(|i| if i == 0 { id } else { 0 }), ..Default::default() }, AWAY)
    }).collect();
    let slot = Rect { x: 4, y: 21, w: 4, h: 4 };
    assert!(slots.iter().all(|s| { let r = changed(&empty, s); r.w == 0 || slot.union(r) == slot }));
    entries[ICONS] = patches(slot, &slots.iter().collect::<Vec<_>>());
    // Uden evne under markoeren er linjen tom: det foerste billede.
    let names: Vec<Screen> = [AWAY].into_iter().chain((0..50).map(|i| (i % 10 * 32 + 9, i / 10 * 24 + 9)))
        .map(|at| practice(&menus::Practice::default(), at)).collect();
    let line = names.iter().fold(Rect::default(), |r, s| r.union(changed(&empty, s)));
    assert_eq!((line.y, line.h), (15, 2), "{line:?}");
    entries[SKILL_NAMES] = patches(line, &names.iter().collect::<Vec<_>>());
    let tribes = encode(&pens.both(&|a| {
        let mut c = menus::Practice { skills: [1, 2, 3, 4, 5, 6, 7, 8], slot: 0, ready: true }.draw(a, AWAY);
        bare_icons(art, &mut c);
        c
    }), &NONE, &PRACTICE_ICONS[..1]);
    entries[PRACTICE_TRIBE] = whole(&tribes);
    if dir.is_some() {
        let mut s = empty.clone();
        apply(&mut s, &entries[SKILL_NAMES], 5);
        let mut icons = entries[ICONS].clone();
        for i in 0..5 {
            icons[0] = 4 + i as u8 * 4;
            apply(&mut s, &icons, [12, 13, 14, 16, 4][i]);
        }
        shot("practice", &s, page_pal);
        shot("practice-tribe", &tribes, page_pal);
    }

    // Forhaandsvisningen. Antallet, medaljen og pilen er lapper, der er ens paa alle baner.
    let mut assets: Vec<Option<Arc<Assets>>> = vec![None; TRIBES];
    for n in 0..TRIBES * LEVELS {
        let (tribe, level) = (n / LEVELS, n % LEVELS);
        let card = menus::card(src, tribe).unwrap();
        let l = Level::load(prog, n).unwrap();
        let a = assets[l.style].get_or_insert_with(|| Arc::new(Assets::load(src, prog.clone(), l.style).unwrap())).clone();
        let mut sim = Sim::new(a, Arc::new(l), 60);
        sim.total = 0;
        let preview = |results: &Results, sim: &Sim, frame: usize| {
            let mut c = pens.both(&|a| menus::preview(a, &card, results, tribe, level, sim, frame));
            c.iter_mut().for_each(|c| bare_icons(art, c));
            c
        };
        let base = encode(&preview(&Results::default(), &sim, 0), &ART, &PREVIEW_ICONS);
        entries[PREVIEW + n] = whole(&base);
        let same = |entry: &mut Vec<u8>, frames: &[Screen]| {
            let rect = frames.iter().fold(Rect::default(), |r, s| r.union(changed(&base, s)));
            let p = patches(rect, &frames.iter().collect::<Vec<_>>());
            if entry.is_empty() {
                *entry = p;
            } else {
                assert!(entry[..4] == p[..4] && entry[4..].starts_with(&p[4..]), "level {n}: another patch at {rect:?}");
            }
            rect
        };
        // Alle billeder paa den foerste bane; paa de andre kun, at lappen er den samme.
        let steps = if n == 0 { 8 } else { 1 };
        let mut rects = Vec::new();
        for (i, medal) in [Medal::Bronze, Medal::Silver, Medal::Gold].into_iter().enumerate() {
            let mut r = Results::default();
            r.levels[tribe][level].1 = medal;
            let frames: Vec<Screen> = (0..steps).map(|step| {
                // Lemmingen paa skamlen faar medaljens farve; ellers forsvinder den i kassen.
                let mut canvas = preview(&r, &sim, step * 4);
                let mut figure = Image::new(W, H, CLEAR);
                let (x, y, colour) = [(0xa4, 0x48, 8), (0xae, 0x46, 15), (0xa9, 0x42, 7)][i];
                draw(&mut figure, &art.menu, 8, step, x, y);
                for c in &mut canvas {
                    for (to, _) in c.px.px.iter_mut().zip(&figure.px).filter(|(_, v)| **v != CLEAR) {
                        *to = CLEAR;
                    }
                }
                let mut img = page(page_pal, &canvas, &ART, &PREVIEW_ICONS);
                for (i, _) in figure.px.iter().enumerate().filter(|(_, v)| **v != CLEAR) {
                    img.set(page_pal, i, page_pal.like(colour));
                }
                page_pal.encode(&img, 0)
            }).collect();
            rects.push(same(&mut entries[COIN + i], &frames));
        }
        if level + 1 < LEVELS {
            let mut r = Results::default();
            r.levels[tribe][level].0 = 1;
            let arrow = same(&mut entries[NEXT_ARROW], &[encode(&preview(&r, &sim, 0), &ART, &PREVIEW_ICONS)]);
            assert!(rects.iter().all(|m| !m.overlaps(arrow)), "level {n}: medal and arrow share cells");
        }
        if n == 0 {
            // Lemmingerne gaar: samme felt for alle tal, saa et billede daekker det foer.
            let frames: Vec<Vec<Screen>> = (1..=60).map(|total| {
                sim.total = total;
                (0..8).map(|step| encode(&preview(&Results::default(), &sim, step * 4), &ART, &PREVIEW_ICONS)).collect()
            }).collect();
            let rect = frames.iter().flatten().fold(Rect::default(), |r, s| r.union(changed(&base, s)));
            for (total, f) in frames.iter().enumerate() {
                entries[COUNT + total] = patches(rect, &f.iter().collect::<Vec<_>>());
            }
        }
        // Paa de andre baner skal feltet vaere det samme, naar der ingen er.
        let [x, y, w, h] = [0, 1, 2, 3].map(|i| entries[COUNT][i] as usize);
        for r in y..y + h {
            assert!(base.bitmap[(r * 40 + x) * 8..][..w * 8].iter().all(|&b| b == 0) || base.screen[r * 40 + x..][..w].iter().all(|&c| c == 0), "level {n}: something behind the count");
        }
        if level == 0 || n == 3 {
            let mut shown = base.clone();
            apply(&mut shown, &entries[COIN + 2], 2);
            apply(&mut shown, &entries[NEXT_ARROW], 0);
            apply(&mut shown, &entries[COUNT + 59 - tribe], tribe % 8);
            if tribe == 1 {
                apply(&mut shown, &entries[NOTICE + 3], 0);
            }
            shot(&format!("preview{n:03}"), &shown, page_pal);
        }
    }

    // Resultatet: en skaerm pr. kommentar (den afgoer ogsaa medaljen).
    let outcome = |saved, medal, complete| Outcome { total: 60, saved, gold_loss: 100, medal, complete };
    let result = |o: &Outcome, frame: usize| encode(&pens.both(&|a| menus::result(a, o, frame)), &NONE, &NONE);
    let none = result(&outcome(0, Medal::None, false), 0);
    entries[RESULT_NONE] = whole(&none);
    shot("result-none", &none, page_pal);
    for k in 1..=14usize {
        let (saved, medal) = match k {
            1..=6 => (60 - (37 - k), Medal::Bronze),
            7..=13 => (60 - (14 - k), Medal::Silver),
            _ => (60, Medal::Gold),
        };
        for complete in [false, true] {
            let o = outcome(saved, medal, complete);
            assert_eq!(menus::comment(&o), k);
            let h = result(&o, 0x14);
            entries[RESULT + (k - 1) * 2 + complete as usize] = whole(&h);
            if !complete {
                shot(&format!("result{k:02}"), &h, page_pal);
            }
        }
    }
    // Lemmingen paa skamlen: siden viser det sidste billede, C64'en spiller dem forfra.
    for (i, medal) in [Medal::Bronze, Medal::Silver, Medal::Gold].into_iter().enumerate() {
        let frames: Vec<Screen> = (0..=0x14).map(|f| result(&outcome(50, medal, false), f)).collect();
        let rect = frames.iter().fold(Rect::default(), |r, s| r.union(changed(&frames[0x14], s)));
        entries[PODIUM + i] = patches(rect, &frames.iter().collect::<Vec<_>>());
        for f in [3, 9] {
            shot(&format!("podium{i}-{f}"), &frames[f], page_pal);
        }
    }
    // Linjen "You saved N Lemmings": samme rektangel for alle tal.
    let lines: Vec<Screen> = (1..=60).map(|n| result(&outcome(n, Medal::Gold, false), 0x14)).collect();
    let line = lines.iter().fold(Rect::default(), |r, h| r.union(changed(&lines[59], h)));
    for (i, h) in lines.iter().enumerate() {
        entries[SAVED + i] = patch(h, line);
    }
    entries[POINTER] = pointer(art);
    entries
}

fn main() {
    let src = find_folder().expect("set L2_DATA to the game directory");
    let prog = Arc::new(Program::load(&src).unwrap());
    let art = Art::load(&src, prog.clone()).unwrap();
    let pens = Pens::load(&src, &prog);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = args.iter().position(|a| a == "--png").map(|i| args[i + 1].clone());
    if let Some(d) = &dir {
        std::fs::create_dir_all(d).unwrap();
    }
    let fixed = Palette::new(C64, false, CHROMA);
    // Billederne, de egne paletter vaelges efter.
    let menu = vec![(menus::main(&art).rgba(), true)];
    // Kortet med stykkerne samlet i midten og spredt.
    let map: Vec<_> = [0, 60].into_iter().map(|saved| {
        let mut r = Results::default();
        r.levels.iter_mut().flatten().for_each(|l| l.0 = saved);
        let mut m = Map::new(&art, &r);
        (0..70).for_each(|_| m.step(&art));
        (m.draw(&art, (160, 0)).rgba(), true)
    }).collect();
    let mut pages = Vec::new();
    // uden stenbaggrunden, som paa skaermen
    let mut add = |c: Canvas| {
        let mut rgba = c.rgba();
        for (to, _) in rgba.chunks_mut(4).zip(&c.px.px).filter(|(_, v)| **v == CLEAR) {
            to[..3].fill(0);
        }
        pages.push((rgba, false));
    };
    for tribe in 0..TRIBES {
        let l = Level::load(&prog, tribe * LEVELS).unwrap();
        let a = Arc::new(Assets::load(&src, prog.clone(), l.style).unwrap());
        let sim = Sim::new(a, Arc::new(l), 60);
        let mut c = menus::preview(&pens.text, &menus::card(&src, tribe).unwrap(), &Results::default(), tribe, 0, &sim, 0);
        bare_icons(&art, &mut c);
        add(c);
    }
    for (saved, medal) in [(0, Medal::None), (60, Medal::Gold), (50, Medal::Silver)] {
        let o = Outcome { total: 60, saved, gold_loss: 0, medal, complete: false };
        (0..2).for_each(|_| add(menus::result(&pens.text, &o, 0x14)));
    }
    let own = [Palette::fit(&menu, &[], None), Palette::fit(&map, &[], Some(0)), Palette::fit(&pages, &[YELLOW], None)];
    let colodore = dir.as_ref().map(|d| format!("{d}/colodore"));
    if let Some(d) = &colodore {
        std::fs::create_dir_all(d).unwrap();
    }
    let fixed_menu = Palette { table: false, ..Palette::new(C64, false, CHROMA) };
    let mut entries = build(&src, &prog, &art, &pens, [&fixed_menu, &fixed, &fixed], colodore.as_deref());
    let mut second = build(&src, &prog, &art, &pens, [&own[0], &own[1], &own[2]], dir.as_deref());
    second[PALETTES] = own.iter().flat_map(|p| p.rgb.concat()).collect();
    for p in &own {
        println!("palet: {}", p.rgb.map(|c| format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2])).join(" "));
    }
    entries.extend(second);

    // Pladserne: kortets paa hele sider, og intet hen over en 512 KB-graense.
    const BANK: usize = 0x80000;
    let mut end = 16 + entries.len() * 4;
    let at: Vec<usize> = entries.iter().enumerate().map(|(n, e)| {
        if (MAP..=MAP_SCENERY).contains(&(n % ENTRIES)) {
            end = end.next_multiple_of(256);
        }
        if e.len() > BANK - end % BANK {
            end = end.next_multiple_of(BANK);
        }
        end += e.len();
        end - e.len()
    }).collect();
    relocate(&mut entries, &at);
    assert!(end <= 0x400000, "front.bin er for stor: {end}");
    let mut out = vec![0; end];
    out[..4].copy_from_slice(b"L2FE");
    out[4..8].copy_from_slice(&(end as u32).to_le_bytes());
    for (i, (e, &at)) in entries.iter().zip(&at).enumerate() {
        out[16 + i * 4..][..4].copy_from_slice(&(at as u32).to_le_bytes());
        out[at..at + e.len()].copy_from_slice(e);
    }
    std::fs::write("c64/build/front.bin", &out).unwrap();
    println!("c64/build/front.bin: {end} byte");
}
