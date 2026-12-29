//! Spilskaermen til C64: lægger banens billede, panelet og lemmingernes
//! sprites i c64/build/reu<N>.reu (efter c64-reu). Se c64/asm/gfx.inc for
//! REU-kortet. Med `--png <mappe>` skrives ogsaa et proevebillede.
use l2_data::{gfx::CLEAR, level::Level, program::Program, source::find_folder};
use l2_sim::{Assets, Input, Sim, terrain::PLANE};

#[path = "common/anim.rs"]
mod anim;
use std::sync::Arc;

// Pc'ens tegning af panelet, uden vinduesbiblioteket.
#[allow(dead_code)]
#[path = "../../l2-app/src/art.rs"]
mod art;
#[path = "common/c64fx.rs"]
mod c64fx;
#[allow(dead_code)]
#[path = "../../l2-app/src/canvas.rs"]
mod canvas;
#[allow(dead_code)]
#[path = "../../l2-app/src/level_view.rs"]
mod level_view;
#[allow(dead_code)]
#[path = "../../l2-app/src/text.rs"]
mod text;
#[path = "common/c64_farver.rs"]
mod farver;
#[path = "common/c64_egne.rs"]
mod egne;
use art::Art;
use canvas::Canvas;

const HEADER: usize = 0x30000;
/// Evnenavnene i hovedet: 8 a NAME byte (view.c).
const NAMES: usize = 32;
const NAME: usize = 14;
/// Efter navnene: udsnittets start (kolonne, raekke) og rammens farver (streger, bund).
const START: usize = 0x30090;
/// Pc'ens tabel $37dcc: hvem der foerst faar en evne, en byte pr. tilstand (pick.c).
const RANKS: usize = 0x300a0;
/// Rammerne om evnen og om knappen, fire sprites hver (`frames`).
const FRAMES: usize = 0x30140;
const PANEL_BITMAP: usize = 0x30400;
const PANEL_SCREEN: usize = 0x30a40;
const PANEL_COLOUR: usize = 0x30b08;
const BITMAP: usize = 0x32000;
const SCREEN: usize = 0x3a000;
const COLOUR: usize = 0x3b000;
const ANIM_TABLE: usize = 0x5c000;
const SPRITES: usize = 0x5c400;
/// Herfra ligger effekterne (common/c64fx.rs).
const SPRITES_END: usize = c64fx::AT;
/// Oevebanerne (bane 120-123): alle evner skal kunne vaelges, og alle figurbilleder kan ikke
/// vaere i banens billede. De ligger i `c64/build/oeve.bin`, faelles for de fire, paa REU
/// $C0000 (efter musikken); tabellen paa ANIM_TABLE peger derhen. Panelets ikoner og
/// evnenavnene ligger i banebilledet, hvor figurerne ellers er; front.c skriver de otte valgte
/// i panelet og hovedet. Stammens kode ligger der ogsaa (ovl.py OEVE_AT = $60000).
const PRACTICE: usize = 120;
const PRACTICE_SPRITES: usize = 0xc0000;
/// 50 evner a 256 byte: navnet (14), saa fra 16 bitmap (4 x 4 celler), skaerm og farver.
const PRACTICE_ICONS: usize = SPRITES;
/// Tilstandene i C64-kernen (tribe.inc NSTATES).
const STATES: usize = 0x90;

/// Colodore-paletten: det faste saet regnes til den.
const COLODORE: [[u8; 3]; 16] = [
    [0x00, 0x00, 0x00], [0xff, 0xff, 0xff], [0x81, 0x33, 0x38], [0x75, 0xce, 0xc8],
    [0x8e, 0x3c, 0x97], [0x56, 0xac, 0x4d], [0x2e, 0x2c, 0x9b], [0xed, 0xf1, 0x71],
    [0x8e, 0x50, 0x29], [0x55, 0x38, 0x00], [0xc4, 0x6c, 0x71], [0x4a, 0x4a, 0x4a],
    [0x7b, 0x7b, 0x7b], [0xa9, 0xff, 0x9f], [0x70, 0x6d, 0xeb], [0xb2, 0xb2, 0xb2],
];

/// Paletten, der regnes til lige nu: Colodore eller banens egen (c64_egne.rs).
/// Bruges som en tabel (`C64[i]`, `C64.map(..)`), ogsaa af anim.rs.
struct Pal;
static C64: Pal = Pal;
thread_local! {
    static NOW: std::cell::Cell<&'static [[u8; 3]; 16]> = const { std::cell::Cell::new(&COLODORE) };
}

impl Pal {
    fn all(&self) -> &'static [[u8; 3]; 16] {
        NOW.get()
    }
    fn map<T>(&self, f: impl FnMut([u8; 3]) -> T) -> [T; 16] {
        self.all().map(f)
    }
}

impl std::ops::Index<usize> for Pal {
    type Output = [u8; 3];
    fn index(&self, i: usize) -> &[u8; 3] {
        &self.all()[i]
    }
}

/// Regnes der til banens egne farver?
fn own_colours() -> bool {
    !std::ptr::eq(C64.all(), &COLODORE)
}

