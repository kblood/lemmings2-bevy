//! Billeder uden bevaegelig baggrund (slutningen, talismanen): multicolour med faste skakmoenstre.
//! I hver celle vaelges de tre farver ud over baggrunden, hvis blandinger rammer bedst. En celle
//! afhaenger kun af sit eget indhold, saa det, der staar stille, aendrer sig aldrig.

use crate::amiga::{H, W};
use crate::convert::{BYTES, COLOR, Frame, SCREEN, lab};

fn linear(v: u8) -> f32 {
    let v = v as f32 / 255.0;
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

/// Lab ud fra linaert lys.
fn lab_linear(c: [f32; 3]) -> [f32; 3] {
    lab(c.map(|v| {
        let s = if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        (s * 255.0).round().clamp(0.0, 255.0) as u8
    }))
}

#[derive(Clone, Copy)]
pub struct Tuning {
    /// lyshedens potens: under 1 loeftes de moerke farver
    pub gamma: f32,
    pub saturation: f32,
    /// kuloerens vaegt mod lyshedens
    pub chroma: f32,
    /// straf for uro: forskellen i lyshed mellem de to blandede farver
    pub noise: f32,
    /// de farvenumre, der maa bruges (et bit for hvert)
    pub colors: u16,
}

/// Blandingerne: to farver og hvor mange fjerdedele der er af den anden (0 = ren farve).
struct Mix {
    a: u8,
    b: u8,
    part: u8,
    lab: [f32; 3],
    noise: f32,
}

pub struct Dither {
    mixes: Vec<Vec<Mix>>, // [a * 16 + b], a <= b
    tuning: Tuning,
}

/// taerskler for 2 x 2 punkter
const BAYER: [[u8; 2]; 2] = [[0, 2], [3, 1]];

impl Dither {
    pub fn new(pal: &[[u8; 3]; 16], tuning: Tuning) -> Dither {
        let lin = pal.map(|c| c.map(linear));
        let mut mixes: Vec<Vec<Mix>> = (0..256).map(|_| Vec::new()).collect();
        let may = |c: usize| tuning.colors >> c & 1 != 0;
        for a in (0..16usize).filter(|&a| may(a)) {
            mixes[a * 17].push(Mix { a: a as u8, b: a as u8, part: 0, lab: lab(pal[a]), noise: 0.0 });
            for b in (a + 1..16).filter(|&b| may(b)) {
                let d = lab(pal[a])[0] - lab(pal[b])[0];
                for part in 1..4u8 {
                    let t = part as f32 / 4.0;
                    let c = std::array::from_fn(|i| lin[a][i] * (1.0 - t) + lin[b][i] * t);
                    mixes[a * 16 + b].push(Mix {
                        a: a as u8,
                        b: b as u8,
                        part,
                        lab: lab_linear(c),
                        noise: tuning.noise * d * d * t * (1.0 - t) * 4.0,
                    });
                }
            }
        }
        Dither { mixes, tuning }
    }

    fn want(&self, colors: &[u16]) -> [f32; 3] {
        let mut c = [0f32; 3];
        for &v in colors {
            for (i, s) in [8, 4, 0].into_iter().enumerate() {
                c[i] += linear((v >> s & 15) as u8 * 17) / colors.len() as f32;
            }
        }
        let [l, a, b] = lab_linear(c);
        [l.max(0.0).powf(self.tuning.gamma), a * self.tuning.saturation, b * self.tuning.saturation]
    }

    /// Bedste pris og blanding for hvert par; `n` punkter.
    fn table(&self, points: &[[f32; 3]]) -> Vec<[(f32, u8); 256]> {
        points.iter().map(|w| {
            let mut out = [(f32::MAX, 0u8); 256];
            for (at, list) in self.mixes.iter().enumerate() {
                for (k, m) in list.iter().enumerate() {
                    let d = [0, 1, 2].map(|i| (w[i] - m.lab[i]) * (w[i] - m.lab[i]));
                    let e = d[0] + self.tuning.chroma * (d[1] + d[2]) + m.noise;
                    if e < out[at].0 {
                        out[at] = (e, k as u8);
                    }
                }
            }
            out
        }).collect()
    }

    /// Vaelger `extra` farver ud over `base` og giver dem med farvenummeret for hvert punkt.
    fn cell(&self, points: &[[f32; 3]], at: &[(usize, usize)], base: Option<u8>, extra: usize) -> (Vec<u8>, Vec<u8>) {
        let t = self.table(points);
        // de otte farver, der oftest er med i den bedste blanding
        let mut votes = [0f32; 16];
        for p in &t {
            let mut order: Vec<usize> = (0..256).filter(|&i| p[i].0 < f32::MAX).collect();
            order.sort_by(|&a, &b| p[a].0.total_cmp(&p[b].0));
            for (k, &i) in order[..6].iter().enumerate() {
                votes[i / 16] += 1.0 / (k + 1) as f32;
                votes[i % 16] += 1.0 / (k + 1) as f32;
            }
        }
        let mut list: Vec<u8> = (0..16).filter(|&c| Some(c) != base && self.tuning.colors >> c & 1 != 0).collect();
        list.sort_by(|&a, &b| votes[b as usize].total_cmp(&votes[a as usize]));
        list.truncate(8);
        let mut best = (f32::MAX, Vec::new());
        for bits in 0u32..1 << list.len() {
            if bits.count_ones() as usize != extra {
                continue;
            }
            let mut set: Vec<u8> = base.into_iter().collect();
            set.extend(list.iter().enumerate().filter(|(i, _)| bits >> i & 1 != 0).map(|(_, &c)| c));
            let pairs = Self::pairs(&set);
            let e: f32 = t.iter().map(|p| pairs.iter().map(|&i| p[i].0).fold(f32::MAX, f32::min)).sum();
            if e < best.0 {
                best = (e, set);
            }
        }
        let set = best.1;
        let pairs = Self::pairs(&set);
        let numbers = t.iter().zip(at).map(|(p, &(x, y))| {
            let &i = pairs.iter().min_by(|&&a, &&b| p[a].0.total_cmp(&p[b].0)).unwrap();
            let m = &self.mixes[i][p[i].1 as usize];
            if m.part > BAYER[y & 1][x & 1] { m.b } else { m.a }
        }).collect();
        (set, numbers)
    }

    fn pairs(set: &[u8]) -> Vec<usize> {
        let mut out = Vec::new();
        for (i, &a) in set.iter().enumerate() {
            for &b in &set[i..] {
                out.push(a.min(b) as usize * 16 + a.max(b) as usize);
            }
        }
        out
    }

    /// Multicolour-celle: 64 kildepunkter -> bitmap (8), skaerm-RAM, farve-RAM. `line` er cellens
    /// oeverste linje i moensteret.
    pub fn multi(&self, src: &[u16; 64], bg: u8, line: usize) -> [u8; 10] {
        let mut out = [0u8; 10];
        let points: Vec<[f32; 3]> = (0..32).map(|i| self.want(&src[i * 2..i * 2 + 2])).collect();
        let at: Vec<(usize, usize)> = (0..32).map(|i| (i % 4, line + i / 4)).collect();
        let (set, numbers) = self.cell(&points, &at, Some(bg), 3);
        for (i, n) in numbers.iter().enumerate() {
            let v = set.iter().position(|c| c == n).unwrap() as u8;
            out[i / 4] |= v << (6 - 2 * (i % 4));
        }
        out[8] = set[1] << 4 | set[2];
        out[9] = set[3];
        out
    }

    /// Tre farver til en hel multicolour-sprite; hvert brede punkt har de kildepunkter, det daekker.
    pub fn sprite(&self, src: &[Vec<u16>], at: &[(usize, usize)]) -> (Vec<u8>, Vec<u8>) {
        let points: Vec<[f32; 3]> = src.iter().map(|c| self.want(c)).collect();
        self.cell(&points, at, None, 3)
    }

    /// Hires-celle: to farver.
    pub fn high(&self, src: &[u16; 64], line: usize) -> [u8; 10] {
        let mut out = [0u8; 10];
        let points: Vec<[f32; 3]> = src.iter().map(|&c| self.want(&[c])).collect();
        let at: Vec<(usize, usize)> = (0..64).map(|i| (i % 8, line + i / 8)).collect();
        let (set, numbers) = self.cell(&points, &at, None, 2);
        for (i, &n) in numbers.iter().enumerate() {
            out[i / 8] |= ((n == set[1]) as u8) << (7 - i % 8);
        }
        out[8] = set[1] << 4 | set[0];
        out
    }

    /// Den farve i paletten, der ligger naermest (baggrunden undtaget).
    pub fn nearest(&self, color: u16) -> u8 {
        let w = self.want(&[color]);
        (1..16u8).filter(|&c| self.tuning.colors >> c & 1 != 0).min_by(|&a, &b| {
            let e = |c: u8| {
                let l = self.mixes[c as usize * 17][0].lab;
                (w[0] - l[0]).powi(2) + self.tuning.chroma * ((w[1] - l[1]).powi(2) + (w[2] - l[2]).powi(2))
            };
            e(a).total_cmp(&e(b))
        }).unwrap()
    }
}

pub fn source_cell(src: &[u16], row: usize, col: usize) -> [u16; 64] {
    std::array::from_fn(|i| src[(row * 8 + i / 8) * W + col * 8 + i % 8])
}

/// Laegger en celle (bitmap, skaerm, farve) i de 10000 byte.
pub fn put(data: &mut [u8], row: usize, col: usize, cell: &[u8; 10]) {
    let at = row * 40 + col;
    data[at * 8..at * 8 + 8].copy_from_slice(&cell[..8]);
    data[SCREEN + at] = cell[8];
    data[COLOR + at] = cell[9];
}

/// Et helt billede. Raekkerne i `hires` faar to farver pr. celle. Ens celler regnes kun een gang.
pub fn picture(d: &Dither, src: &[u16], hires: u32, seen: &mut Seen) -> Frame {
    let mut f = Frame { data: vec![0; BYTES], background: 0, hires };
    let cells: Vec<(usize, usize, Key)> = (0..1000)
        .map(|i| (i / 40, i % 40, (source_cell(src, i / 40, i % 40), hires >> (i / 40) & 1 != 0)))
        .collect();
    let mut new: Vec<Key> = cells.iter().map(|c| c.2).filter(|k| !seen.contains_key(k)).collect();
    new.sort();
    new.dedup();
    let done: Vec<[u8; 10]> = std::thread::scope(|s| {
        let work: Vec<_> = new
            .chunks(new.len().div_ceil(4).max(1))
            .map(|part| s.spawn(move || part.iter().map(|(c, high)| if *high { d.high(c, 0) } else { d.multi(c, 0, 0) }).collect::<Vec<_>>()))
            .collect();
        work.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    seen.extend(new.into_iter().zip(done));
    for (row, col, key) in &cells {
        put(&mut f.data, *row, *col, &seen[key]);
    }
    f
}

pub type Key = ([u16; 64], bool);
pub type Seen = std::collections::HashMap<Key, [u8; 10]>;

const _: () = assert!(W == 320 && H == 200);
