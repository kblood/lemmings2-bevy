//! Et Amiga-billede som C64-bitmap: multicolour (160 brede punkter, baggrund + 3 farver pr. celle),
//! og hires (2 farver pr. celle) i tegnraekker med skrift, hvor det rammer bedre. Fremgangsmaaden
//! er menuens (c64-front.rs): hvert kildepunkt vejes efter kanter og omrids, et bredt punkt prises
//! paa begge de punkter, det daekker, og alle saet af tre farver proeves i hver celle.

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

pub fn lab(c: [u8; 3]) -> [f32; 3] {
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

fn weighed(a: [f32; 3], b: [f32; 3], chroma: f32) -> f32 {
    let d = [0, 1, 2].map(|i| (a[i] - b[i]) * (a[i] - b[i]));
    d[0] + chroma * (d[1] + d[2])
}

/* C64'ens faste farver, valgt ved at se paa proevebilleder (L2_INTRO_BILLEDER): */
/// moerke farver loeftes, saa de ikke alle ender som sort
const GAMMA: f32 = 0.9;
/// Amiga-farvernes kuloer forstaerkes
const SATURATION: f32 = 1.3;
/// kuloerens vaegt mod lyshedens
const CHROMA: f32 = 2.0;
/// kuloeren, hvorfra en farve regnes for staerk (kun dem forstaerkes og straffes)
const STRONG: f32 = 0.11;
/// straf for en anden kuloertone (ellers bliver orange lyseroedt)
const HUE: f32 = 5.0;
/// saa meget mindre vejer lysheden for staerk orange og gul: C64'ens er moerkere end Amiga'ens
const BRIGHT: f32 = 0.65;
/// saa mange skarpe, lyse punkter i en tegncelle er skrift
const TEXT: usize = 14;

pub fn rgb12(c: u16) -> [u8; 3] {
    [(c >> 8 & 15) as u8 * 17, (c >> 4 & 15) as u8 * 17, (c & 15) as u8 * 17]
}

/// Omkostningen ved at vise hver af de 4096 Amiga-farver med hver af de 16.
type Costs = Vec<[f32; 16]>;

pub struct Converter {
    lab: Vec<[f32; 3]>,
    fixed: Costs,
}

/// Egne 16 farver til et billede: k-middel over billedets farver vejet med antal punkter. Farve 0
/// er sort. Der startes fra forrige billedes grupper, saa bitmappen ikke aendres, naar der tones.
pub struct Own {
    pub rgb: [[u8; 3]; 16],
    group: Vec<u8>,
}

impl Converter {
    pub fn new() -> Converter {
        let lab: Vec<[f32; 3]> = (0..4096).map(|c| lab(rgb12(c))).collect();
        let fixed = lab.iter().map(|&[l, a, b]| {
            // moerke farver loeftes, saa de ikke alle ender som sort. Kun staerke farver faar
            // forstaerket kuloeren: ellers bliver hvide og graa flader blaa og groenne
            let c = a.hypot(b);
            let strong = ((c - STRONG) / 0.08).clamp(0.0, 1.0);
            let sat = 1.0 + (SATURATION - 1.0) * strong;
            let want = [if l > 0.0 { l.powf(GAMMA) } else { 0.0 }, a * sat, b * sat];
            // rabatten paa lysheden gaelder kun orange og gult: roedt skal ikke blive moerkeroedt paa blaat
            let orange = (34.0..100.0).contains(&b.atan2(a).to_degrees());
            C64.map(crate::convert::lab).map(|p| {
                let pc = p[1].hypot(p[2]);
                // en kuloert farve skal helst have samme kuloertone (graa tael som halvt forkert)
                let turn = if pc < 0.03 { 0.5 } else { (1.0 - (a * p[1] + b * p[2]) / (c * pc).max(1e-6)) / 2.0 };
                let d = want[0] - p[0];
                weighed(want, p, CHROMA) - if orange { BRIGHT * strong * d * d } else { 0.0 } + HUE * turn * strong * c.min(0.15)
            })
        }).collect();
        Converter { lab, fixed }
    }

    pub fn own(&self, pic: &Picture, before: Option<&Own>) -> Own {
        let source = pic.colors.len();
        let mut weight = vec![0u32; source];
        for &p in &pic.pix {
            weight[p as usize] += 1;
        }
        let colors: Vec<[u8; 3]> = pic.colors.iter().map(|&c| rgb12(c)).collect();
        let labs: Vec<[f32; 3]> = pic.colors.iter().map(|&c| self.lab[c as usize]).collect();
        let run = |mut group: Vec<u8>| -> (f32, Own) {
            let mut rgb = [[0u8; 3]; 16];
            for _ in 0..12 {
                let mut sum = [[0u64; 4]; 16];
                for i in 0..source {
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
                for i in 0..source {
                    if weight[i] == 0 {
                        continue;
                    }
                    let best = (0..16).min_by(|&a, &b| weighed(labs[i], pal[a], 4.0).total_cmp(&weighed(labs[i], pal[b], 4.0))).unwrap() as u8;
                    if weighed(labs[i], pal[best as usize], 4.0) < weighed(labs[i], pal[group[i] as usize], 4.0) {
                        group[i] = best;
                        moved = true;
                    }
                }
                if !moved {
                    break;
                }
            }
            let pal = rgb.map(lab);
            let error = (0..source).map(|i| weight[i] as f32 * weighed(labs[i], pal[group[i] as usize], 4.0)).sum();
            (error, Own { rgb, group })
        };
        // fra bunden: de 15 hyppigste farver faar hver sin gruppe
        let mut order: Vec<usize> = (0..source).filter(|&i| weight[i] > 0 && colors[i] != [0; 3]).collect();
        order.sort_by_key(|&i| u32::MAX - weight[i]);
        let mut group = vec![0u8; source];
        let mut seeds: Vec<[u8; 3]> = vec![[0; 3]];
        for &i in &order {
            if seeds.len() < 16 && !seeds.contains(&colors[i]) {
                seeds.push(colors[i]);
            }
        }
        let seed_lab: Vec<[f32; 3]> = seeds.iter().map(|&c| lab(c)).collect();
        for i in 0..source {
            group[i] = (0..seeds.len()).min_by(|&a, &b| weighed(labs[i], seed_lab[a], 4.0).total_cmp(&weighed(labs[i], seed_lab[b], 4.0))).unwrap() as u8;
        }
        let fresh = run(group);
        match before {
            Some(b) => {
                let warm = run(b.group.clone());
                if warm.0 <= fresh.0 * 1.5 + 5.0 { warm.1 } else { fresh.1 }
            }
            None => fresh.1,
        }
    }

    /// Hvor meget hvert kildepunkt taeller: kanter mere end flader, og moerke omrids mest.
    fn weights(&self, src: &[u16]) -> Vec<f32> {
        (0..W * H).map(|i| {
            let (x, y, p) = (i % W, i / W, self.lab[src[i] as usize]);
            let near = [(x > 0).then(|| i - 1), (x + 1 < W).then(|| i + 1), (y > 0).then(|| i - W), (y + 1 < H).then(|| i + W)];
            let (mut edge, mut lighter) = (0f32, 0f32);
            for j in near.into_iter().flatten() {
                let q = self.lab[src[j] as usize];
                edge = edge.max(weighed(p, q, 1.0));
                lighter = lighter.max(q[0] - p[0]);
            }
            let w = if edge > 0.22 * 0.22 { 2.2 } else if edge > 0.12 * 0.12 { 1.48 } else { 1.0 };
            if p[0] < 0.35 && lighter > 0.2 { w * 1.8 } else { w }
        }).collect()
    }

    /// Tegnraekker med skrift: lyse, skarpe punkter op ad moerke. Kun dér maa der skiftes til hires.
    fn text_rows(&self, src: &[u16]) -> u32 {
        let l = |i: usize| self.lab[src[i] as usize][0];
        let mut rows = 0;
        for row in 0..25 {
            let mut cells = 0;
            for col in 0..40 {
                let mut n = 0;
                for y in row * 8..row * 8 + 8 {
                    for x in (col * 8).max(1)..(col * 8 + 8).min(W - 1) {
                        let i = y * W + x;
                        n += (l(i) > 0.6 && (l(i) - l(i - 1) > 0.35 || l(i) - l(i + 1) > 0.35)) as usize;
                    }
                }
                cells += (n >= TEXT) as usize;
            }
            if cells >= 3 {
                rows |= 1 << row;
            }
        }
        rows
    }

    /// Bedste multicolour-celle mod baggrunden `bg`: fejlen, de tre farver og de otte byte.
    fn multi(cost: &[[f32; 16]; 32], bg: u8, before: Option<[u8; 3]>) -> (f32, [u8; 3], [u8; 8]) {
        // kandidater: de to billigste farver for hvert punkt
        let mut used = 0u32;
        for c in cost {
            let first = (0..16).min_by(|&a, &b| c[a].total_cmp(&c[b])).unwrap();
            let second = (0..16).filter(|&a| a != first).min_by(|&a, &b| c[a].total_cmp(&c[b])).unwrap();
            used |= 1 << first | 1 << second;
        }
        let list: Vec<u8> = (0..16).filter(|&c| c != bg && used >> c & 1 != 0).collect();
        let base: [f32; 32] = std::array::from_fn(|i| cost[i][bg as usize]);
        let sum = |set: [u8; 3]| -> f32 {
            (0..32).map(|i| base[i].min(cost[i][set[0] as usize]).min(cost[i][set[1] as usize]).min(cost[i][set[2] as usize])).sum()
        };
        let n = list.len();
        let mut best = (f32::MAX, [bg; 3]);
        for i in 0..n.max(1) {
            for j in (i + 1).min(n)..n.max((i + 1).min(n) + 1) {
                for k in (j + 1).min(n)..n.max((j + 1).min(n) + 1) {
                    let set = [i, j, k].map(|x| list.get(x).copied().unwrap_or(bg));
                    let e = sum(set);
                    if e < best.0 {
                        best = (e, set);
                    }
                }
            }
        }
        // de samme farver som sidst, hvis de naesten er lige saa gode: saa flimrer det mindre
        if let Some(set) = before {
            let e = sum(set);
            if e <= best.0 * 1.04 {
                best = (e, set);
            }
        }
        let four = [bg, best.1[0], best.1[1], best.1[2]];
        let mut bytes = [0u8; 8];
        for (i, c) in cost.iter().enumerate() {
            let v = (0..4).min_by(|&a, &b| c[four[a] as usize].total_cmp(&c[four[b] as usize])).unwrap();
            bytes[i / 4] |= (v as u8) << (6 - 2 * (i % 4));
        }
        (best.0, best.1, bytes)
    }

    /// Bedste hires-celle: fejlen, skaermbyten og de otte byte.
    fn high(cost: &[[f32; 16]; 64], before: Option<u8>) -> (f32, u8, [u8; 8]) {
        let mut used = 0u32;
        for c in cost {
            let first = (0..16).min_by(|&a, &b| c[a].total_cmp(&c[b])).unwrap();
            let second = (0..16).filter(|&a| a != first).min_by(|&a, &b| c[a].total_cmp(&c[b])).unwrap();
            used |= 1 << first | 1 << second;
        }
        let list: Vec<u8> = (0..16).filter(|&c| used >> c & 1 != 0).collect();
        let sum = |a: u8, b: u8| -> f32 { cost.iter().map(|c| c[a as usize].min(c[b as usize])).sum() };
        let mut best = (f32::MAX, [0u8; 2]);
        for (i, &a) in list.iter().enumerate() {
            for &b in &list[i..] {
                let e = sum(a, b);
                if e < best.0 {
                    best = (e, [a, b]);
                }
            }
        }
        if let Some(s) = before {
            let e = sum(s & 15, s >> 4);
            if e <= best.0 * 1.04 {
                best = (e, [s & 15, s >> 4]);
            }
        }
        let two = best.1;
        let mut bytes = [0u8; 8];
        for (i, c) in cost.iter().enumerate() {
            bytes[i / 8] |= ((c[two[1] as usize] < c[two[0] as usize]) as u8) << (7 - i % 8);
        }
        (best.0, two[1] << 4 | two[0], bytes)
    }

    /// `own`: billedets egne farver, ellers C64'ens faste.
    pub fn convert(&self, pic: &Picture, own: Option<&Own>, before: Option<&Frame>) -> Frame {
        let src: Vec<u16> = pic.pix.iter().map(|&i| pic.colors[i as usize]).collect();
        let own_costs: Option<Costs> = own.map(|o| {
            let pal = o.rgb.map(lab);
            let mut costs = vec![[0f32; 16]; 4096];
            for &c in &pic.colors {
                costs[c as usize] = pal.map(|p| weighed(self.lab[c as usize], p, 1.0));
            }
            costs
        });
        let costs = own_costs.as_ref().unwrap_or(&self.fixed);
        let weight = self.weights(&src);
        let fine = |i: usize| -> [f32; 16] { costs[src[i] as usize].map(|d| d * weight[i]) };
        // et bredt punkt: summen over begge de punkter, det daekker
        let wide: Vec<[f32; 16]> = (0..160 * H).map(|i| {
            let at = i / 160 * W + i % 160 * 2;
            let (a, b) = (fine(at), fine(at + 1));
            std::array::from_fn(|c| a[c] + b[c])
        }).collect();
        // baggrunden: den af de tre hyppigste, der giver mindst fejl
        let mut count = [0u32; 16];
        for c in &wide {
            count[(0..16).min_by(|&a, &b| c[a].total_cmp(&c[b])).unwrap()] += 1;
        }
        let mut order: Vec<u8> = (0..16).collect();
        order.sort_by_key(|&c| u32::MAX - count[c as usize]);
        let cell = |row: usize, col: usize| -> [[f32; 16]; 32] { std::array::from_fn(|i| wide[(row * 8 + i / 4) * 160 + col * 4 + i % 4]) };
        let rows: Vec<Vec<[[f32; 16]; 32]>> = (0..25).map(|r| (0..40).map(|c| cell(r, c)).collect()).collect();
        let total = |bg: u8| -> f32 { rows.iter().flatten().map(|c| Self::multi(c, bg, None).0).sum() };
        let mut bg = order[0];
        let mut least = total(bg);
        for &c in &order[1..3] {
            if count[c as usize] > 1000 {
                let e = total(c);
                if e < least {
                    (bg, least) = (c, e);
                }
            }
        }
        // samme baggrund som sidst, hvis den stadig er naesten lige saa god
        if let Some(b) = before {
            if b.background != bg && total(b.background) <= least * 1.04 {
                bg = b.background;
            }
        }
        let text = self.text_rows(&src);
        let mut f = Frame { data: vec![0; BYTES], background: bg, hires: 0 };
        for row in 0..25 {
            let was_high = before.is_some_and(|b| b.hires >> row & 1 != 0);
            let multi: Vec<_> = (0..40).map(|col| {
                let at = row * 40 + col;
                let set = before.filter(|_| !was_high).map(|b| [b.data[SCREEN + at] >> 4, b.data[SCREEN + at] & 15, b.data[COLOR + at]]);
                Self::multi(&rows[row][col], bg, set)
            }).collect();
            let high: Vec<_> = if text >> row & 1 != 0 {
                (0..40).map(|col| {
                    let cost: [[f32; 16]; 64] = std::array::from_fn(|i| fine((row * 8 + i / 8) * W + col * 8 + i % 8));
                    Self::high(&cost, before.filter(|_| was_high).map(|b| b.data[SCREEN + row * 40 + col]))
                }).collect()
            } else {
                Vec::new()
            };
            let em: f32 = multi.iter().map(|m| m.0).sum();
            let eh: f32 = high.iter().map(|h| h.0).sum();
            // lidt traeghed, saa en raekke ikke skifter frem og tilbage
            let hires = !high.is_empty() && eh < em * if was_high { 1.05 } else { 0.95 };
            if hires {
                f.hires |= 1 << row;
            }
            for col in 0..40 {
                let at = row * 40 + col;
                let (screen, color, bytes) = if hires {
                    (high[col].1, 0, high[col].2)
                } else {
                    let (_, set, bytes) = multi[col];
                    (set[0] << 4 | set[1], set[2], bytes)
                };
                f.data[at * 8..at * 8 + 8].copy_from_slice(&bytes);
                f.data[SCREEN + at] = screen;
                f.data[COLOR + at] = color;
            }
        }
        f
    }

    /// Billedet, som C64'en viser det: et farvenummer pr. punkt (320 x 200).
    pub fn numbers(&self, f: &Frame) -> Vec<u8> {
        let mut out = vec![0; W * H];
        for y in 0..H {
            for x in 0..W {
                let cell = y / 8 * 40 + x / 8;
                let b = f.data[cell * 8 + y % 8];
                out[y * W + x] = if f.hires >> (y / 8) & 1 != 0 {
                    if b >> (7 - x % 8) & 1 != 0 { f.data[SCREEN + cell] >> 4 } else { f.data[SCREEN + cell] & 15 }
                } else {
                    match b >> (6 - (x % 8 & 6)) & 3 {
                        0 => f.background,
                        1 => f.data[SCREEN + cell] >> 4,
                        2 => f.data[SCREEN + cell] & 15,
                        _ => f.data[COLOR + cell] & 15,
                    }
                };
            }
        }
        out
    }

    /// Billedet, som C64'en viser det (320 x 200 RGB).
    pub fn show(&self, f: &Frame, rgb: &[[u8; 3]; 16]) -> Vec<u8> {
        self.numbers(f).iter().flat_map(|&c| rgb[c as usize]).collect()
    }
}
