//! Et Amiga-billede som C64-bitmap: multicolour (160 brede punkter, baggrund + 3 farver pr. celle),
//! og hires (2 farver pr. celle) i de tegnraekker, hvor det rammer bedre - det er dér, teksten staar.

use crate::amiga::{H, Picture, W};

/// Colodore, som resten af C64-udgaven regner med (l2-app, c64-front).
pub const C64: [[u8; 3]; 16] = [
    [0x00, 0x00, 0x00], [0xff, 0xff, 0xff], [0x81, 0x33, 0x38], [0x75, 0xce, 0xc8],
    [0x8e, 0x3c, 0x97], [0x56, 0xac, 0x4d], [0x2e, 0x2c, 0x9b], [0xed, 0xf1, 0x71],
    [0x8e, 0x50, 0x29], [0x55, 0x38, 0x00], [0xc4, 0x6c, 0x71], [0x4a, 0x4a, 0x4a],
    [0x7b, 0x7b, 0x7b], [0xa9, 0xff, 0x9f], [0x70, 0x6d, 0xeb], [0xb2, 0xb2, 0xb2],
];

pub const BITMAP: usize = 8000;
pub const SCREEN: usize = 8000;
pub const COLOR: usize = 9000;
pub const BYTES: usize = 10000;

#[derive(Clone)]
pub struct Frame {
    /// bitmap (8000), skaerm-RAM (1000), farve-RAM (1000)
    pub data: Vec<u8>,
    pub background: u8,
    /// bit n: tegnraekke n er hires
    pub hires: u32,
}

/// Menuens regler (c64-front.rs, `colour`): en eller to C64-farver efter kuloer og lys.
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
        h if !(14.0..335.0).contains(&h) => match v {
            v if v < 0.30 => (0, 2),
            v if v < 0.65 || s > 0.6 => one(2),
            _ => one(10),
        },
        h if h < 40.0 => match v {
            v if v < 0.25 => (0, 9),
            v if v < 0.50 => one(9),
            v if v < 0.90 => one(8),
            _ if s < 0.6 => one(10),
            _ => one(8),
        },
        h if h < 70.0 => match v {
            v if v < 0.45 => one(9),
            v if v < 0.65 => one(8),
            v if v < 0.82 => (8, 7),
            _ => one(7),
        },
        h if h < 165.0 => match v {
            v if v < 0.24 => (0, 5),
            v if v < 0.80 || s > 0.75 => one(5),
            _ => one(13),
        },
        h if h < 195.0 => one(if v < 0.45 { 11 } else { 3 }),
        h if h < 260.0 => match v {
            v if v < 0.22 => one(0),
            v if v < 0.30 => (0, 6),
            v if v < 0.60 => one(6),
            _ if s < 0.45 => (14, 15),
            _ => one(14),
        },
        h if h < 290.0 => match v {
            v if v < 0.30 => (0, 6),
            v if v < 0.60 => (6, 4),
            _ if s < 0.45 => (14, 15),
            _ => one(4),
        },
        _ => match v {
            v if v < 0.22 => (0, 6),
            v if v < 0.36 => (2, 6),
            v if v < 0.50 => (4, 11),
            v if v < 0.75 => one(4),
            _ => one(10),
        },
    }
}

fn lab(c: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = c.map(|v| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    });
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
    d[0] + 4.0 * (d[1] + d[2])
}

pub fn rgb12(c: u16) -> [u8; 3] {
    [(c >> 8 & 15) as u8 * 17, (c >> 4 & 15) as u8 * 17, (c & 15) as u8 * 17]
}

/// De 16 farver, der regnes til.
pub struct Palette {
    lab: [[f32; 3]; 16],
    near: [[f32; 16]; 16],
}

impl Palette {
    pub fn new(rgb: [[u8; 3]; 16]) -> Palette {
        let l = rgb.map(lab);
        Palette { lab: l, near: std::array::from_fn(|a| std::array::from_fn(|b| dist(l[a], l[b]))) }
    }
    fn nearest(&self, c: [f32; 3]) -> u8 {
        (0..16).min_by(|&a, &b| dist(c, self.lab[a]).total_cmp(&dist(c, self.lab[b]))).unwrap() as u8
    }
}

