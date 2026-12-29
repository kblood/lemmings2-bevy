//! Spillets lydeffekter (optagelser) omsat til en enkelt SID-stemme, 50 billeder i sekundet.
//!   cargo run --release -- effekter [mappe]     maalene pr. effekt; mappe: original og SID som wav
//! `area` er det, der ligger bagest i `music.bin` (REU $98000) og spilles af irq.s. Se ../MUSIK.md.
use l2_data::{program::Program, sfx::{self, Effect}, source::Source};
use retro_c64_sound::{curve::{Curve, Tick, Wave, registers}, heard::{RATE, difference, hear, spectrum}, sid::{self, Regs}};

/// Hvert nummer har en plads: 128 billeder a 4 byte, det sidste med kontrol 0.
pub const SLOT: usize = 512;
const EFFECTS: usize = 64;
const FRAME: f64 = RATE as f64 / sid::TICKS;
/// Styrken (RMS) af et billede, der faar stemmen helt op.
const LOUD: f32 = 0.4;

/// Effekten ved `RATE`, som Paula spiller den (hvert trin holdes).
fn sound(e: &Effect) -> Vec<f32> {
    let step = e.rate as f64 / RATE as f64;
    let n = (e.samples.len() as f64 / step) as usize;
    let part = |i: usize| {
        let a = (i as f64 * step) as usize;
        let b = ((((i + 1) as f64) * step).ceil() as usize).clamp(a + 1, e.samples.len().max(a + 1));
        e.samples[a..b].iter().map(|&v| v as f32 / 128.0).sum::<f32>() / (b - a) as f32
    };
    (0..n).map(part).collect()
}

fn rms(s: &[f32]) -> f32 {
    let mean = s.iter().sum::<f32>() / s.len().max(1) as f32;
    (s.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / s.len().max(1) as f32).sqrt()
}

fn window(s: &[f32], middle: f64, long: usize) -> &[f32] {
    let a = (middle as usize).saturating_sub(long / 2).min(s.len());
    &s[a..(a + long).min(s.len())]
}

/// Styrken pr. billede.
fn levels(s: &[f32], count: usize) -> Vec<f32> {
    (0..count).map(|t| rms(window(s, (t as f64 + 0.5) * FRAME, FRAME as usize))).collect()
}

/// Tonen midt i et vindue i Hz, og hvor tydelig den er (0-1).
fn pitch(s: &[f32], middle: f64) -> (f32, f32) {
    let w = window(s, middle, 1100);
    let mean = w.iter().sum::<f32>() / w.len().max(1) as f32;
    let w: Vec<f32> = w.iter().map(|v| v - mean).collect();
    let most = (w.len() * 2 / 3).min(400);
    if most < 24 || rms(&w) < 0.004 {
        return (0.0, 0.0);
    }
    let fit = |lag: usize| {
        let (mut a, mut b, mut c) = (0.0f32, 0.0f32, 0.0f32);
        for i in 0..w.len() - lag {
            (a, b, c) = (a + w[i] * w[i + lag], b + w[i] * w[i], c + w[i + lag] * w[i + lag]);
        }
        a / (b * c).sqrt().max(1e-9)
    };
    let v: Vec<f32> = (0..most).map(|l| if l < 3 { 1.0 } else { fit(l) }).collect();
    let Some(from) = v.iter().position(|&x| x < 0.4) else { return (0.0, 0.0) };
    let best = v[from..].iter().cloned().fold(0.0, f32::max);
    // den korteste, der er naesten lige saa god: ikke en oktav for dybt
    let Some(l) = (from.max(1)..most - 1).find(|&l| v[l] > 0.88 * best && v[l] >= v[l - 1] && v[l] >= v[l + 1]) else { return (0.0, 0.0) };
    let (a, b, c) = (v[l - 1], v[l], v[l + 1]);
    let fine = l as f32 + (0.5 * (a - c) / (a - 2.0 * b + c).min(-1e-6)).clamp(-0.5, 0.5);
    (RATE as f32 / fine, best)
}

