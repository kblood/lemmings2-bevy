//! Sammenligner C64'ens skaermbilleder med pc'ens, trin for trin
//! (c64/test/billede.py koerer begge sider):
//!
//!     c64-billede MAPPE BANE ark UD.png [TRIN[@x,y] ...]   pc til venstre, C64 til hoejre
//!     c64-billede MAPPE BANE maal [UD.png]                 tabel over effekter og figurer
//!
//! `maal` finder for hver effekt (pc'ens bob, prikker, draaber) og hver figur
//! de punkter, den giver paa pc'en, og de punkter, den giver paa C64 (samme
//! billede med og uden den), og melder hvor stor en del der er daekket, og hvor
//! meget C64 har uden for. UD.png faar for hver slags det trin, der ligger midt i.
//! Billederne indeholder spillets grafik: kun til c64/build.
use l2_data::{program::Program, source::find_folder};
use l2_sim::Assets;
use std::{collections::BTreeMap, path::Path, sync::Arc};

const W: usize = 320;
const H: usize = 160;
const SCREEN: usize = 8192;

/// Colodore, som c64-gfx.
const C64: [[u8; 3]; 16] = [
    [0x00, 0x00, 0x00], [0xff, 0xff, 0xff], [0x81, 0x33, 0x38], [0x75, 0xce, 0xc8],
    [0x8e, 0x3c, 0x97], [0x56, 0xac, 0x4d], [0x2e, 0x2c, 0x9b], [0xed, 0xf1, 0x71],
    [0x8e, 0x50, 0x29], [0x55, 0x38, 0x00], [0xc4, 0x6c, 0x71], [0x4a, 0x4a, 0x4a],
    [0x7b, 0x7b, 0x7b], [0xa9, 0xff, 0x9f], [0x70, 0x6d, 0xeb], [0xb2, 0xb2, 0xb2],
];

#[derive(Clone, Copy)]
struct Box { x: i32, y: i32, w: i32, h: i32 }

struct Shot {
    pass: usize,
    camera: [i32; 2],
    /// pc: alt, uden effekter, kun banen (farvenumre), saa C64 (farver)
    pc: [Vec<u8>; 3],
    c64: [Vec<u8>; 3],
    dots: usize,
    drops: usize,
    /// anim, billede, felt
    bobs: Vec<(usize, usize, Box)>,
    /// nummer, tilstand, billede, retning, x, y, stat, abil, hot_x, hot_y
    lems: Vec<[i32; 10]>,
    /// C64: figurernes (hot_x, hot_y)
    hot: Vec<[i32; 2]>,
    sprites: Vec<[i32; 6]>,
}

/// C64-skaermen som 320 punkter pr. linje (hvert dobbelt).
fn picture(d: &[u8], bg: u8) -> Vec<u8> {
    let mut out = vec![0; W * H];
    for y in 0..H {
        for x in 0..160 {
            let cell = y / 8 * 40 + x / 4;
            let v = d[cell * 8 + y % 8] >> (6 - x % 4 * 2) & 3;
            let c = [bg, d[6400 + cell] >> 4, d[6400 + cell] & 15, d[7200 + cell] & 15][v as usize];
            out[y * W + x * 2] = c;
            out[y * W + x * 2 + 1] = c;
        }
    }
    out
}