pub struct Converter {
    pair: Vec<(u8, u8)>,
    lab: Vec<[f32; 3]>,
    pub fixed: Palette,
}

/// Saa mange farver i Amiga-billedet.
const SOURCE: usize = 32;

/// Egne 16 farver til et billede: k-middel over de 32 farveregistre vejet med antal punkter. Farve 0
/// er sort. Der startes fra forrige billedes grupper, saa bitmappen ikke aendres, naar der tones.
pub struct Own {
    pub rgb: [[u8; 3]; 16],
    group: [u8; SOURCE],
}

impl Converter {
    pub fn new() -> Converter {
        Converter {
            pair: (0..4096).map(|c| colour(rgb12(c))).collect(),
            lab: (0..4096).map(|c| lab(rgb12(c))).collect(),
            fixed: Palette::new(C64),
        }
    }

    pub fn own(&self, pic: &Picture, before: Option<&Own>) -> Own {
        let mut weight = [0u32; SOURCE];
        for &p in &pic.pix {
            weight[p as usize & 31] += 1;
        }
        let colors = pic.colors.map(rgb12);
        let labs: [[f32; 3]; SOURCE] = std::array::from_fn(|i| self.lab[pic.colors[i] as usize]);
        let run = |mut group: [u8; SOURCE]| -> (f32, Own) {
            let mut rgb = [[0u8; 3]; 16];
            for _ in 0..12 {
                let mut sum = [[0u64; 4]; 16];
                for i in 0..SOURCE {
                    let g = &mut sum[group[i] as usize];
                    for k in 0..3 {
                        g[k] += colors[i][k] as u64 * weight[i] as u64;
                    }
                    g[3] += weight[i] as u64;
                }
                for g in 1..16 {
                    if sum[g][3] > 0 {
                        rgb[g] = std::array::from_fn(|k| (sum[g][k] / sum[g][3]) as u8);
                    }
                }
                let pal = rgb.map(lab);
                let mut moved = false;
                for i in 0..SOURCE {
                    if weight[i] == 0 {
                        continue;
                    }
                    let best = (0..16).min_by(|&a, &b| dist(labs[i], pal[a]).total_cmp(&dist(labs[i], pal[b]))).unwrap() as u8;
                    if dist(labs[i], pal[best as usize]) < dist(labs[i], pal[group[i] as usize]) {
                        group[i] = best;
                        moved = true;
                    }
                }
                if !moved {
                    break;
                }
            }
            let pal = rgb.map(lab);
            let error = (0..SOURCE).map(|i| weight[i] as f32 * dist(labs[i], pal[group[i] as usize])).sum();
            (error, Own { rgb, group })
        };
        // fra bunden: de 15 hyppigste farver faar hver sin gruppe
        let mut order: Vec<usize> = (0..SOURCE).filter(|&i| weight[i] > 0 && colors[i] != [0; 3]).collect();
        order.sort_by_key(|&i| u32::MAX - weight[i]);
        let mut group = [0u8; SOURCE];
        let mut seeds: Vec<[u8; 3]> = vec![[0; 3]];
        for &i in &order {
            if seeds.len() < 16 && !seeds.contains(&colors[i]) {
                seeds.push(colors[i]);
            }
        }
        let seed_lab: Vec<[f32; 3]> = seeds.iter().map(|&c| lab(c)).collect();
        for i in 0..SOURCE {
            group[i] = (0..seeds.len()).min_by(|&a, &b| dist(labs[i], seed_lab[a]).total_cmp(&dist(labs[i], seed_lab[b]))).unwrap() as u8;
        }
        let fresh = run(group);
        match before {
            Some(b) => {
                let warm = run(b.group);
                if warm.0 <= fresh.0 * 1.5 + 5.0 { warm.1 } else { fresh.1 }
            }
            None => fresh.1,
        }
    }