/// Oklab, saa afstande svarer nogenlunde til det oejet ser.
fn lab(c: [f32; 3]) -> [f32; 3] {
    let lin = |v: f32| {
        let v = v / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    let [r, g, b] = c.map(lin);
    let l = (0.4122215 * r + 0.5363325 * g + 0.0514460 * b).cbrt();
    let m = (0.2119035 * r + 0.6806995 * g + 0.1073970 * b).cbrt();
    let s = (0.0883025 * r + 0.2817188 * g + 0.6299787 * b).cbrt();
    [
        0.2104543 * l + 0.7936178 * m - 0.0040720 * s,
        1.9779985 * l - 2.4285922 * m + 0.4505937 * s,
        0.0259040 * l + 0.7827718 * m - 0.8086758 * s,
    ]
}

/// Kuloer vejer tungere end lyshed, ellers bliver guld til graat og lyseroedt.
fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d = [0, 1, 2].map(|i| (a[i] - b[i]) * (a[i] - b[i]));
    0.6 * d[0] + 2.5 * (d[1] + d[2])
}

fn rgb(c: u16) -> [f32; 3] {
    [c >> 8, c >> 4, c].map(|v| ((v & 15) * 17) as f32)
}

fn near(p: [f32; 3]) -> usize {
    let p = lab(p);
    let d = |c: usize| dist(p, lab(C64[c].map(f32::from)));
    (0..16).min_by(|&a, &b| d(a).total_cmp(&d(b))).unwrap()
}

/// En multicolour-skaerm: 8 byte bitmap, en skaerm- og en farvebyte pr. celle.
struct Mc {
    bitmap: Vec<u8>,
    screen: Vec<u8>,
    colour: Vec<u8>,
}

/// `px` er 320-pixel-billedet (farver i RGB), `w` x `h` pixels.
///
/// `lem` er lemmingernes farver for bitmapkode 1-3. C64'en tegner dem oven i
/// banens billede med de koder, saa ledige pladser i en celle faar de farver,
/// og banens farver laegges paa den plads, der ligner dem mest.
fn convert(px: &[[f32; 3]], w: usize, h: usize, shared: Option<usize>, lem: Option<[usize; 3]>) -> (Mc, usize) {
    let c64 = C64.map(|c| lab(c.map(f32::from)));
    // To kildepixels bliver til een; farven er gennemsnittet.
    let half: Vec<[f32; 3]> = px.chunks_exact(2)
        .map(|p| lab([0, 1, 2].map(|i| (p[0][i] + p[1][i]) / 2.0)))
        .collect();
    let mut count = [0usize; 16];
    for &p in &half {
        count[(0..16).min_by(|&a, &b| dist(p, c64[a]).total_cmp(&dist(p, c64[b]))).unwrap()] += 1;
    }
    let bg = shared.unwrap_or_else(|| (0..16).max_by_key(|&c| count[c]).unwrap());
    let mw = w / 2;
    let mut out = Mc { bitmap: Vec::new(), screen: Vec::new(), colour: Vec::new() };
    for cy in 0..h / 8 {
        for cx in 0..mw / 4 {
            let d: Vec<[f32; 16]> = (0..32)
                .map(|i| half[(cy * 8 + i / 4) * mw + cx * 4 + i % 4])
                .map(|p| c64.map(|c| dist(p, c)))
                .collect();
            let mut best = (f32::MAX, [0; 3]);
            for a in 0..16 {
                for b in a..16 {
                    for c in b..16 {
                        let e: f32 = d.iter().map(|d| d[bg].min(d[a]).min(d[b]).min(d[c])).sum();
                        if e < best.0 {
                            best = (e, [a, b, c]);
                        }
                    }
                }
            }
            let pick = |d: &[f32; 16], c: [usize; 4]| (0..4).min_by(|&a, &b| d[c[a]].total_cmp(&d[c[b]])).unwrap();
            let set = match lem {
                Some(lem) => slots(&d, bg, best.1, lem, &c64),
                None => best.1,
            };
            let four = [bg, set[0], set[1], set[2]];
            for y in 0..8 {
                out.bitmap.push((0..4).fold(0u8, |b, x| b << 2 | pick(&d[y * 4 + x], four) as u8));
            }
            out.screen.push((set[0] << 4 | set[1]) as u8);
            out.colour.push(set[2] as u8);
        }
    }
    (out, bg)
}

/// Fordeler en celles farver paa de tre pladser (skaerm hoej, skaerm lav,
/// farve-RAM). Ubrugte pladser faar lemmingens farve.
fn slots(d: &[[f32; 16]], bg: usize, picked: [usize; 3], lem: [usize; 3], c64: &[[f32; 3]; 16]) -> [usize; 3] {
    // Hvor mange punkter bruger hver farve? Baggrunden har sin egen kode.
    let mut used: Vec<(usize, usize)> = Vec::new();
    for p in d {
        let c = *[bg, picked[0], picked[1], picked[2]].iter().min_by(|&&a, &&b| p[a].total_cmp(&p[b])).unwrap();
        if c != bg {
            match used.iter_mut().find(|u| u.0 == c) {
                Some(u) => u.1 += 1,
                None => used.push((c, 1)),
            }
        }
    }
    const ORDERS: [[usize; 3]; 6] = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
    let cost = |o: &[usize; 3]| {
        used.iter().zip(o).map(|(&(c, n), &slot)| {
            // Farve-RAM overskrives, hvor der bygges bro: helst den mindst brugte.
            dist(c64[c], c64[lem[slot]]) + if slot == 2 { n as f32 / 32.0 } else { 0.0 }
        }).sum::<f32>()
    };
    let best = ORDERS.iter().min_by(|a, b| cost(a).total_cmp(&cost(b))).unwrap();
    let mut set = lem;
    for (&(c, _), &slot) in used.iter().zip(best) {
        set[slot] = c;
    }
    set
}

