//! C64-udgavens skaermbilleder udenom selve banerne: hovedmenu, stammekort, banens
//! forhaandsvisning og resultatet. De tegnes med pc'ens egen kode og regnes om til
//! C64'ens hires-bitmap i `c64/build/front.bin`, som `c64/pack.py` laegger efter
//! musikken. `c64/front.c` viser dem.
//!
//!   cargo run --release -p l2-app --no-default-features --example c64-front -- [--png mappe]
//!
//! En skaerm er 8000 byte bitmap og 1000 byte skaermfarver. Det, der skifter (tal,
//! medalje, pil, tekststrimmel), er lapper: et rektangel af tegnceller oven paa skaermen.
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
const ENTRIES: usize = 1560;

/// Colodore-paletten, som c64-gfx.
const C64: [[u8; 3]; 16] = [
    [0x00, 0x00, 0x00], [0xff, 0xff, 0xff], [0x81, 0x33, 0x38], [0x75, 0xce, 0xc8],
    [0x8e, 0x3c, 0x97], [0x56, 0xac, 0x4d], [0x2e, 0x2c, 0x9b], [0xed, 0xf1, 0x71],
    [0x8e, 0x50, 0x29], [0x55, 0x38, 0x00], [0xc4, 0x6c, 0x71], [0x4a, 0x4a, 0x4a],
    [0x7b, 0x7b, 0x7b], [0xa9, 0xff, 0x9f], [0x70, 0x6d, 0xeb], [0xb2, 0xb2, 0xb2],
];

