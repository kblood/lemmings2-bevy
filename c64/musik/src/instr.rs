//! Et instrument fra modulet: hvilke toner samplet indeholder, og hvilken af
//! SID'ens bølgeformer det ligner. Tre slags: en tone, en akkord (samplet
//! selv indeholder flere toner) og et slagtøj, hvor hvert billede ses for sig.
use retro_c64_sound::curve::Wave;
use std::f32::consts::TAU;

const LONG: usize = 6144;
const SIZE: usize = 16384;
/// Den højeste tone, SID'ens frekvensregister kan give på PAL.
const HIGHEST: f64 = 3848.0;

/// Amplituden ved hver frekvens (k / SIZE svingninger pr. sample).
pub fn spectrum(s: &[f32], size: usize) -> Vec<f32> {
    let n = s.len().min(size);
    let mean = s[..n].iter().sum::<f32>() / n.max(1) as f32;
    let (mut re, mut im) = (vec![0f32; size], vec![0f32; size]);
    for i in 0..n {
        re[(i as u32).reverse_bits() as usize >> (32 - size.trailing_zeros())] = (s[i] - mean) * (0.5 - 0.5 * (TAU * (i as f32 + 0.5) / n as f32).cos());
    }
    let mut len = 2;
    while len <= size {
        let turns: Vec<(f32, f32)> = (0..len / 2).map(|k| (TAU * k as f32 / len as f32).sin_cos()).collect();
        for start in (0..size).step_by(len) {
            for (k, (s, c)) in turns.iter().enumerate() {
                let (a, b) = (start + k, start + k + len / 2);
                let (r, i) = (re[b] * c + im[b] * s, im[b] * c - re[b] * s);
                (re[b], im[b]) = (re[a] - r, im[a] - i);
                re[a] += r;
                im[a] += i;
            }
        }
        len *= 2;
    }
    (0..size / 2).map(|k| re[k].hypot(im[k])).collect()
}

/// Toppens rigtige sted mellem punkterne.
fn fine(a: &[f32], k: usize) -> f64 {
    if k == 0 || k + 1 >= a.len() { return k as f64; }
    let (l, m, r) = (a[k - 1], a[k], a[k + 1]);
    k as f64 + (0.5 * (l - r) / (l - 2.0 * m + r).min(-1e-9)).clamp(-0.5, 0.5) as f64
}

/// Samples pr. svingning af grundtonen, og hvor utydelig den er (1 = støj).
pub fn pitch(s: &[f32]) -> (f64, f32) {
    let n = s.len().min(8192);
    let mean = s[..n].iter().sum::<f32>() / n as f32;
    let s: Vec<f32> = s[..n].iter().map(|v| v - mean).collect();
    let corr = |lag: usize| {
        let (mut a, mut b, mut c) = (0.0f32, 0.0f32, 0.0f32);
        for i in 0..n - lag { a += s[i] * s[i + lag]; b += s[i] * s[i]; c += s[i + lag] * s[i + lag]; }
        a / (b * c).sqrt().max(1e-9)
    };
    let v: Vec<f32> = (0..(n / 2).min(1200)).map(|l| if l < 4 { 1.0 } else { corr(l) }).collect();
    let from = v.iter().position(|&x| x < 0.3).unwrap_or(4).max(1);
    let best = v[from.min(v.len())..].iter().cloned().fold(0.0, f32::max);
    // Den korteste, der er næsten lige så god: ikke en oktav for dybt.
    let Some(lag) = (from..v.len().saturating_sub(1)).find(|&l| v[l] > 0.85 * best && v[l] >= v[l - 1] && v[l] >= v[l + 1]) else { return (64.0, 1.0) };
    let (a, b, c) = (v[lag - 1], v[lag], v[lag + 1]);
    let fine = lag as f64 + (0.5 * (a - c) / (a - 2.0 * b + c).min(-1e-6)).clamp(-0.5, 0.5) as f64;
    (fine, 1.0 - best)
}