/// Panelet (de nederste 40 linjer af pc'ens skaerm) i den palet, der er sat; linjen
/// med tekst skriver C64'en selv. C64'en har kun een baggrundsfarve, banens:
/// panelets egen bund bliver til den.
fn panel(canvas: &Canvas, bg: usize, fixed: bool) -> Mc {
    let pal = canvas.palettes.last().unwrap().1;
    let ground = panel_ground(canvas);
    let black = C64[bg].map(f32::from);
    let near = pal.map(|c| near(rgb(c)));
    let px: Vec<[f32; 3]> = (160 * 320..200 * 320)
        .map(|i| {
            // Som banerne: de to punkter blandes ikke. En blanding af blaa
            // og graa blev til lilla dragter.
            let i = (i & !1) + (i / 320 >> 1 & 1);
            let v = canvas.px.px[i];
            let (x, y) = (i % 320, i / 320);
            // v == 15: pc'ens egen tekst
            if text_line(x, y) || fixed && v == ground || v == 15 && y < 171 && x < 256 {
                black
            } else {
                let c = near[v as usize];
                C64[if fixed && c == 4 { 14 } else { c }].map(f32::from)
            }
        })
        .collect();
    convert(&px, 320, 40, Some(bg), None).0
}

fn panel_ground(canvas: &Canvas) -> u8 {
    let shown = &canvas.px.px[171 * 320..200 * 320];
    (0..=255u8).max_by_key(|&v| shown.iter().filter(|&&p| p == v).count()).unwrap()
}

/// Oevebanernes 50 evner (PRACTICE_ICONS): navnene, og ikonerne klippet ud af panelerne.
fn icons(art: &Art, canvases: &[Canvas], bg: usize, fixed: bool, reu: &mut [u8]) {
    for (group, canvas) in canvases.iter().enumerate() {
        let m = panel(canvas, bg, fixed);
        for i in 0..8.min(50 - group * 8) {
            let id = group * 8 + i + 1;
            let to = PRACTICE_ICONS + (id - 1) * 256;
            for (j, &c) in art.skill_name(id).iter().enumerate() {
                reu[to + j] = c.to_ascii_uppercase();
            }
            for k in 0..16 {
                let cell = 40 + k / 4 * 40 + i * 4 + k % 4;
                reu[to + 16 + k * 8..to + 24 + k * 8].copy_from_slice(&m.bitmap[cell * 8..cell * 8 + 8]);
                reu[to + 144 + k] = m.screen[cell];
                reu[to + 160 + k] = m.colour[cell];
            }
        }
    }
}

/// Tekstlinjen over evnerne skriver C64'en selv, paa naer pc'ens tre tegn foran tallene
/// (lemmingen, udgangen og uret).
fn text_line(x: usize, y: usize) -> bool {
    const SIGNS: [std::ops::Range<usize>; 3] = [136..144, 176..184, 208..224];
    y < 171 && x < 256 && !(y < 170 && SIGNS.iter().any(|s| s.contains(&x)))
}

/// Rammen om den valgte evne (eller knap) i dobbelt stoerrelse: een sprite med hele
/// rammen og tre med de streger, der skiftes til at lyse. `extra` raekker i midten goer
/// den hoejere: evnens ramme begynder to linjer over pc'ens, saa den ikke daekker tallet.
fn frames(halves: &[l2_data::gfx::Image; 2], extra: usize) -> Vec<u8> {
    let at = |x: usize, y: usize| halves[x / 16].px[y * halves[0].w + x % 16];
    let mut out = vec![0; 4 * 64];
    for y in 0..halves[0].h / 2 + extra {
        let from = if y > 7 { y - extra } else { y };
        for x in 0..16 {
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| at(x * 2 + i, from * 2 + j));
            if let Some(&v) = four.iter().find(|&&v| v != CLEAR && v != 0) {
                for shape in [0, v as usize] {
                    out[shape * 64 + y * 3 + x / 8] |= 0x80 >> (x % 8);
                }
            }
        }
    }
    out
}

/// Lemmingpixel: 0 klar, 1 = $D025, 2 = spritens farve, 3 = $D026.
/// `px` er 24x21 (farvenumre, 0 klar); to pixels bliver til een.
fn sprite(px: &[u8; 24 * 21]) -> [u8; 64] {
    let mut out = [0u8; 64];
    for y in 0..21 {
        for x in 0..12 {
            let (a, b) = (px[y * 24 + x * 2], px[y * 24 + x * 2 + 1]);
            // Haar foer hud foer krop, saa farverne overlever halveringen.
            let rank = |v: u8| [0, 1, 3, 2][v as usize];
            let v = if rank(a) >= rank(b) { a } else { b };
            out[y * 3 + x / 4] |= v << (6 - x % 4 * 2);
        }
    }
    out
}

/// Laegger et lemmingbillede i vinduet; (ox, oy) er billedets hjoerne der.
/// `high`: figurkoden for hver af pc'ens farver fra 4 og op.
fn window(w: usize, img: &[u8], ox: i32, oy: i32, high: &[u8; 32]) -> [u8; 24 * 21] {
    let mut out = [0u8; 24 * 21];
    for (i, &v) in img.iter().enumerate() {
        let (x, y) = (ox + (i % w) as i32, oy + (i / w) as i32);
        if v != CLEAR && (0..24).contains(&x) && (0..21).contains(&y) {
            out[(y * 24 + x) as usize] = if v < 4 { v } else { high[v as usize & 31] };
        }
    }
    out
}