/// Midten af det, der hoeres, i Hz: bestemmer stoejens lyshed.
fn centre(s: &[f32], middle: f64) -> f32 {
    let p = spectrum(s, middle as isize);
    let df = RATE as f32 / 4096.0;
    let (sum, all) = p.iter().enumerate().skip(10).fold((0.0, 1e-12), |(s, a), (k, p)| (s + k as f32 * df * p, a + p));
    sum / all
}

/// Kurver fra optagelsens egen tone og styrke, en pr. boelgeform.
fn followed(s: &[f32], count: usize) -> Vec<(String, Curve)> {
    let level = levels(s, count);
    let mut tones: Vec<(f32, f32)> = (0..count).map(|t| pitch(s, (t as f64 + 0.5) * FRAME)).collect();
    // et enkelt billede en oktav ved siden af sine naboer er et fejlgaet
    for t in 1..count.saturating_sub(1) {
        let (a, b, c) = (tones[t - 1], tones[t], tones[t + 1]);
        let far = |x: f32, y: f32| x <= 0.0 || y <= 0.0 || (x / y).log2().abs() > 0.4;
        if a.1 > 0.6 && c.1 > 0.6 && !far(a.0, c.0) && far(a.0, b.0) {
            tones[t].0 = (a.0 * c.0).sqrt();
        }
    }
    let mut out = vec![];
    for (name, wave, power) in [("trekant", Wave::Tri, 0.577), ("savtak", Wave::Saw, 0.577), ("puls 8", Wave::Pulse(8), 1.0), ("puls 4", Wave::Pulse(4), 0.87), ("puls 2", Wave::Pulse(2), 0.66)] {
        for limit in [0.3, 0.55, 0.8] {
            let curve = (0..count).map(|t| {
                let (hz, clear) = tones[t];
                if clear > limit && hz > 0.0 {
                    let mut hz = hz;
                    while hz > 3900.0 { hz /= 2.0 }
                    Tick { hz, level: (level[t] / LOUD * 0.577 / power).min(1.0), wave }
                } else {
                    Tick { hz: (centre(s, (t as f64 + 0.5) * FRAME) / 5.0).clamp(60.0, 3900.0), level: (level[t] / LOUD).min(1.0), wave: Wave::Noise }
                }
            }).collect();
            out.push((format!("{name}/{limit}"), curve));
        }
    }
    let noise = (0..count).map(|t| Tick { hz: (centre(s, (t as f64 + 0.5) * FRAME) / 5.0).clamp(60.0, 3900.0), level: (level[t] / LOUD).min(1.0), wave: Wave::Noise }).collect();
    out.push(("stoej".into(), noise));
    out
}

pub struct Made {
    pub way: String,
    pub regs: Vec<Regs>,
    pub apart: f32,
    /// Det, der vaelges efter: afstanden, og et tillaeg for de billeder, hvor tonen er forkert
    /// (analysen tager ellers gerne en overtone for tonen).
    score: f32,
    pub original: Vec<f32>,
}

impl Made {
    pub fn listen(&self) -> Vec<f32> {
        sid::play([&[], &[], &self.regs], RATE)
    }
}

fn make(e: &Effect) -> Made {
    let s = sound(e);
    let count = ((s.len() as f64 / FRAME).ceil() as usize).min(SLOT / 4 - 3);
    let mut ways = followed(&s, count);
    let loud = (levels(&s, count).into_iter().fold(0.0, f32::max) / LOUD).min(1.0);
    if let Some(mut c) = hear(&s, 1).into_iter().next() {
        let top = c.iter().fold(1e-6f32, |m, t| m.max(t.level));
        for t in &mut c {
            t.level *= loud / top;
            // irq.s har kun plads til fire bit bredde, og de lige er nok
            if let Wave::Pulse(w) = &mut t.wave { *w &= 14 }
        }
        c.truncate(count);
        ways.push(("analyse".into(), c));
    }
    ways.into_iter().map(|(way, mut c)| {
        c.extend([Tick { level: 0.0, ..c[c.len() - 1] }; 2]);
        let regs = registers(&c);
        let heard = sid::play([&[], &[], &regs], RATE);
        let apart = difference(&s, &heard);
        let m = matches(&s, &heard);
        let wrong = if m.tones >= 5 { m.far as f32 / m.tones as f32 } else { 0.0 };
        Made { way, regs, apart, score: apart + 6.0 * wrong, original: s.clone() }
    }).min_by(|a, b| a.score.total_cmp(&b.score)).unwrap()
}