/// Tonerne i en akkord (svingninger pr. sample), eller ingen, når samplet er
/// én tone. Selvkorrelationen finder kun tonernes fælles periode, som ligger
/// en til tre oktaver under det, man hører.
fn chord(s: &[f32], per: f64) -> Vec<f64> {
    let s = &s[..s.len().min(LONG)];
    let a = spectrum(s, SIZE);
    let near = (3 * SIZE / s.len()).max(3);
    let top = a[near..].iter().cloned().fold(0.0, f32::max);
    let peaks: Vec<(f64, f32)> = (near..a.len() - near)
        .filter(|&k| a[k] > 0.1 * top && a[k - near..=k + near].iter().all(|&v| v <= a[k]))
        .map(|k| (fine(&a, k) / SIZE as f64, a[k] / top)).collect();
    let all: f32 = peaks.iter().map(|p| p.1 * p.1).sum();
    let slack = 0.6 / s.len() as f64;
    let fits = |f: f64, base: f64| {
        let n = (f / base).round();
        n >= 1.0 && (f - n * base).abs() < slack + 0.008 * f
    };
    let one: f32 = peaks.iter().filter(|p| fits(p.0, 1.0 / per)).map(|p| p.1 * p.1).sum::<f32>() / all;
    let mut notes: Vec<f64> = vec![];
    for &(f, h) in &peaks {
        if h > 0.25 && !notes.iter().any(|&n| fits(f, n)) { notes.push(f); }
    }
    let more: f32 = peaks.iter().filter(|p| notes.iter().any(|&n| fits(p.0, n))).map(|p| p.1 * p.1).sum::<f32>() / all;
    let root = |n: f64| peaks.iter().filter(|p| (p.0 - n / per).abs() < slack + 0.01 / per).map(|p| p.1).fold(0.0, f32::max);
    let hollow = root(1.0) < 0.2 && root(2.0) < 0.2;
    // under omkring 120 Hz er det en stortromme, der falder, og ikke en akkord
    if !(2..=3).contains(&notes.len()) || notes[0] < 0.0073 || notes[notes.len() - 1] > 2.1 * notes[0] || more < 0.9 || !(hollow || more > one + 0.1) { return vec![]; }
    notes
}

/// Én tones frekvens, rettet efter spektret (`f`: selvkorrelationens bud, som
/// et skarpt anslag kan trække op mod en tone skævt, eller, når der er susen
/// med, en oktav ned).
fn tuned(s: &[f32], f: f64) -> f64 {
    let a = spectrum(s, SIZE);
    // den kraftigste top inden for 7 % af `at`
    let peak = |at: f64| {
        let k = |f: f64| ((f * SIZE as f64) as usize).clamp(1, a.len() - 1);
        (k(at * 0.93)..=k(at * 1.07)).max_by(|&x, &y| a[x].total_cmp(&a[y])).map(|k| (fine(&a, k) / SIZE as f64, a[k])).unwrap()
    };
    let top = a[1..].iter().cloned().fold(0.0, f32::max);
    let (one, two) = (peak(f), peak(2.0 * f));
    if one.1 > 0.9 * top { return if (one.0 / f - 1.0).abs() > 0.01 { one.0 } else { f }; }
    if two.1 > 0.9 * top && one.1 < 0.05 * top && peak(3.0 * f).1 < 0.15 * top { return two.0; }
    f
}

/// Den af SID'ens bølgeformer, der ligner én svingning mest.
fn shape(s: &[f32], per: f64) -> Wave {
    let amp = |h: f64| {
        let n = ((per * 8.0) as usize).min(s.len());
        let (mut re, mut im) = (0.0, 0.0);
        for (i, &v) in s[..n].iter().enumerate() {
            let a = std::f64::consts::TAU * h * i as f64 / per;
            re += v as f64 * a.cos();
            im += v as f64 * a.sin();
        }
        re.hypot(im)
    };
    let one = amp(1.0).max(1e-9);
    let (two, three) = (amp(2.0) / one, amp(3.0) / one);
    if two + three < 0.3 { Wave::Tri } else if two > 0.35 && three > 0.2 { Wave::Saw } else if two > 0.35 { Wave::Pulse(4) } else { Wave::Pulse(8) }
}

/// En bølgeforms styrke (rms) ved fuld kurve: en firkant er kraftigere.
pub fn power(w: Wave) -> f32 {
    match w {
        Wave::Pulse(n) => { let d = n as f32 / 16.0; 2.0 * (d * (1.0 - d)).sqrt() }
        _ => 0.577,
    }
}

pub struct Instrument {
    /// Tonerne i svingninger pr. sample; tom = slagtøj.
    pub notes: Vec<f64>,
    pub wave: Wave,
    pub unclear: f32,
    data: Vec<f32>,
    from: usize,
}

impl Instrument {
    pub fn new(data: Vec<f32>, from: usize) -> Instrument {
        // den del, der gentages, hvis den kan rumme en tone; ellers det hele
        let round = data.len() - from;
        let body = if round > 64 { data[from..].repeat(8192 / round + 1) } else { data.clone() };
        let (per, unclear) = pitch(&body);
        // en akkord ses på hele samplet: gentagelsens sømme giver falske toner
        let mut notes = if (0.0..0.6).contains(&unclear) { chord(&data, pitch(&data).0) } else { vec![] };
        let mut wave = notes.first().map_or(Wave::Noise, |f| shape(&body, 1.0 / f));
        if notes.is_empty() && unclear < 0.33 && per * 5.0 < data.len() as f64 {
            let f = tuned(&body, 1.0 / per);
            wave = shape(&body, if f * per > 1.5 { 1.0 / f } else { per });
            notes = vec![f];
        }
        Instrument { notes, wave, unclear, data, from }
    }