fn main() {
    let src = find_folder().expect("set L2_DATA to the game directory");
    let prog = Arc::new(Program::load(&src).unwrap());
    let art = Art::load(&src, prog.clone()).unwrap();
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let png = args.iter().position(|a| a == "--png").map(|i| {
        let dir = args.remove(i + 1);
        args.remove(i);
        dir
    });
    let levels: Vec<usize> = if args.is_empty() { (0..124).collect() } else { args.iter().map(|a| a.parse().unwrap()).collect() };
    for n in levels {
        let path = format!("c64/build/reu{n}.reu");
        let mut reu = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e} (run c64-reu first)"));
        let level = Level::load(&prog, n).unwrap();
        let practice = n >= PRACTICE;
        let (skills, counts) = if practice { (std::array::from_fn(|i| i as u16 + 1), [99; 8]) } else { (level.skills, level.counts) };
        // Evnerne, billederne skal daekke.
        let ids: Vec<u8> = if practice { (1..=50).collect() } else { skills.map(|s| s as u8).to_vec() };
        // Tallene i panelet tegner C64'en selv.
        let mut level = level;
        level.counts = Default::default();
        if practice {
            level.skills = skills;
        }
        let level = Arc::new(level);
        let assets = Arc::new(Assets::load(&src, prog.clone(), level.style).unwrap());
        let mut s = Sim::new(assets, level, 60);
        // Lad klappen aabne, saa den staar som under spillet.
        for _ in 0..40 {
            s.pass(&Input::default());
        }
        // Kun det, der er i udsnittet, tegnes: se forbi hver af de andre luger.
        let at_start = s.scroll;
        for e in 1..4 {
            let [x, y] = [0, 2].map(|k| s.m.w(l2_sim::mem::ENTRANCES + e * 8 + k));
            if x != 0 || y != 0 {
                let within = |v: i16, lo: i16, hi: i16| v.min(hi).max(lo) & !15;
                let (lo, hi) = (s.level.min_scroll, s.level.max_scroll);
                s.scroll = (within(x - 176, lo.0, hi.0), within(y - 96, lo.1, hi.1));
                s.pass(&Input::default());
            }
        }
        s.scroll = at_start;
        s.counts = Default::default();
        let (w, h) = (s.cols * 16, s.rows * 8);
        let mut img = vec![0u8; w * h];
        for (i, v) in img.iter_mut().enumerate() {
            let (x, y) = (i % w, i / w);
            let (at, bit) = (y * s.cols + x / 16, 15 - x % 16);
            *v = (0..4).fold(0, |v, p| v | (s.planes.read((p * PLANE + at) as u32) >> bit & 1) << p) as u8;
        }
        // Luger, udgange og andre faste ting. Sprites staar i banens
        // koordinater; dem, der flytter sig, tegner C64'en selv (anim.rs).
        let under = img.clone();
        for sp in s.sprites.iter().filter(|sp| sp.bank == l2_sim::Bank::Style) {
            if !anim::moves(&s, sp) {
                anim::blit(&s, &mut img, sp.anim as usize, sp.frame as usize, sp.x, sp.y);
            }
        }
        let colours = s.a.style.colours;
        if let Some(dir) = &png {
            println!("bane {n}: pc-farver {}", colours.map(|c| format!("{c:03x}")).join(" "));
            let mut canvas = Canvas::default();
            level_view::render(&art, &s, (-64, -64), 0, &mut canvas);
            let pal = canvas.palettes.last().unwrap().1;
            let out: Vec<u8> = (0..200 * 320).flat_map(|i| {
                let (x, y) = (i % 320, i / 320);
                let c = match y {
                    160.. => pal[canvas.px.px[i] as usize],
                    _ if x < w && y < h => colours[img[y * w + x] as usize],
                    _ => 0,
                };
                rgb(c).map(|v| v as u8)
            }).collect();
            write_png(&format!("{dir}/pc{n}.png"), &out);
        }
        let look = farver::look(s.level.style);
        let px: Vec<[f32; 3]> = match &look {
            // Stammens egen tabel. De to punkter, der bliver til eet, faar
            // venstres og hoejres farve to linjer ad gangen, saa intet blandes,
            // tynde streger overlever, og skakmoenstre beholder begge farver.
            Some(l) => (0..img.len())
                .map(|i| {
                    let v = img[(i & !1) + (i / w >> 1 & 1)];
                    C64[l.colour(colours[v as usize]) as usize].map(f32::from)
                })
                .collect(),
            None => img.iter().map(|&v| rgb(colours[v as usize])).collect(),
        };
        let shared = look.as_ref().map(|l| l.colour(colours[0]) as usize);
        let mut lemming = match &look {
            Some(l) => l.lemming,
            // Uden tabel: hele dragten lyseblaa, ellers pc'ens naermeste farver.
            None => [14, near(rgb(colours[2])) as u8, near(rgb(colours[3])) as u8],
        };
        let (mut mc, bg) = convert(&px, w, h, shared, Some(lemming.map(usize::from)));
        // En figurfarve magen til baggrunden ville ikke kunne ses.
        if lemming.contains(&(bg as u8)) {
            for (i, c) in lemming.iter_mut().enumerate() {
                if *c == bg as u8 {
                    let p = lab(rgb(colours[i + 1]));
                    let d = |c: usize| dist(p, lab(C64[c].map(f32::from)));
                    *c = (0..16).filter(|&c| c != bg).min_by(|&a, &b| d(a).total_cmp(&d(b))).unwrap() as u8;
                }
            }
            mc = convert(&px, w, h, Some(bg), Some(lemming.map(usize::from))).0;
        }
        // Byggebrikkerne: pc'ens farve 7, og det, der haeldes ud: farve 4.
        let [brick, pour] = [7, 4].map(|v| {
            let c = match &look {
                Some(l) => l.colour(colours[v]),
                None => near(rgb(colours[v])) as u8,
            };
            // De skal kunne ses, ogsaa hvor man bygger ud i det tomme.
            if c == bg as u8 || look.is_some() && c == 11 { 15 } else { c }
        });
        assert!(mc.bitmap.len() <= SCREEN - BITMAP);
        let look_rgb = match &look {
            Some(l) => colours.map(|c| C64[l.colour(c) as usize].map(f32::from)),
            None => colours.map(rgb),
        };
        let anims = anim::build(&s, &under, &img, &mut mc, look_rgb, look.is_some(), bg, lemming.map(usize::from), SPRITES_END);

        // Rammen om den valgte evne skal ikke med: C64'en har den som sprites. Panelet tages
        // fra to billeder, hvor en evne i den anden halvdel er valgt.
        let render = |s: &mut Sim| {
            let [mut canvas, first] = [7, 0].map(|slot| {
                s.slot = slot;
                let mut canvas = Canvas::default();
                level_view::render(&art, s, (-64, -64), 0, &mut canvas);
                canvas
            });
            for i in (160 * 320..200 * 320).filter(|i| i % 320 >= 160) {
                canvas.px.px[i] = first.px.px[i];
            }
            canvas
        };
        // Panelet; paa oevebanerne ogsaa med de andre evner, otte ad gangen (ICONS).
        let mut canvases = vec![render(&mut s)];
        if practice {
            let picked = s.skills;
            for first in (9..=50).step_by(8) {
                s.skills = std::array::from_fn(|i| (first + i as u16).min(50));
                canvases.push(render(&mut s));
            }
            s.skills = picked;
        }
        let pm = panel(&canvases[0], bg, true);

        reu[HEADER..HEADER + NAMES + 8 * NAME].fill(0);
        for (i, &id) in skills.iter().enumerate() {
            let name = if id == 0 { prog.bytes(0xfc90, NAME).unwrap() } else { art.skill_name(id as usize) };
            for (j, &c) in name.iter().enumerate() {
                reu[HEADER + NAMES + i * NAME + j] = c.to_ascii_uppercase();
            }
        }
        println!("bane {n}: evner {}", String::from_utf8_lossy(&reu[HEADER + NAMES..HEADER + NAMES + 8 * NAME]).replace('\0', " "));
        // Scrollgraenser i celler, som pc'ens: oeverste venstre hjoerne er scroll + 16.
        let limit = |v: i16, max: usize| ((v as i32 + 16) / 8).clamp(0, max as i32) as u8;
        let (lo, hi) = (s.level.min_scroll, s.level.max_scroll);
        let (mx, my) = (s.cols * 2 - 40, s.rows - 20);
        reu[HEADER + 28..HEADER + 32].copy_from_slice(&[limit(lo.0, mx), limit(hi.0, mx), limit(lo.1, my), limit(hi.1, my)]);
        println!("bane {n}: scroll {lo:?}..{hi:?} -> celler {:?}", &reu[HEADER + 28..HEADER + 32]);
        let from = s.level.start_scroll;
        let start = [limit(from.0, mx).clamp(limit(lo.0, mx), limit(hi.0, mx)), limit(from.1, my).clamp(limit(lo.1, my), limit(hi.1, my))];
        println!("bane {n}: start {from:?} -> celle {start:?}{}", if [from.0, from.1].map(|v| (v + 16) / 8) == start.map(i16::from) && (from.0 | from.1) & 7 == 0 { "" } else { " AFVIGER" });
        // Rammen er pc'ens to farver: gule streger, der loeber rundt i den roede.
        let frame_colours = || [0xff0, 0xf00].map(|c| near(rgb(c)) as u8);
        reu[START..START + 2].copy_from_slice(&start);
        reu[START + 2..START + 4].copy_from_slice(&frame_colours());
        for state in 0..STATES {
            reu[RANKS + state] = prog.u8(0x37dcc + state as u32);
        }
        reu[FRAMES..FRAMES + 512].copy_from_slice(&[frames(&art.skill_frame, 1), frames(&art.button_frame, 0)].concat());
        reu[HEADER..HEADER + 4].copy_from_slice(b"L2GF");
        reu[HEADER + 4..HEADER + 12].copy_from_slice(&[
            (s.cols * 2) as u8, s.rows as u8, bg as u8, brick,
            lemming[0], lemming[1], lemming[2], pour,
        ]);
        for i in 0..8 {
            reu[HEADER + 12 + i] = skills[i] as u8;
            reu[HEADER + 20 + i] = counts[i] as u8;
        }
        for (at, data) in [
            (BITMAP, &mc.bitmap), (SCREEN, &mc.screen), (COLOUR, &mc.colour),
            (PANEL_BITMAP, &pm.bitmap), (PANEL_SCREEN, &pm.screen), (PANEL_COLOUR, &pm.colour),
        ] {
            reu[at..at + data.len()].copy_from_slice(data);
        }

        // Objekternes billeder ligger oeverst i lemmingernes omraade.
        reu[anim::HEAD..anim::HEAD + 10].copy_from_slice(&anims.head);
        // Lemmingerne: et vindue paa 24x21.
        reu[ANIM_TABLE..SPRITES_END].fill(0);
        if practice {
            icons(&art, &canvases, bg, true, &mut reu);
        }
        // Oevebanernes figurer: den faelles bank, talt i billeder fra SPRITES.
        let mut bank = vec![0u8; if practice { 0x40000 } else { 0 }];
        let base = if practice { (PRACTICE_SPRITES - SPRITES) / 64 } else { 0 };
        let sprites_end = if practice { SPRITES + bank.len() } else { anims.at };
        reu[anims.at..anims.at + anims.data.len()].copy_from_slice(&anims.data);
        // Evner med tre planer: kappe, svaerd, tromme osv. i den figurfarve, der ligner mest.
        let high: [u8; 32] = std::array::from_fn(|v| {
            let p = lab(rgb(colours[v & 15]));
            1 + (0..3).min_by(|&a, &b| {
                let d = |k: usize| dist(p, lab(C64[lemming[k] as usize].map(f32::from)));
                d(a).total_cmp(&d(b))
            }).unwrap() as u8
        });
        let mut next = 0;
        let mut put = |reu: &mut [u8], state: usize, frames: Vec<[u8; 64]>, left: usize| {
            let at = ANIM_TABLE + state * 4;
            reu[at..at + 2].copy_from_slice(&((base + next) as u16).to_le_bytes());
            reu[at + 2] = frames.len().min(255) as u8;
            reu[at + 3] = left as u8;
            for f in frames {
                let to = SPRITES + next * 64;
                assert!(to + 64 <= sprites_end);
                if practice {
                    bank[to - SPRITES..to - SPRITES + 64].copy_from_slice(&f);
                } else {
                    reu[to..to + 64].copy_from_slice(&f);
                }
                next += 1;
            }
        };
        let walk = art.walker.iter().enumerate()
            .map(|(i, f)| sprite(&window(f.w, &f.px, 10 - (i & 15) as i32, 8, &high)))
            .collect();
        let walk: Vec<[u8; 64]> = walk;
        let mut next_frames = walk.len() * 64;
        put(&mut reu, 0, walk, 16);
        // Tilstandene og deres haandtag staar i tabellen over animationer.
        let mut seen = [false; STATES];
        seen[0] = true;
        // Kernens hyppigste foerst, saa de tilstande, banens kode kan saette, og til
        // sidst resten, til der ikke er mere plads.
        const FIRST: [u32; 17] = [0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x33, 0x40, 0x5d, 0x6b, 0x7b, 0x7d, 1, 3, 4];
        // Saa de tilstande, banens kode har (evnerne og det faelles), og til sidst resten.
        let own_states = own_states(&s, &ids);
        let entry = |state: usize| (1..STATES as u32).find(|i| s.m.w(0xb54c + i * 20 + 14) as u16 as usize == state);
        let order: Vec<u32> = FIRST.into_iter().chain(own_states.iter().copied().filter_map(entry)).chain(1..STATES as u32).collect();
        for i in order {
            let t = 0xb54c + i * 20;
            let [hx, hy] = [2, 4].map(|k| s.m.w(t + k) as i32);
            let state = s.m.w(t + 14) as u16 as usize;
            if state >= STATES || std::mem::replace(&mut seen[state], true) {
                continue;
            }
            let Some(anim) = art.lemmings.get(state) else { continue };
            // Classic har tilstandens faste hotspot; stammerne figurens eget (view.c),
            // og saa ligger billedet samme sted i vinduet hver gang.
            let (ox, oy) = if s.a.index == 0 { (hx + 12, hy + 18) } else { (4, 2) };
            // Kun udpakningen er vendt (enter.rs, l.left / 4).
            let left = match state { 5 => 0x40 / 4, 0x2d => 0x24 / 4, _ => anim.left };
            // 0x7b skifter hotspot efter retningen (enter.rs), men kernen har een pr.
            // tilstand: den faar venstres, og de hoejrevendte billeder flyttes et punkt.
            let shrug = state == 0x7b && s.a.index != 0;
            // Disse har en tredje plan, som pc'en ikke viser (`rich` i enter.rs).
            let two = matches!(state, 0x17 | 0x24 | 0x2e | 0x7f | 0x80);
            let flat = |px: &[u8]| -> Vec<u8> {
                px.iter().map(|&v| if two && v & 3 == 0 { CLEAR } else if two && v != CLEAR { v & 3 } else { v }).collect()
            };
            if shrug {
                reu[0x7a600 + i as usize * 20 + 2..][..2].copy_from_slice(&(-8i16).to_le_bytes());
            }
            let frames: Vec<_> = anim.frames.iter().enumerate()
                .map(|(k, f)| sprite(&window(f.w, &flat(&f.px), ox - (shrug && k < left as usize) as i32, oy, &high)))
                .collect();
            if frames.len() * 64 > sprites_end - SPRITES - next_frames {
                // de andre kommer banens kode ikke i
                if own_states.contains(&state) {
                    println!("bane {n}: ikke plads til tilstand {state:#x}");
                }
                continue;
            }
            next_frames += frames.len() * 64;
            put(&mut reu, state, frames, left);
        }
        // Skien og kuglen i luften viser de samme billeder (level_view.rs lemming).
        for (air, ground) in [(0x87, 0x1e), (0x88, 0x0d)] {
            reu.copy_within(ANIM_TABLE + ground * 4..ANIM_TABLE + ground * 4 + 4, ANIM_TABLE + air * 4);
        }
        let tiles = c64fx::write(&prog, &s, &ids, &look_rgb, lemming, bg as u8, C64.all(), |a, b| dist(lab(a), lab(b)), &art.common, &mut reu);
        if practice {
            bank.truncate(next * 64);
            // asm/bob.s: FAR og BANKS
            assert!(base >= 99 * 64 && base + next <= (99 + 2 * 28) * 64);
            std::fs::write("c64/build/oeve.bin", &bank).unwrap();
            println!("c64/build/oeve.bin: {} byte", bank.len());
        }
        std::fs::write(&path, &reu).unwrap();
        println!("bane {n}: {tiles} effektfelter");
        println!("bane {n}: {}x{} tegn, baggrund {bg}, {next} lemmingbilleder, lemmingfarver {lemming:?}", s.cols * 2, s.rows);

        // Saettet med banens egne farver (c64_egne.rs): de samme skridt en gang til.
        let look_rgb = colours.map(rgb);
        let px: Vec<[f32; 3]> = (0..img.len())
            .map(|i| egne::halve([img[i & !1], img[i | 1]], &look_rgb))
            .collect();
        let mut shown: Vec<[f32; 3]> = Vec::new();
        for canvas in &canvases {
            let pal = canvas.palettes.last().unwrap().1.map(rgb);
            shown.extend(canvas.px.px[171 * 320..200 * 320].iter().map(|&v| pal[v as usize]));
        }
        let own = egne::choose(&colours, &skills, &[egne::weigh(&px, 1.0), egne::weigh(&shown, 0.35)].concat());
        NOW.set(Box::leak(Box::new(own.palette)));
        let lem = own.lemming.map(usize::from);
        let mut mc = convert(&px, w, h, Some(own.bg), Some(lem)).0;
        let own_anims = anim::build(&s, &under, &img, &mut mc, look_rgb, true, own.bg, lem, SPRITES_END);
        let pm = panel(&canvases[0], own.bg, false);
        let mut second = reu.clone();
        assert!(own_anims.at >= egne::HIGH.start && anims.at >= egne::HIGH.start);
        assert!(SCREEN + mc.screen.len() <= COLOUR && COLOUR + mc.colour.len() <= egne::PALETTE);
        // Lemmingernes billeder er de samme, men objekterne kan fylde lidt mere:
        // de tilstande, de rammer, er dem, banen ikke har kode til.
        for state in 0..if practice { 0 } else { STATES } {
            let e = ANIM_TABLE + state * 4;
            let first = u16::from_le_bytes([second[e], second[e + 1]]) as usize;
            if SPRITES + (first + second[e + 2] as usize) * 64 > own_anims.at {
                assert!(!own_states.contains(&state) && !FIRST.contains(&(state as u32)) && state != 0, "bane {n}: egne farver: ikke plads til tilstand {state:#x}");
            }
        }
        second[own_anims.at.min(anims.at)..SPRITES_END].fill(0);
        second[own_anims.at..own_anims.at + own_anims.data.len()].copy_from_slice(&own_anims.data);
        second[HEADER + 6..HEADER + 11].copy_from_slice(&[own.bg as u8, own.brick, own.lemming[0], own.lemming[1], own.lemming[2]]);
        second[START + 2..START + 4].copy_from_slice(&frame_colours());
        for (at, data) in [
            (BITMAP, &mc.bitmap), (SCREEN, &mc.screen), (COLOUR, &mc.colour), (anim::HEAD, &own_anims.head.to_vec()),
            (PANEL_BITMAP, &pm.bitmap), (PANEL_SCREEN, &pm.screen), (PANEL_COLOUR, &pm.colour),
        ] {
            second[at..at + data.len()].copy_from_slice(data);
        }
        if practice {
            icons(&art, &canvases, own.bg, false, &mut second);
        }
        c64fx::write(&prog, &s, &ids, &look_rgb, own.lemming, own.bg as u8, C64.all(), |a, b| dist(lab(a), lab(b)), &art.common, &mut second);
        let pieces: Vec<_> = egne::PIECES.into_iter().chain(egne::PRACTICE.into_iter().filter(|_| practice)).collect();
        // Kun stykkerne kommer med i filen: intet andet maa vaere skrevet om.
        assert!((0..reu.len()).all(|i| reu[i] == second[i] || pieces.iter().any(|p| p.contains(&i))));
        second[egne::PALETTE..egne::MARK].copy_from_slice(&own.palette.concat());
        second[egne::MARK..egne::MARK + 4].copy_from_slice(b"L2EF");
        std::fs::write(format!("c64/build/egne{n}.bin"), pieces.into_iter().map(|p| &second[p]).collect::<Vec<_>>().concat()).unwrap();
        println!("bane {n}: egne farver {}, plads til objekterne {}", own.palette.map(|c| format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2])).join(" "),
            own_anims.at as i32 - if practice { egne::PRACTICE[0].end } else { SPRITES + next * 64 } as i32);
        if let Some(dir) = &png {
            shot(&second, &format!("{dir}/egne{n}.png"));
        }
        NOW.set(&COLODORE);
        if let Some(dir) = &png {
            shot(&reu, &format!("{dir}/gfx{n}.png"));
        }
    }
}