    /// De `n` hyppigste farver i cellen (uden `skip`).
    fn top(&self, px: &[u8], skip: Option<u8>, n: usize) -> Vec<u8> {
        let mut count = [0u32; 16];
        for &p in px {
            count[p as usize] += 1;
        }
        if let Some(s) = skip {
            count[s as usize] = 0;
        }
        let mut order: Vec<u8> = (0..16).filter(|&c| count[c as usize] > 0).collect();
        order.sort_by_key(|&c| (u32::MAX - count[c as usize], c));
        order.truncate(n);
        order
    }

    fn closest(&self, pal: &Palette, want: u8, among: &[u8]) -> usize {
        (0..among.len()).min_by(|&a, &b| pal.near[want as usize][among[a] as usize].total_cmp(&pal.near[want as usize][among[b] as usize])).unwrap_or(0)
    }

    /// `own`: billedets egne farver, ellers C64'ens faste med menuens farveregler.
    pub fn convert(&self, pic: &Picture, own: Option<&Own>, before: Option<&Frame>) -> Frame {
        let src: Vec<u16> = pic.pix.iter().map(|&i| pic.colors[i as usize]).collect();
        let own_pal = own.map(|o| Palette::new(o.rgb));
        let pal = own_pal.as_ref().unwrap_or(&self.fixed);
        // gennemsnittet af de to punkter, et bredt punkt daekker
        let half: Vec<u16> = (0..160 * H).map(|i| {
            let (x, y) = (i % 160, i / 160);
            let (a, b) = (rgb12(src[y * W + x * 2]), rgb12(src[y * W + x * 2 + 1]));
            let m: [u16; 3] = std::array::from_fn(|k| (a[k] as u16 + b[k] as u16) / 2);
            (m[0] + 8) / 17 << 8 | (m[1] + 8) / 17 << 4 | (m[2] + 8) / 17
        }).collect();
        // de oenskede farver i begge oploesninger
        let (wide, fine): (Vec<u8>, Vec<u8>) = match own {
            Some(_) => {
                let near: std::collections::HashMap<u16, u8> = half.iter().chain(&src).map(|&c| (c, 0)).collect::<std::collections::HashMap<_, _>>().into_keys().map(|c| (c, pal.nearest(self.lab[c as usize]))).collect();
                (half.iter().map(|c| near[c]).collect(), src.iter().map(|c| near[c]).collect())
            }
            None => (
                half.iter().enumerate().map(|(i, &c)| {
                    let (p, q) = self.pair[c as usize];
                    if (i % 160 + i / 160) % 2 == 0 { p } else { q }
                }).collect(),
                src.iter().map(|&c| {
                    let (p, q) = self.pair[c as usize];
                    if p == 0 { q } else { p }
                }).collect(),
            ),
        };
        let mut count = [0u32; 16];
        for &p in &wide {
            count[p as usize] += 1;
        }
        let mut bg = (0..16).max_by_key(|&c| count[c]).unwrap() as u8;
        // samme baggrund som sidst, hvis den stadig er naesten lige saa hyppig: saa aendres faerre byte
        if let Some(b) = before {
            if count[b.background as usize] * 3 >= count[bg as usize] * 2 {
                bg = b.background;
            }
        }
        let mut f = Frame { data: vec![0; BYTES], background: bg, hires: 0 };
        for row in 0..25 {
            let mut multi = [(0u8, 0u8, [0u8; 8]); 40];
            let mut high = [(0u8, [0u8; 8]); 40];
            let (mut em, mut eh) = (0f32, 0f32);
            for col in 0..40 {
                let px: Vec<u8> = (0..32).map(|i| wide[(row * 8 + i / 4) * 160 + col * 4 + i % 4]).collect();
                let mut three = self.top(&px, Some(bg), 3);
                three.resize(3, bg);
                let four = [bg, three[0], three[1], three[2]];
                let mut bytes = [0u8; 8];
                for (i, &p) in px.iter().enumerate() {
                    let v = self.closest(pal, p, &four);
                    bytes[i / 4] |= (v as u8) << (6 - 2 * (i % 4));
                    for k in 0..2 {
                        let s = src[(row * 8 + i / 4) * W + (col * 4 + i % 4) * 2 + k];
                        em += dist(self.lab[s as usize], pal.lab[four[v] as usize]);
                    }
                }
                multi[col] = (four[1] << 4 | four[2], four[3], bytes);
                // hires: det farvepar, der giver mindst fejl; skarpe kanter (bogstaver) vejer tungest
                let at: [usize; 64] = std::array::from_fn(|i| (row * 8 + i / 8) * W + col * 8 + i % 8);
                let px = at.map(|a| fine[a]);
                let cost: Vec<[f32; 16]> = at.iter().map(|&a| {
                    let c = self.lab[src[a] as usize];
                    let mut edge = 0f32;
                    for n in [a.checked_sub(1), Some(a + 1), a.checked_sub(W), Some(a + W)].into_iter().flatten() {
                        if let Some(&s) = src.get(n) {
                            edge = edge.max((c[0] - self.lab[s as usize][0]).abs());
                        }
                    }
                    let w = 1.0 + 6.0 * (edge - 0.2).max(0.0);
                    pal.lab.map(|p| w * dist(c, p))
                }).collect();
                let mut present = self.top(&px, None, 8);
                present.sort();
                let mut best = (f32::MAX, [present[0]; 2]);
                for (i, &a) in present.iter().enumerate() {
                    for &b in &present[i..] {
                        let e: f32 = cost.iter().map(|c| c[a as usize].min(c[b as usize])).sum();
                        if e < best.0 {
                            best = (e, [a, b]);
                        }
                    }
                }
                let two = best.1;
                let mut bytes = [0u8; 8];
                for (i, c) in cost.iter().enumerate() {
                    let v = (c[two[1] as usize] < c[two[0] as usize]) as usize;
                    bytes[i / 8] |= (v as u8) << (7 - i % 8);
                    eh += dist(self.lab[src[at[i]] as usize], pal.lab[two[v] as usize]);
                }
                high[col] = (two[1] << 4 | two[0], bytes);
            }
            // lidt traeghed, saa en raekke ikke skifter frem og tilbage
            let keep = before.is_some_and(|b| b.hires >> row & 1 != 0);
            let hires = eh < em * if keep { 0.95 } else { 0.8 };
            if hires {
                f.hires |= 1 << row;
            }
            for col in 0..40 {
                let at = row * 40 + col;
                let (screen, color, bytes) = if hires { (high[col].0, 0, high[col].1) } else { multi[col] };
                f.data[at * 8..at * 8 + 8].copy_from_slice(&bytes);
                f.data[SCREEN + at] = screen;
                f.data[COLOR + at] = color;
            }
        }
        f
    }

    /// Billedet, som C64'en viser det (320 x 200 RGB).
    pub fn show(&self, f: &Frame, rgb: &[[u8; 3]; 16]) -> Vec<u8> {
        let mut out = vec![0; W * H * 3];
        for y in 0..H {
            for x in 0..W {
                let cell = y / 8 * 40 + x / 8;
                let b = f.data[cell * 8 + y % 8];
                let c = if f.hires >> (y / 8) & 1 != 0 {
                    if b >> (7 - x % 8) & 1 != 0 { f.data[SCREEN + cell] >> 4 } else { f.data[SCREEN + cell] & 15 }
                } else {
                    match b >> (6 - (x % 8 & 6)) & 3 {
                        0 => f.background,
                        1 => f.data[SCREEN + cell] >> 4,
                        2 => f.data[SCREEN + cell] & 15,
                        _ => f.data[COLOR + cell] & 15,
                    }
                };
                out[(y * W + x) * 3..(y * W + x) * 3 + 3].copy_from_slice(&rgb[c as usize]);
            }
        }
        out
    }
}