fn all(src: &impl Source) -> Vec<Option<Made>> {
    let effects = sfx::load(src, &Program::load(src).unwrap()).unwrap();
    assert!(effects.len() <= EFFECTS);
    let mut out: Vec<Option<Made>> = (0..EFFECTS).map(|_| None).collect();
    // fire ad gangen
    for (row, at) in out.chunks_mut(4).zip((0..).step_by(4)) {
        std::thread::scope(|t| for (o, e) in row.iter_mut().zip(effects.iter().skip(at)) {
            if !e.samples.is_empty() {
                t.spawn(move || *o = Some(make(e)));
            }
        });
    }
    out
}

/// Et billede: tonen lo/hi, kontrol med bredden i bit 1-3 (halv), AD/SR som i musikken.
fn packed(r: &Regs) -> [u8; 4] {
    let width = if r.ctrl & 0x40 != 0 { r.width & 14 } else { 0 };
    [r.freq as u8, (r.freq >> 8) as u8, r.ctrl & 0xf1 | width, r.rate]
}

pub fn area(src: &impl Source) -> Vec<u8> {
    let mut out = vec![0; EFFECTS * SLOT];
    for (m, slot) in all(src).iter().zip(out.chunks_mut(SLOT)) {
        for (r, to) in m.iter().flat_map(|m| &m.regs).zip(slot[..SLOT - 4].chunks_mut(4)) {
            to.copy_from_slice(&packed(r));
        }
    }
    out
}

/// Hvor godt to lyde passer: afvigelsen i toner i halvtoner (midterste, og hvor mange billeder der
/// er mere end tre fra) dér, hvor begge har en tydelig tone; styrkens forloeb (sammenhaeng, 1 = ens);
/// laengderne i sekunder, til styrken er 5 % af toppen.
pub struct Match { pub tones: usize, pub off: f32, pub far: usize, pub shape: f32, pub long: (f32, f32) }

pub fn matches(a: &[f32], b: &[f32]) -> Match {
    let count = (a.len().max(b.len()) as f64 / FRAME) as usize;
    let mut off = vec![];
    for t in 0..count {
        let m = (t as f64 + 0.5) * FRAME;
        let (x, y) = (pitch(a, m), pitch(b, m));
        if x.1 > 0.75 && y.1 > 0.75 {
            off.push((y.0 / x.0).log2() * 12.0);
        }
    }
    let far = off.iter().filter(|o| o.abs() > 3.0).count();
    let mut by = off.clone();
    by.sort_by(f32::total_cmp);
    let (la, lb) = (levels(a, count), levels(b, count));
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
    let (ma, mb) = (mean(&la), mean(&lb));
    let (mut ab, mut aa, mut bb) = (0.0, 1e-9, 1e-9);
    for (x, y) in la.iter().zip(&lb) {
        (ab, aa, bb) = (ab + (x - ma) * (y - mb), aa + (x - ma).powi(2), bb + (y - mb).powi(2));
    }
    let long = |v: &[f32]| {
        let top = v.iter().cloned().fold(0.0, f32::max);
        v.iter().rposition(|x| *x > top * 0.05).map_or(0.0, |p| (p + 1) as f32 * 0.02)
    };
    Match { tones: off.len(), off: by.get(by.len() / 2).copied().unwrap_or(0.0), far, shape: ab / f32::sqrt(aa * bb), long: (long(&la), long(&lb)) }
}