/// Banens oeverste venstre hjoerne og panelet, som C64'en viser dem ud fra REU'en.
fn shot(reu: &[u8], path: &str) {
    let mut out = vec![0u8; 320 * 200 * 3];
    let cols = reu[HEADER + 4] as usize;
    let parts = [(BITMAP, SCREEN, COLOUR, cols, 20, 0), (PANEL_BITMAP, PANEL_SCREEN, PANEL_COLOUR, 40, 5, 160)];
    for (bitmap, screen, colour, cols, rows, top) in parts {
        for i in 0..rows * 8 * 160 {
            let (x, y) = (i % 160, i / 160);
            let cell = y / 8 * cols + x / 4;
            let v = reu[bitmap + cell * 8 + y % 8] >> (6 - x % 4 * 2) & 3;
            let c = [reu[HEADER + 6], reu[screen + cell] >> 4, reu[screen + cell] & 15, reu[colour + cell]][v as usize];
            for k in 0..2 {
                out[((top + y) * 320 + x * 2 + k) * 3..][..3].copy_from_slice(&C64[c as usize]);
            }
        }
    }
    write_png(path, &out);
}

/// 320x200 RGB.
fn write_png(path: &str, rgb: &[u8]) {
    let mut enc = png::Encoder::new(std::fs::File::create(path).unwrap(), 320, 200);
    enc.set_color(png::ColorType::Rgb);
    enc.write_header().unwrap().write_image_data(rgb).unwrap();
}