fn load(dir: &Path) -> Vec<Shot> {
    let pics = std::fs::read(dir.join("pc.pics")).unwrap();
    let caps = std::fs::read(dir.join("c64.pics")).unwrap();
    let bg = caps[0];
    let caps = &caps[1..];
    let mut out: Vec<Shot> = Vec::new();
    for line in std::fs::read_to_string(dir.join("pc.list")).unwrap().lines() {
        let (tag, rest) = line.split_once(' ').unwrap();
        let v: Vec<i32> = rest.split(' ').map(|v| v.parse().unwrap()).collect();
        match tag {
            "T" => {
                let k = out.len();
                out.push(Shot {
                    pass: v[0] as usize,
                    camera: [v[1], v[2]],
                    pc: std::array::from_fn(|i| pics[(k * 3 + i) * W * H..][..W * H].to_vec()),
                    c64: std::array::from_fn(|i| picture(&caps[(k * 3 + i) * SCREEN..][..SCREEN], bg)),
                    dots: v[3] as usize,
                    drops: v[4] as usize,
                    bobs: Vec::new(),
                    lems: Vec::new(),
                    hot: caps[k * 3 * SCREEN + 8000..][..192].chunks(2).map(|h| [h[0] as i8 as i32, h[1] as i8 as i32]).collect(),
                    sprites: Vec::new(),
                });
            }
            "B" => out.last_mut().unwrap().bobs.push((v[0] as usize, v[1] as usize, Box { x: v[2], y: v[3], w: v[4], h: v[5] })),
            "L" => out.last_mut().unwrap().lems.push(v.try_into().unwrap()),
            "S" => out.last_mut().unwrap().sprites.push(v.try_into().unwrap()),
            _ => {}
        }
    }
    out
}

/// Punkterne, der er forskellige, paa 160x160.
fn mask(a: &[u8], b: &[u8]) -> Vec<bool> {
    (0..H * 160).map(|i| a[i * 2] != b[i * 2] || a[i * 2 + 1] != b[i * 2 + 1]).collect()
}

fn near(m: &[bool], x: i32, y: i32) -> bool {
    (-1..=1).any(|dy| (-1..=1).any(|dx| {
        let (x, y) = (x + dx, y + dy);
        (0..160).contains(&x) && (0..H as i32).contains(&y) && m[(y * 160 + x) as usize]
    }))
}

struct Hit { pass: usize, cover: f32, extra: f32, at: Box, note: String }

/// Dele af pc'ens punkter i feltet, som C64 har (eet punkts slup), og af C64's
/// punkter, som pc'en ikke har.
fn measure(pc: &[bool], c64: &[bool], b: Box) -> Option<(f32, f32)> {
    let (mut p, mut hit, mut c, mut out) = (0, 0, 0, 0);
    for y in b.y.max(0)..(b.y + b.h).min(H as i32) {
        for x in (b.x >> 1).max(0)..((b.x + b.w + 1) >> 1).min(160) {
            let i = (y * 160 + x) as usize;
            if pc[i] {
                p += 1;
                hit += near(c64, x, y) as i32;
            }
            if c64[i] {
                c += 1;
                out += !near(pc, x, y) as i32;
            }
        }
    }
    (p >= 4 || c >= 4).then(|| (if p == 0 { 1.0 } else { hit as f32 / p as f32 }, if c == 0 { 0.0 } else { out as f32 / c as f32 }))
}

const NAMES: [(usize, &str); 16] = [
    (0, "ballon"), (1, "ballonens knald"), (2, "spyd/pil"), (6, "snurretop"), (7, "bold"), (8, "granat"), (9, "koelle"),
    (0xa, "eksplosion"), (0xb, "rebets krog"), (0xe, "plask"), (0xf, "lunte"), (0x10, "straale"), (0x11, "flamme"),
    (0x13, "faldskaerm"), (0x14, "kanonens lunte"), (0x15, "roeg"),
];

