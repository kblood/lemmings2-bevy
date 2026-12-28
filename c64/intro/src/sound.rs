//! Paulas fire kanaler omsat til SID'ens tre stemmer, et saet registerskrivninger pr. 1/50 s.
//! Introen har ingen noder, kun samples; tonehoejde og styrke maales i det stykke, der spiller.

use crate::amiga::Sound;
use std::sync::Arc;

const PAULA: f32 = 3_546_895.0;
const SID_STEP: f32 = 16_777_216.0 / 985_248.0;

#[derive(Default, Clone)]
struct Channel {
    data: Arc<Vec<i8>>,
    pos: f32,
    period: u16,
    volume: u16,
    looped: bool,
    on: bool,
    new: bool,
}

#[derive(Default, Clone, Copy)]
struct Tone {
    amp: f32,
    freq: u16,
    wave: u8,
    new: bool,
}

/// Grundtone ved selvkorrelation; uden tydelig tone stoej efter antal nulgennemgange.
fn analyse(w: &[i8], rate: f32) -> (f32, u8) {
    let x: Vec<f32> = w.iter().map(|&v| v as f32).collect();
    let crossings = x.windows(2).filter(|p| (p[0] < 0.0) != (p[1] < 0.0)).count();
    let zero = crossings as f32 * rate / (2.0 * x.len().max(1) as f32);
    let max_lag = 512.min(x.len() / 2);
    let mut score = vec![0f32; max_lag];
    for lag in 4..max_lag {
        let (mut ab, mut aa, mut bb) = (0f32, 1e-6f32, 1e-6f32);
        for i in 0..x.len() - lag {
            ab += x[i] * x[i + lag];
            aa += x[i] * x[i];
            bb += x[i + lag] * x[i + lag];
        }
        score[lag] = ab / (aa * bb).sqrt();
    }
    // foerste top efter at kurven har vaeret nede
    let start = (4..max_lag).find(|&l| score[l] < 0.2).unwrap_or(max_lag);
    let best = (start..max_lag).map(|l| score[l]).fold(0f32, f32::max);
    if best < 0.45 {
        return ((zero * 4.0).min(3900.0), 0x80);
    }
    let lag = (start..max_lag - 1)
        .find(|&l| score[l] > best * 0.9 && score[l] >= score[l - 1] && score[l] >= score[l + 1])
        .unwrap_or(start);
    (rate / lag as f32, 0x20)
}

/// Pr. ramme: (register, vaerdi) i den raekkefoelge, de skrives.
pub fn render(sounds: &[Sound], frames: u32) -> Vec<Vec<(u8, u8)>> {
    let mut ch: [Channel; 4] = Default::default();
    let mut tones = Vec::with_capacity(frames as usize);
    let mut next = 0;
    for frame in 0..frames {
        while next < sounds.len() && sounds[next].frame <= frame {
            let s = &sounds[next];
            let c = &mut ch[s.ch as usize & 3];
            if s.words > 0 {
                *c = Channel { data: s.data.clone(), pos: 0.0, period: s.period, volume: s.volume, looped: s.looped, on: true, new: true };
            } else if s.period == 0 && s.volume == 0 {
                c.on = false;
            } else {
                c.period = s.period;
                c.volume = s.volume;
            }
            next += 1;
        }
        let mut t = [Tone::default(); 4];
        for (c, t) in ch.iter_mut().zip(&mut t) {
            if !c.on || c.period < 100 || c.data.len() < 16 {
                continue;
            }
            let rate = PAULA / c.period as f32;
            if c.looped {
                c.pos %= c.data.len() as f32;
            } else if c.pos >= c.data.len() as f32 {
                c.on = false;
                continue;
            }
            let from = (c.pos as usize).min(c.data.len().saturating_sub(1024));
            let window = &c.data[from..(from + 1024).min(c.data.len())];
            let now = &c.data[c.pos as usize..(c.pos as usize + (rate / 50.0) as usize + 1).min(c.data.len())];
            let rms = (now.iter().map(|&v| (v as f32).powi(2)).sum::<f32>() / now.len().max(1) as f32).sqrt();
            let (freq, wave) = analyse(window, rate);
            *t = Tone { amp: rms / 128.0 * c.volume.min(64) as f32 / 64.0, freq: (freq * SID_STEP).min(65535.0) as u16, wave, new: c.new };
            c.new = false;
            c.pos += rate / 50.0;
        }
        tones.push(t);
    }
    // styrken i forhold til det kraftigste, der forekommer
    let peak = tones.iter().flatten().map(|t| t.amp).fold(1e-6f32, f32::max);
    let level = |amp: f32| ((amp / peak).powf(0.6) * 15.0).round() as u8;

    let mut voices = [usize::MAX; 3];
    let mut out: Vec<Vec<(u8, u8)>> = vec![Vec::new(); frames as usize];
    let mut last = [0u8; 25];
    let mut known = [false; 25];
    let mut sustain = [0u8; 3];
    for (n, t) in tones.iter().enumerate() {
        let mut order: Vec<usize> = (0..4).filter(|&c| level(t[c].amp) > 0).collect();
        order.sort_by(|&a, &b| t[b].amp.total_cmp(&t[a].amp));
        order.truncate(3);
        for v in &mut voices {
            if !order.contains(v) {
                *v = usize::MAX;
            }
        }
        for &c in &order {
            if !voices.contains(&c) {
                if let Some(v) = voices.iter_mut().find(|v| **v == usize::MAX) {
                    *v = c;
                }
            }
        }
        let mut writes: Vec<(u8, u8)> = Vec::new();
        let mut put = |writes: &mut Vec<(u8, u8)>, reg: usize, val: u8| {
            if !known[reg] || last[reg] != val {
                writes.push((reg as u8, val));
                last[reg] = val;
                known[reg] = true;
            }
        };
        put(&mut writes, 24, 15);
        for v in 0..3 {
            let base = v * 7;
            let c = voices[v];
            if c == usize::MAX {
                if sustain[v] != 0 {
                    put(&mut writes, base + 4, 0x20);
                    sustain[v] = 0;
                }
                continue;
            }
            let tone = t[c];
            let l = level(tone.amp);
            // sustain kan kun saenkes, saa en ny eller kraftigere tone slaas an igen
            if tone.new || l > sustain[v] {
                put(&mut writes, base + 4, 0);
            }
            sustain[v] = l;
            put(&mut writes, base, tone.freq as u8);
            put(&mut writes, base + 1, (tone.freq >> 8) as u8);
            put(&mut writes, base + 3, 8);
            put(&mut writes, base + 5, 0);
            put(&mut writes, base + 6, l << 4 | 6);
            put(&mut writes, base + 4, tone.wave | 1);
        }
        out[n] = writes;
    }
    out
}