/// Oklab, saa afstande svarer nogenlunde til det oejet ser.
fn lab(c: [u8; 3]) -> [f32; 3] {
    let lin = |v: u8| {
        let v = v as f32 / 255.0;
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

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d = [0, 1, 2].map(|i| (a[i] - b[i]) * (a[i] - b[i]));
    d[0] + 2.0 * (d[1] + d[2])
}

/// Et hires-billede: 8 byte bitmap og en skaermbyte (forgrund, baggrund) pr. celle.
#[derive(Clone)]
struct Hires {
    bitmap: Vec<u8>,
    screen: Vec<u8>,
}

struct Palette {
    c64: [[f32; 3]; 16],
}

impl Palette {
    fn near(&self, c: [u8; 3]) -> u8 {
        let p = lab(c);
        (0..16).min_by(|&a, &b| dist(p, self.c64[a]).total_cmp(&dist(p, self.c64[b]))).unwrap() as u8
    }

    /// De to farver, der passer bedst til cellens 64 punkter.
    fn cell(&self, px: &[[u8; 3]; 64]) -> ([u8; 8], u8) {
        let d: Vec<[f32; 16]> = px.iter().map(|&p| {
            let p = lab(p);
            std::array::from_fn(|c| dist(p, self.c64[c]))
        }).collect();
        let mut best = (f32::MAX, 0, 0);
        for a in 0..16 {
            for b in a..16 {
                let e: f32 = d.iter().map(|d| d[a].min(d[b])).sum();
                if e < best.0 {
                    best = (e, a, b);
                }
            }
        }
        let (_, a, b) = best;
        let bits = std::array::from_fn(|y| (0..8).fold(0, |v, x| v << 1 | (d[y * 8 + x][b] < d[y * 8 + x][a]) as u8));
        (bits, (b << 4 | a) as u8)
    }

    fn convert(&self, canvas: &Canvas) -> Hires {
        self.pixels(&canvas.rgba())
    }

    /// Som `convert`, men menusidernes lilla baggrund goeres moerk og graa: C64'en har
    /// ingen moerk lilla, og den roede, den ellers faar, skjuler de roede knapper.
    fn page(&self, canvas: &Canvas, ground: &[u8]) -> Hires {
        self.page_rgba(canvas.rgba(), canvas, ground)
    }

    fn page_rgba(&self, mut rgba: Vec<u8>, canvas: &Canvas, ground: &[u8]) -> Hires {
        for (i, p) in rgba.chunks_exact_mut(4).enumerate() {
            if canvas.px.px[i] == ground[i] {
                let light = (p[0] as u32 * 3 + p[1] as u32 * 6 + p[2] as u32) / 10;
                let c = C64[if light > 66 { 11 } else if light > 40 { 9 } else { 0 }];
                p[..3].copy_from_slice(&c);
            }
        }
        self.pixels(&rgba)
    }

    fn pixels(&self, rgba: &[u8]) -> Hires {
        let mut out = Hires { bitmap: Vec::with_capacity(8000), screen: Vec::with_capacity(1000) };
        for cy in 0..H / 8 {
            for cx in 0..W / 8 {
                let px = std::array::from_fn(|i| {
                    let at = ((cy * 8 + i / 8) * W + cx * 8 + i % 8) * 4;
                    [rgba[at], rgba[at + 1], rgba[at + 2]]
                });
                let (bits, colours) = self.cell(&px);
                out.bitmap.extend(bits);
                out.screen.push(colours);
            }
        }
        out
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
fn changed(a: &Hires, b: &Hires) -> Rect {
    (0..1000).filter(|&c| a.screen[c] != b.screen[c] || a.bitmap[c * 8..][..8] != b.bitmap[c * 8..][..8])
        .fold(Rect::default(), |r, c| r.union(Rect { x: c % 40, y: c / 40, w: 1, h: 1 }))
}

/// En lap: x, y, bredde, hoejde, bitmap raekke for raekke, skaermfarver.
fn patch(from: &Hires, r: Rect) -> Vec<u8> {
    let mut out = vec![r.x as u8, r.y as u8, r.w as u8, r.h as u8];
    for y in r.y..r.y + r.h {
        out.extend(&from.bitmap[(y * 40 + r.x) * 8..][..r.w * 8]);
    }
    for y in r.y..r.y + r.h {
        out.extend(&from.screen[y * 40 + r.x..][..r.w]);
    }
    out
}

fn apply(to: &mut Hires, p: &[u8]) {
    let [x, y, w, h] = [p[0], p[1], p[2], p[3]].map(usize::from);
    for r in 0..h {
        to.bitmap[((y + r) * 40 + x) * 8..][..w * 8].copy_from_slice(&p[4 + r * w * 8..][..w * 8]);
        to.screen[(y + r) * 40 + x..][..w].copy_from_slice(&p[4 + w * h * 8 + r * w..][..w]);
    }
}

fn whole(h: &Hires) -> Vec<u8> {
    [&h.bitmap[..], &h.screen[..]].concat()
}

/// En strimmel med tekst i panelets skrift paa raekke `row`, midt om kolonne `middle`.
fn notice(pal: &Palette, art: &Art, (middle, row): (usize, usize), words: &str) -> Vec<u8> {
    // Skriftens bund er den farve, et mellemrum er fyldt med; den og resten af raekken er sort.
    let bottom = art.panel_font[0].px[0];
    let palette = std::array::from_fn(|i| if i == 0 || i == bottom as usize { 0 } else { 0xddd });
    let mut c = Canvas { palettes: vec![(0, palette)], ..Default::default() };
    let x = middle - (words.len() + 2) / 2;
    // En tom celle paa hver side; skriften har sin egen bund.
    text::panel(art, &mut c.px, x as i32 * 8 + 8, row as i32 * 8, words.as_bytes());
    patch(&pal.convert(&c), Rect { x, y: row, w: words.len() + 2, h: 1 })
}

fn save_png(dir: &str, name: &str, h: &Hires) {
    let mut out = vec![0u8; 320 * 200 * 3];
    for y in 0..200 {
        for x in 0..320 {
            let cell = y / 8 * 40 + x / 8;
            let bit = h.bitmap[cell * 8 + y % 8] >> (7 - x % 8) & 1;
            let c = if bit == 1 { h.screen[cell] >> 4 } else { h.screen[cell] & 15 };
            out[(y * 320 + x) * 3..][..3].copy_from_slice(&C64[c as usize]);
        }
    }
    let file = std::fs::File::create(format!("{dir}/{name}.png")).unwrap();
    let mut e = png::Encoder::new(file, 320, 200);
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

fn main() {
    let src = find_folder().expect("set L2_DATA to the game directory");
    let prog = Arc::new(Program::load(&src).unwrap());
    let art = Art::load(&src, prog.clone()).unwrap();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = args.iter().position(|a| a == "--png").map(|i| args[i + 1].clone());
    if let Some(d) = &dir {
        std::fs::create_dir_all(d).unwrap();
    }
    let pal = Palette { c64: C64.map(lab) };
    let mut entries: Vec<Vec<u8>> = vec![Vec::new(); ENTRIES];
    let shot = |name: &str, h: &Hires| {
        if let Some(d) = &dir {
            save_png(d, name, h);
        }
    };

    // Hovedmenuen og dens beskeder.
    let main = pal.convert(&menus::main(&art));
    shot("main", &main);
    entries[MAIN] = whole(&main);
    // Paa forhaandsvisningen er der plads over banekortet, til hoejre for evnerne.
    for (i, (at, words)) in [
        ((20, 16), "OEVEBANERNE ER IKKE MED ENDNU"),
        ((20, 16), "DER ER INTET GEMT SPIL"),
        ((20, 16), "SPILLET ER GEMT"),
        ((20, 16), "DET GEMTE SPIL ER HENTET"),
        ((29, 7), "INGEN BANEDATA"),
        ((29, 7), "IKKE SPILBAR ENDNU"),
        ((20, 16), "KUNNE IKKE GEMME PAA SD/USB"),
    ].into_iter().enumerate() {
        entries[NOTICE + i] = notice(&pal, &art, at, words);
    }

    // Stammekortet: grunden, og talismanens stykker og navnene som stempler, C64'en laegger paa.
    let ground_canvas = Map::default().ground(&art);
    entries[MAP] = whole(&pal.convert(&ground_canvas));
    let chunky = |c: &Canvas| -> Vec<u8> { c.rgba().chunks_exact(4).map(|p| pal.near([p[0], p[1], p[2]])).collect() };
    let ground = chunky(&ground_canvas);
    entries[MAP_PIXELS] = ground.clone();

    // MAP_DATA: farveafstande 16x16, stammen under hver celle og talismanens stempler. Alt er
    // lagt paa tegnceller paa forhaand, saa C64'en kun skal kopiere 64 byte pr. celle: 12
    // stykker x 0-10 klarede baner i tegneraekkefoelge, saa 12 navne. En post er 8 byte:
    // cellerne x, y, bredde, hoejde, u24 plads (fra MAP_DATA) og stammen. 255 er klart.
    let mut data = Vec::new();
    for a in 0..16 {
        for b in 0..16 {
            data.push((dist(pal.c64[a], pal.c64[b]).sqrt() * 160.0).min(255.0) as u8);
        }
    }
    for cell in 0..1000 {
        data.push(menus::tribe_at(&art, ((cell % 40 * 8 + 4) as i16, (cell / 40 * 8 + 4) as i16)) as u8);
    }
    let table = data.len() + (TRIBES * (LEVELS + 1) + TRIBES) * 8;
    let mut pixels: Vec<u8> = Vec::new();
    // `at` giver farven paa et skaermpunkt, `area` er stemplets x0, y0, x1, y1.
    let mut stamp = |tribe: usize, area: [i32; 4], at: &dyn Fn(i32, i32) -> u8| {
        let [x0, y0, x1, y1] = area;
        let (x0, y0, x1, y1) = (x0.max(0) / 8, y0.max(0) / 8, (x1.min(W as i32) + 7) / 8, (y1.min(H as i32) + 7) / 8);
        let off = ((table + pixels.len()) as u32).to_le_bytes();
        data.extend([x0 as u8, y0 as u8, (x1 - x0).max(0) as u8, (y1 - y0).max(0) as u8, off[0], off[1], off[2], tribe as u8]);
        for cy in y0..y1 {
            for cx in x0..x1 {
                pixels.extend((0..64).map(|i| at(cx * 8 + i % 8, cy * 8 + i / 8)));
            }
        }
    };
    for i in 0..TRIBES {
        let tribe = (0..TRIBES).find(|&t| menus::piece_of(&art, t) == i).expect("every piece has a tribe");
        let f = art.world.sprites.frame(0, i).expect("piece");
        for done in 0..=LEVELS {
            let (x, y) = menus::piece_at(&art, i, 50 - 5 * done as i32);
            let (x, y) = (x + f.dx as i32, y + f.dy as i32);
            stamp(tribe, [x, y, x + f.image.w as i32, y + f.image.h as i32], &|px, py| {
                let (u, v) = (px - x, py - y);
                if u < 0 || v < 0 || u >= f.image.w as i32 || v >= f.image.h as i32 {
                    return 0xff;
                }
                // Stykkerne skal kunne ses paa kortet: en gul figur med moerke skygger.
                match f.image.px[v as usize * f.image.w + u as usize] {
                    CLEAR => 0xff,
                    c => {
                        let [r, g, b] = l2_data::gfx::rgb(art.world.palette[c as usize & 31]);
                        if (r as u32 * 3 + g as u32 * 6 + b as u32) / 10 > 60 { 7 } else { 0 }
                    }
                }
            });
        }
    }
    let named: Vec<Vec<u8>> = (0..TRIBES).map(|t| {
        let p = (0..200).flat_map(|y| (0..320).map(move |x| (x, y))).find(|&p| menus::tribe_at(&art, p) == t).unwrap();
        let mut c = ground_canvas.clone();
        menus::name(&art, &mut c, p);
        chunky(&c)
    }).collect();
    // Rektanglet, der rummer alle navnene.
    let marked: Vec<usize> = (0..W * H).filter(|&i| named.iter().any(|n| n[i] != ground[i])).collect();
    let (x0, x1) = (marked.iter().map(|i| i % W).min().unwrap(), marked.iter().map(|i| i % W).max().unwrap() + 1);
    let label = [x0 as i32, (marked[0] / W) as i32, x1 as i32, (marked[marked.len() - 1] / W + 1) as i32];
    for (t, n) in named.iter().enumerate() {
        stamp(t, label, &|x, y| {
            let i = y as usize * W + x as usize;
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
        let card = menus::card(&src, tribe).unwrap();
        let l = Level::load(&prog, n).unwrap();
        let a = assets[l.style].get_or_insert_with(|| Arc::new(Assets::load(&src, prog.clone(), l.style).unwrap())).clone();
        let mut sim = Sim::new(a, Arc::new(l), 60);
        sim.total = 0;
        let render = |results: &Results, sim: &Sim| pal.page(&menus::preview(&art, &card, results, tribe, level, sim, 0), &art.menu_screen.px);
        let base = render(&Results::default(), &sim);
        entries[PREVIEW + n] = whole(&base);
        let mut rects = Vec::new();
        let mut shown = base.clone();
        for (i, medal) in [Medal::Bronze, Medal::Silver, Medal::Gold].into_iter().enumerate() {
            let mut r = Results::default();
            r.levels[tribe][level].1 = medal;
            // Lemmingen paa skamlen faar medaljens farve; ellers forsvinder den i kassen.
            let mut canvas = menus::preview(&art, &card, &r, tribe, level, &sim, 0);
            let mut figure = Image::new(W, H, CLEAR);
            let (x, y, colour) = [(0xa4, 0x48, 8), (0xae, 0x46, 15), (0xa9, 0x42, 7)][i];
            draw(&mut figure, &art.menu, 8, 0, x, y);
            for (to, &v) in canvas.px.px.iter_mut().zip(&figure.px) {
                if v != CLEAR {
                    *to = CLEAR;
                }
            }
            let mut rgba = canvas.rgba();
            for (p, &v) in rgba.chunks_exact_mut(4).zip(&figure.px) {
                if v != CLEAR {
                    p[..3].copy_from_slice(&C64[colour]);
                }
            }
            // Baggrunden moerkes som paa resten af siden.
            let h = pal.page_rgba(rgba, &canvas, &art.menu_screen.px);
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
            shot(&format!("preview{n:03}"), &shown);
        }
    }

    // Resultatet: en skaerm pr. kommentar (den afgoer ogsaa medaljen).
    let result = |o: &Outcome| pal.page(&menus::result(&art, o, 0x14), &art.menu_screen.px);
    let outcome = |saved, medal, complete| Outcome { total: 60, saved, gold_loss: 100, medal, complete };
    let none = result(&outcome(0, Medal::None, false));
    entries[RESULT_NONE] = whole(&none);
    shot("result-none", &none);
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
                shot(&format!("result{k:02}"), &h);
            }
        }
    }
    // Linjen "You saved N Lemmings": samme rektangel for alle tal.
    let lines: Vec<Hires> = (1..=60).map(|n| result(&outcome(n, Medal::Gold, false))).collect();
    let line = lines.iter().fold(Rect::default(), |r, h| r.union(changed(&lines[59], h)));
    for (i, h) in lines.iter().enumerate() {
        entries[SAVED + i] = patch(h, line);
    }
    println!("tallinjen: {line:?}");
    entries[POINTER] = pointer(&art, &art.palette(0x4cc9c));

    let mut out = b"L2FE".to_vec();
    let size = 16 + ENTRIES * 4 + entries.iter().map(Vec::len).sum::<usize>();
    out.extend((size as u32).to_le_bytes());
    out.resize(16, 0);
    let mut at = 16 + ENTRIES * 4;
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