/// Tilstandene, som banens kode paa C64 kan saette en figur i: `.byte 0xNN` med
/// `.word` efter og `lda #0xNN` foer `load_anim` eller `enter...` i kernen,
/// `common/` (efter `kun:`) og evnernes filer (med deres `needs:`), stammens
/// egne danse og udgang, og dem, objekterne selv naevner (link-art 7 og 8).
fn own_states(s: &Sim, skills: &[u8]) -> Vec<usize> {
    use l2_sim::mem::LINKS;
    let c64 = std::path::Path::new("c64");
    let names = |dir: &str| -> Vec<String> {
        let mut all: Vec<String> = std::fs::read_dir(c64.join(dir)).unwrap()
            .filter_map(|e| e.unwrap().file_name().into_string().unwrap().strip_suffix(".s").map(|n| format!("{dir}/{n}")))
            .collect();
        all.sort();
        all
    };
    let links: Vec<(u32, i16)> = (0..64).map(|i| (s.m.l(LINKS + i * 6), s.m.w(LINKS + i * 6 + 4))).filter(|l| l.0 != 0).collect();
    let mut states: Vec<usize> = vec![0x50 + s.a.index];
    if skills.contains(&6) {
        states.extend([0x43 + s.a.index - 1, 0x60 + s.a.index - 1]);
    }
    for &(r, kind) in &links {
        match kind {
            7 => states.push(s.m.w(r + 14) as u16 as usize),
            8 => states.push(s.m.w(r + 10) as u16 as usize),
            _ => {}
        }
    }
    let mut files = names("asm");
    for id in skills {
        files.extend(names("skills").into_iter().filter(|n| n.starts_with(&format!("skills/{id:02x}-"))));
    }
    if s.a.index != 0 {
        files.extend(names("common"));
    }
    let mut at = 0;
    while at < files.len() {
        let text = std::fs::read_to_string(c64.join(format!("{}.s", files[at]))).unwrap();
        at += 1;
        // "kun: 1,2,6": kun med et objektlink af den art (ovl.py)
        let only = text.lines().find_map(|l| l.strip_prefix("/* kun: ")?.strip_suffix(" */"));
        if only.is_some_and(|o| !o.split(',').any(|k| links.iter().any(|l| k.trim().parse() == Ok(l.1)))) {
            continue;
        }
        for line in text.lines() {
            if let Some(list) = line.strip_prefix("/* needs: ").and_then(|l| l.strip_suffix(" */")) {
                for n in list.split([' ', ',']).filter(|n| !n.is_empty()) {
                    if !files.iter().any(|f| f == n) {
                        files.push(n.into());
                    }
                }
            }
        }
        let code: Vec<&str> = text.lines().map(|l| l.split("/*").next().unwrap().trim()).filter(|l| !l.is_empty()).collect();
        for (i, line) in code.iter().enumerate() {
            let next = &code[i + 1..(i + 3).min(code.len())];
            let line = line.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start_matches(':').trim();
            let hex = |p| line.strip_prefix(p).and_then(|n: &str| usize::from_str_radix(n, 16).ok());
            let n = match (hex(".byte 0x"), hex("lda #0x")) {
                (Some(n), _) if next.first().is_some_and(|l| l.starts_with(".word")) => n,
                (_, Some(n)) if next.iter().any(|l| l.contains("load_anim") || l.contains(" enter")) => n,
                _ => continue,
            };
            // de andre stammers danse og udgange
            if n < STATES && !matches!(n, 0x43..=0x4d | 0x50..=0x5b | 0x60..=0x6a) {
                states.push(n);
            }
        }
    }
    states.sort();
    states.dedup();
    for (air, ground) in [(0x87, 0x1e), (0x88, 0x0d)] {
        if states.contains(&air) && !states.contains(&ground) {
            states.push(ground);
        }
    }
    states
}
