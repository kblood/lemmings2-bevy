//! Banernes egne 16 farver, til maskiner, der selv kan saette dem (C64 Ultimate,
//! palet-kommandoen $52; se c64/GRAFIK.md). Banen faar et billede til, regnet til
//! sin egen palet af pc'ens farver. Det ligger for sig i build/egne<N>.bin og kun
//! i pakken (pack.py): VICE og almindelige maskiner ser det aldrig.
//!
//! Filen er to stykker af banebilledet, som load.c laegger oven i det faste saet:
//!
//!     REU $72400-$7A3FF   objekternes billeder og effekterne
//!     REU $30000-$3BFFF   hoved, panel, bitmap, skaerm- og farve-RAM;
//!                         sidst paletten (48 byte) og maerket "L2EF"
//!     REU $5C400, $7C000  kun oevebanerne: PRACTICE nedenfor
use super::{dist, lab, rgb};

pub const HIGH: std::ops::Range<usize> = 0x72400..0x7a400;
pub const LOW: std::ops::Range<usize> = 0x30000..0x3c000;
pub const PIECES: [std::ops::Range<usize>; 2] = [HIGH, LOW];
/// Paa oevebanerne ogsaa evnernes ikoner og de sidste effektfelter (c64fx.rs: SPARE).
pub const PRACTICE: [std::ops::Range<usize>; 2] = [0x5c400..0x5f800, 0x7c000..0x7d000];
pub const PALETTE: usize = 0x3bfc0;
pub const MARK: usize = 0x3bff0;

/// Paletten sorte og hvide: kant, tal og sigtekorn bruger dem fast (view.c). Den
/// hvide er et maerke: findes den i maskinens palet, er det vores (front.c).
pub const BLACK: [u8; 3] = [0, 0, 0];
pub const WHITE: [u8; 3] = [0xfe, 0xff, 0xfd];

/// Evner, der bygger med farve 7.
const BUILDERS: [u16; 7] = [0x03, 0x13, 0x1f, 0x22, 0x27, 0x2f, 0x30];

pub struct Own {
    pub palette: [[u8; 3]; 16],
    pub bg: usize,
    pub lemming: [u8; 3],
    pub brick: u8,
}

fn bytes(c: [f32; 3]) -> [u8; 3] {
    c.map(|v| v.round() as u8)
}

/// To kildepunkter bliver til eet: gennemsnittet, men bunden (farve 0) viger, saa
/// kanter faar hverken takker eller en blanding med bunden.
pub fn halve([a, b]: [u8; 2], colours: &[[f32; 3]; 16]) -> [f32; 3] {
    match (a, b) {
        (0, v) | (v, 0) => colours[v as usize],
        _ => [0, 1, 2].map(|k| (colours[a as usize][k] + colours[b as usize][k]) / 2.0),
    }
}

/// Farverne i et billede med deres vaegt: roden af andelen, saa smaa ting i en
/// klar farve taeller med.
pub fn weigh(px: &[[f32; 3]], weight: f32) -> Vec<([f32; 3], f32)> {
    let mut count = std::collections::BTreeMap::new();
    for c in px {
        // to hele tal delt med to: tallene er ens, naar farverne er det
        *count.entry(c.map(f32::to_bits)).or_insert(0u32) += 1;
    }
    let share = |n: u32| (n as f32 / px.len() as f32).sqrt();
    count.into_iter().map(|(c, n)| (c.map(f32::from_bits), weight * share(n))).collect()
}

/// Vaelger paletten: sort, hvid, bunden og figurernes tre farver ligger fast og er
/// pc'ens egne; resten deles mellem det, banen og panelet viser mest af.
/// `seen` er farverne med deres vaegt.
pub fn choose(colours: &[u16; 16], skills: &[u16; 8], seen: &[([f32; 3], f32)]) -> Own {
    let mut pal: Vec<[u8; 3]> = vec![BLACK, WHITE];
    let mut lock = |c: u16| -> usize {
        let c = bytes(rgb(c));
        // den hvide er kun naesten hvid
        let same = |p: &[u8; 3]| p.iter().zip(&c).all(|(a, b)| a.abs_diff(*b) <= 2);
        pal.iter().position(same).unwrap_or_else(|| {
            pal.push(c);
            pal.len() - 1
        })
    };
    let bg = lock(colours[0]);
    let lemming = [1, 2, 3].map(|i| lock(colours[i]) as u8);
    if BUILDERS.iter().any(|b| skills.contains(b)) {
        lock(colours[7]);
    }
    let fixed = pal.len();
    let labs: Vec<[f32; 3]> = seen.iter().map(|s| lab(s.0)).collect();
    let far = |i: usize, p: [u8; 3]| dist(labs[i], lab(p.map(f32::from)));
    // afstanden fra hver farve til den naermeste i paletten
    let mut now: Vec<f32> = (0..seen.len())
        .map(|i| pal.iter().map(|&p| far(i, p)).fold(f32::MAX, f32::min))
        .collect();
    // Foerst een ad gangen den farve, der hjaelper mest ...
    while pal.len() < 16 {
        let gain = |c: usize| {
            let p = lab(bytes(seen[c].0).map(f32::from));
            (0..seen.len()).map(|i| seen[i].1 * (now[i] - dist(labs[i], p)).max(0.0)).sum::<f32>()
        };
        let best = (0..seen.len()).map(|c| (gain(c), c)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1;
        let c = bytes(seen[best].0);
        pal.push(c);
        for (i, d) in now.iter_mut().enumerate() {
            *d = d.min(far(i, c));
        }
    }
    // ... saa flyttes de frie hen midt i det, de staar for, saa laenge det hjaelper.
    let mut cost = f32::MAX;
    for _ in 0..40 {
        let mut sums = [[0f32; 4]; 16];
        let mut total = 0.0;
        for (i, &(c, n)) in seen.iter().enumerate() {
            let d: Vec<f32> = pal.iter().map(|&p| far(i, p)).collect();
            let k = (0..16).min_by(|&a, &b| d[a].total_cmp(&d[b])).unwrap();
            total += n * d[k];
            for j in 0..3 {
                sums[k][j] += c[j] * n;
            }
            sums[k][3] += n;
        }
        if total >= cost {
            break;
        }
        cost = total;
        for (p, s) in pal.iter_mut().zip(&sums).skip(fixed) {
            if s[3] > 0.0 {
                *p = bytes([0, 1, 2].map(|k| s[k] / s[3]));
            }
        }
    }
    // Byggebrikkerne skal kunne ses, ogsaa ude i det tomme.
    let brick = lab(rgb(colours[7]));
    let d = |i: usize| dist(brick, lab(pal[i].map(f32::from)));
    let brick = (0..16).filter(|&i| i != bg).min_by(|&a, &b| d(a).total_cmp(&d(b))).unwrap() as u8;
    Own { palette: std::array::from_fn(|i| pal[i]), bg, lemming, brick }
}