pub fn report(src: &impl Source, out: Option<&str>) {
    for (n, m) in all(src).iter().enumerate() {
        let Some(m) = m else { continue };
        let heard = m.listen();
        let r = matches(&m.original, &heard);
        println!("{n:#04x} {:14} afstand {:4.1}  toner {:3} afvig {:5.1} langt fra {:2}  styrke {:5.2}  laengde {:.2}/{:.2} s", m.way, m.apart, r.tones, r.off, r.far, r.shape, r.long.0, r.long.1);
        if let Some(d) = out {
            std::fs::create_dir_all(d).unwrap();
            crate::wav(&format!("{d}/{n:02x}-original.wav"), &m.original);
            crate::wav(&format!("{d}/{n:02x}-sid.wav"), &heard);
        }
    }
}

/// En optagelse fra VICE (rene 16-bit tal, 44100 i sekundet) af test/lyd.c: 16 effekter pr. fil med
/// 110 PAL-billeder imellem. Den foerste hoerbare lyd er filens foerste; hver effekt laegges til rette inden for 60 ms. Skriver det samme som `report`.
pub fn recorded(src: &impl Source, paths: Vec<String>) {
    let effects = sfx::load(src, &Program::load(src).unwrap()).unwrap();
    let bad: usize = paths.iter().zip((1..).step_by(16)).map(|(p, first)| part(p, &effects, first)).sum();
    println!("{bad} afviger");
}

fn part(path: &str, effects: &[Effect], number: usize) -> usize {
    let d = std::fs::read(path).expect("optagelsen");
    let rate = 44_100.0;
    let raw: Vec<f32> = d.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
    let step = rate / RATE as f64;
    let mut all: Vec<f32> = (0..(raw.len() as f64 / step) as usize)
        .map(|i| { let (a, b) = ((i as f64 * step) as usize, (((i + 1) as f64 * step).ceil() as usize).min(raw.len())); raw[a..b].iter().sum::<f32>() / (b - a) as f32 })
        .collect();
    // uden det jaevne, chippen selv laegger paa
    let mut rest = all[0];
    for v in &mut all { rest += (*v - rest) * (62.8 / RATE as f32); *v -= rest }
    let top = all.iter().skip(RATE as usize).fold(0.0f32, |m, v| m.max(v.abs()));
    let first = RATE as usize + all.iter().skip(RATE as usize).position(|v| v.abs() > top * 0.05).expect("ingen lyd");
    let mut bad = 0;
    for (n, e) in effects.iter().enumerate().skip(number).take(16) {
        let at = first + ((n - number) as f64 * 110.0 * FRAME) as usize;
        let long = (2.1 * RATE as f64) as usize;
        if at + long > all.len() { break }
        let piece = &all[at..at + long];
        if e.samples.is_empty() {
            let loud = rms(piece);
            if loud > top * 0.02 { bad += 1; println!("{n:#04x} skulle vaere tavs, styrke {loud:.3}") }
            continue;
        }
        let mut original = sound(e);
        original.resize(long, 0.0);
        let r = (0..5).map(|k| { let a = (at + k * RATE as usize / 80).saturating_sub(RATE as usize / 40); matches(&original, &all[a..a + long]) })
            .max_by(|a, b| a.shape.total_cmp(&b.shape)).unwrap();
        let wrong = r.shape < 0.6 || (r.long.0 - r.long.1).abs() > 0.15 || r.tones >= 5 && (r.off.abs() > 1.0 || r.far * 3 > r.tones);
        bad += wrong as usize;
        println!("{n:#04x} toner {:3} afvig {:5.1} langt fra {:2}  styrke {:5.2}  laengde {:.2}/{:.2} s{}", r.tones, r.off, r.far, r.shape, r.long.0, r.long.1, if wrong { "  <<<" } else { "" });
    }
    bad
}