    /// `len` samples, som de spilles fra `at` efter anslaget.
    fn piece(&self, at: usize, len: usize) -> Vec<f32> {
        let (end, round) = (self.data.len(), self.data.len() - self.from);
        (at..at + len).map_while(|i| if i < end { Some(self.data[i]) } else if round > 0 { Some(self.data[self.from + (i - self.from) % round]) } else { None }).collect()
    }

    /// Styrken (rms) her.
    pub fn level(&self, at: usize, rate: f64) -> f32 {
        // mindst én hel svingning: ellers flimrer de dybe toner
        let one = self.notes.first().map_or(0.0, |f| 1.0 / f);
        let len = (rate / 50.0).max(one) as usize + 1;
        let p = self.piece(at, len);
        (p.iter().map(|v| v * v).sum::<f32>() / p.len().max(len / 2) as f32).sqrt()
    }

    /// Tonehøjde og bølgeform i det `picture`te billede efter anslaget.
    pub fn tone(&self, at: usize, rate: f64, picture: usize) -> (f64, Wave) {
        if !self.notes.is_empty() {
            let mut hz = rate * self.notes[picture % self.notes.len()];
            while hz > HIGHEST { hz /= 2.0; }
            return (hz, self.wave);
        }
        let p = self.piece(at, ((rate * 0.05) as usize).clamp(256, 1024));
        if p.len() < 32 { return ((rate / 16.0).min(3900.0), Wave::Noise); }
        const N: usize = 4096;
        let a = spectrum(&p, N);
        let hz = |k: f64| k / N as f64 * rate;
        let all: f32 = a.iter().map(|v| v * v).sum::<f32>().max(1e-12);
        let low = ((250.0 / rate * N as f64) as usize).clamp(4, a.len());
        if a[..low].iter().map(|v| v * v).sum::<f32>() > 0.5 * all {
            // et dunk: tonen, som den falder
            let k = (1..low).max_by(|&x, &y| a[x].total_cmp(&a[y])).unwrap();
            return (hz(fine(&a, k)).max(45.0), Wave::Tri);
        }
        let (per, unclear) = pitch(&p);
        if unclear < 0.35 && rate / per > 60.0 { return ((rate / per).min(3900.0), Wave::Tri); }
        // hvid støj ved R samples/s har tyngdepunkt R/4, og SID'en trækker 16 tal pr. svingning
        let middle = a.iter().enumerate().map(|(k, v)| hz(k as f64) * *v as f64).sum::<f64>() / a.iter().sum::<f32>().max(1e-9) as f64;
        ((middle / 4.0).clamp(60.0, 3900.0), Wave::Noise)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Toner (svingninger pr. sample, styrke), der klinger ud over `fade` samples.
    fn sound(len: usize, fade: f32, tones: &[(f32, f32)]) -> Vec<f32> {
        (0..len).map(|i| tones.iter().map(|(f, a)| a * (TAU * f * i as f32).sin()).sum::<f32>() * (-(i as f32) / fade).exp()).collect()
    }

    #[test]
    fn a_sharp_attack_does_not_move_the_tone() {
        let mut s = sound(2562, 1500.0, &[(0.0246, 0.4)]);
        for (s, a) in s.iter_mut().zip(sound(300, 100.0, &[(0.0553, 0.6), (0.0797, 0.6)])) { *s += a; }
        let v = Instrument::new(s, 2562);
        assert!(v.notes.len() == 1 && (v.notes[0] / 0.0246 - 1.0).abs() < 0.01, "{:?}", v.notes);
    }

    #[test]
    fn a_chord_is_its_notes_and_a_kick_is_none() {
        let v = Instrument::new(sound(6000, 9000.0, &[(0.0159, 0.3), (0.0212, 0.3), (0.0267, 0.3)]), 6000);
        assert_eq!(v.notes.len(), 3, "{:?}", v.notes);
        let mut turn = 0.0;
        let kick: Vec<f32> = (0..4000).map(|i| { turn += 0.0045 + 0.004 * (-i as f32 / 600.0).exp(); (TAU * turn).sin() * (-i as f32 / 900.0).exp() }).collect();
        let v = Instrument::new(kick, 4000);
        assert!(v.notes.len() < 2, "{:?}", v.notes);
    }
}