fn sheet(shots: &[(&Shot, Box)], colours: &[[u8; 3]; 16], path: &str) {
    const ZOOM: usize = 3;
    if shots.is_empty() {
        return;
    }
    let cols = if shots.first().is_some_and(|s| s.1.w > 160) { 1 } else { 3 };
    let (cw, ch) = shots.first().map_or((1, 1), |s| (s.1.w as usize, s.1.h as usize));
    let (tw, th) = ((cw * 2 + 2) * ZOOM + 6, ch * ZOOM + 6);
    let rows = shots.len().div_ceil(cols);
    let (w, h) = (tw * cols, th * rows);
    let mut px = vec![200u8; w * h * 3];
    for (n, (s, b)) in shots.iter().enumerate() {
        for side in 0..2 {
            for (y, x) in (0..ch * ZOOM).flat_map(|y| (0..cw * ZOOM).map(move |x| (y, x))) {
                let (sx, sy) = (b.x + (x / ZOOM) as i32, b.y + (y / ZOOM) as i32);
                let c = if !(0..W as i32).contains(&sx) || !(0..H as i32).contains(&sy) {
                    [90, 90, 90]
                } else {
                    let i = (sy as usize) * W + sx as usize;
                    if side == 0 { colours[s.pc[0][i] as usize & 15] } else { C64[s.c64[0][i] as usize & 15] }
                };
                let to = ((n / cols * th + y) * w + n % cols * tw + side * (cw + 2) * ZOOM + x) * 3;
                px[to..to + 3].copy_from_slice(&c);
            }
        }
    }
    let mut e = png::Encoder::new(std::fs::File::create(path).unwrap(), w as u32, h as u32);
    e.set_color(png::ColorType::Rgb);
    e.write_header().unwrap().write_image_data(&px).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = Path::new(&args[0]);
    let level: usize = args[1].parse().unwrap();
    let src = find_folder().expect("set L2_DATA to the game directory");
    let prog = Arc::new(Program::load(&src).unwrap());
    let assets = Assets::load(&src, prog, level / 10).unwrap();
    let colours = assets.style.colours.map(|c| [c >> 8, c >> 4, c].map(|v| (v & 15) as u8 * 17));
    let shots = load(dir);
    if args[2] == "ark" {
        let mut list = Vec::new();
        for a in &args[4..] {
            let (pass, at) = a.split_once('@').map_or((&a[..], None), |(p, at)| (p, Some(at)));
            let Some(s) = shots.iter().find(|s| s.pass == pass.parse::<usize>().unwrap()) else { continue };
            let b = match at.and_then(|a| a.split_once(',')) {
                Some((x, y)) => Box { x: x.parse().unwrap(), y: y.parse().unwrap(), w: 96, h: 80 },
                None => Box { x: 0, y: 0, w: W as i32, h: H as i32 },
            };
            list.push((s, b));
        }
        return sheet(&list, &colours, &args[3]);
    }
    // effekterne: noegle -> maalinger
    let mut kinds: BTreeMap<String, Vec<Hit>> = BTreeMap::new();
    let mut hots: BTreeMap<(i32, [i32; 2]), (usize, String)> = BTreeMap::new();
    for s in &shots {
        for l in s.lems.iter().filter(|l| level >= 10 && l[1] != 0 && l[6] & 4 == 0) {
            let Some(h) = s.hot.get(l[0] as usize) else { continue };
            let off = [h[0] - l[8], h[1] - l[9]];
            // 0x7b mod hoejre: kernen har venstres, og billedet er flyttet (c64-gfx)
            if off != [0, 0] && (l[1], l[3], off) != (0x7b, 1, [1, 0]) {
                hots.entry((l[1], off)).or_insert_with(|| (0, format!("trin {} figur {} billede {} retning {}: pc ({}, {})", s.pass, l[0], l[2], l[3], l[8], l[9]))).0 += 1;
            }
        }
        let (pc, c64) = (mask(&s.pc[0], &s.pc[1]), mask(&s.c64[0], &s.c64[1]));
        for &(anim, frame, b) in &s.bobs {
            // de andre er stempler, der vises, mens de saettes: C64 har dem i jorden
            let Some(name) = NAMES.iter().find(|n| n.0 == anim).map(|n| n.1) else { continue };
            if let Some((cover, extra)) = measure(&pc, &c64, b) {
                kinds.entry(format!("effekt {name}")).or_default().push(Hit { pass: s.pass, cover, extra, at: b, note: format!("billede {frame}") });
            }
        }
        if s.dots + s.drops > 0 {
            // prikkerne: det, der er uden for alle bobs
            let clear = |m: &[bool]| {
                let mut m = m.to_vec();
                for &(_, _, b) in &s.bobs {
                    for y in (b.y - 1).max(0)..(b.y + b.h + 1).min(H as i32) {
                        for x in ((b.x >> 1) - 1).max(0)..(((b.x + b.w) >> 1) + 1).min(160) {
                            m[(y * 160 + x) as usize] = false;
                        }
                    }
                }
                m
            };
            let (pc, c64) = (clear(&pc), clear(&c64));
            if let Some(i) = pc.iter().position(|&v| v) {
                if let Some((cover, extra)) = measure(&pc, &c64, Box { x: 0, y: 0, w: W as i32, h: H as i32 }) {
                    let at = Box { x: i as i32 % 160 * 2, y: i as i32 / 160, w: 1, h: 1 };
                    let name = if s.dots > 0 { "prikker (reb, stang, ski)" } else { "draaber" };
                    kinds.entry(format!("effekt {name}")).or_default().push(Hit { pass: s.pass, cover, extra, at, note: format!("{} prikker", s.dots + s.drops) });
                }
            }
        }
        // det, C64 har, og pc'en slet ikke
        let stray = (0..H as i32 * 160).filter(|&i| c64[i as usize] && !(-6..=6).any(|dy| (-6..=6).any(|dx| {
            let (x, y) = (i % 160 + dx, i / 160 + dy);
            (0..160).contains(&x) && (0..H as i32).contains(&y) && pc[(y * 160 + x) as usize]
        }))).collect::<Vec<_>>();
        if stray.len() > 6 {
            let i = stray[0];
            kinds.entry("KUN PAA C64".into()).or_default().push(Hit {
                pass: s.pass, cover: 0.0, extra: 1.0, at: Box { x: i % 160 * 2, y: i / 160, w: 1, h: 1 }, note: format!("{} punkter", stray.len()),
            });
        }
        let (pc, c64) = (mask(&s.pc[1], &s.pc[2]), mask(&s.c64[1], &s.c64[2]));
        for l in &s.lems {
            let b = Box { x: l[4] - 14, y: l[5] - 18, w: 28, h: 22 };
            // alene, saa maalet er dens eget
            if s.lems.iter().any(|m| m[0] != l[0] && (m[4] - l[4]).abs() < 28 && (m[5] - l[5]).abs() < 24) || l[4] < 0 || l[4] > 319 || l[5] < 0 || l[5] > 159 {
                continue;
            }
            if let Some((cover, extra)) = measure(&pc, &c64, b) {
                kinds.entry(format!("figur {:02x}", l[1])).or_default().push(Hit {
                    pass: s.pass, cover, extra, at: b, note: format!("billede {} retning {}", l[2], l[3]),
                });
            }
        }
    }
    println!("{:32} {:>5} {:>8} {:>8}   vaerste", "slags", "antal", "daekket", "udenfor");
    let mut list = Vec::new();
    for (name, hits) in &kinds {
        let n = hits.len() as f32;
        let (cover, extra) = (hits.iter().map(|h| h.cover).sum::<f32>() / n, hits.iter().map(|h| h.extra).sum::<f32>() / n);
        let worst = hits.iter().max_by(|a, b| (a.extra - a.cover).total_cmp(&(b.extra - b.cover))).unwrap();
        println!("{name:32} {:5} {:7.0}% {:7.0}%   trin {} ({:.0}%, {:.0}%) ved ({}, {}) {}", hits.len(), cover * 100.0, extra * 100.0,
            worst.pass, worst.cover * 100.0, worst.extra * 100.0, worst.at.x, worst.at.y, worst.note);
        let lost: Vec<_> = hits.iter().filter(|h| h.cover < 0.5).collect();
        if !lost.is_empty() && name != "KUN PAA C64" {
            println!("    under halvt daekket {} gange: {}", lost.len(), lost.iter().step_by(lost.len().div_ceil(6)).map(|h| format!("trin {} ({}, {}) {}", h.pass, h.at.x, h.at.y, h.note)).collect::<Vec<_>>().join("; "));
        }
        for h in [&hits[hits.len() / 2], worst] {
            let s = shots.iter().find(|s| s.pass == h.pass).unwrap();
            let (x, y) = (h.at.x + h.at.w / 2 - 48, h.at.y + h.at.h / 2 - 40);
            list.push((name.clone(), h.pass, s, Box { x, y, w: 96, h: 80 }));
        }
    }
    for ((state, [x, y]), (n, what)) in &hots {
        println!("HOTSPOT {state:02x} skaev ({x}, {y}) {n} gange, foerst {what}");
    }
    // banen selv (objekter og jord): felter paa 16x8, der skifter paa den ene side
    // og ikke paa den anden, naar billedet staar stille; [pc, C64] antal skift
    let mut shifts: BTreeMap<(i32, i32), ([usize; 2], usize)> = BTreeMap::new();
    for w in shots.windows(2).filter(|w| w[0].camera == w[1].camera && w[0].pass + 1 == w[1].pass) {
        let new = [mask(&w[0].pc[2], &w[1].pc[2]), mask(&w[0].c64[2], &w[1].c64[2])];
        for (cx, cy) in (0..20).flat_map(|x| (0..20).map(move |y| (x, y))) {
            for (k, m) in new.iter().enumerate() {
                if (0..64).filter(|i| m[(cy * 8 + i / 8) * 160 + cx * 8 + i % 8]).count() > 2 {
                    let at = (w[1].camera[0] / 16 + cx as i32, w[1].camera[1] / 8 + cy as i32);
                    shifts.entry(at).or_insert(([0; 2], w[1].pass)).0[k] += 1;
                }
            }
        }
    }
    let odd: Vec<_> = shifts.iter().filter(|(_, (n, _))| n[0].abs_diff(n[1]) > 4 && n[0].min(n[1]) * 2 < n[0].max(n[1])).collect();
    println!("BANEN: {} felter skifter, {} af dem kun paa den ene side", shifts.len(), odd.len());
    for ((x, y), (n, pass)) in odd.iter().take(12) {
        println!("    ({}, {}): pc {} gange, C64 {} gange, foerst trin {pass}", x * 16, y * 8, n[0], n[1]);
    }
    // jorden: punkter, der ikke er baggrund paa C64, hvor pc'en intet har i naerheden
    // (hvor der er gravet, skal billedet ogsaa vaere vaek)
    let bg = std::fs::read(dir.join("c64.pics")).unwrap()[0];
    let ghosts = |s: &Shot| {
        let pc: Vec<bool> = (0..H * 160).map(|i| s.pc[2][i * 2] != 0 || s.pc[2][i * 2 + 1] != 0).collect();
        (0..H as i32 * 160).filter(|&i| s.c64[2][i as usize * 2] != bg && !near(&pc, i % 160, i / 160)).collect::<Vec<_>>()
    };
    let most = shots.iter().map(|s| (ghosts(s), s.pass)).max_by_key(|g| g.0.len()).unwrap();
    println!("JORD KUN PAA C64: hoejst {} punkter{}", most.0.len(),
        most.0.first().map_or(String::new(), |i| format!(", trin {} ved ({}, {})", most.1, i % 160 * 2, i / 160)));
    if let Some(path) = args.get(3) {
        for (i, l) in list.iter().enumerate() {
            print!("{}{} trin {}", if i % 3 == 0 { "\n" } else { " | " }, l.0, l.1);
        }
        println!();
        sheet(&list.iter().map(|l| (l.2, l.3)).collect::<Vec<_>>(), &colours, path);
    }
    // de ting, der flytter sig (sprites), til opslag
    let mut seen: BTreeMap<(i32, i32), [i32; 3]> = BTreeMap::new();
    for s in &shots {
        for p in s.sprites.iter().filter(|p| (0..320).contains(&p[4]) && (0..160).contains(&p[5])) {
            seen.entry((p[3], p[1])).or_insert([s.pass as i32, p[4], p[5]]);
        }
    }
    for ((common, anim), [pass, x, y]) in seen {
        println!("sprite {} {anim:#x}: foerst trin {pass} ved ({x}, {y})", if common == 1 { "faelles" } else { "stil" });
    }
}
