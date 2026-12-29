//! Maaler musikkens omsaetning:
//!   cargo run --release -- maal [melodi ...]
//! Instrumenternes grundtone efter to metoder (den, der bruges, og YIN), hvor meget af tiden de
//! hoeres, og for hver stemme, om den hoeres, naar den skal, og er tavs, naar den skal.
use crate::{PICTURE, instruments, written};
use l2_data::{STYLES, mmd::{Module, Player}, source::Source};
use retro_c64_sound::{curve::{Wave, registers}, heard::RATE, sid::{Envelope, FRAME}};
use std::sync::Arc;

/// Samples pr. svingning efter YIN (den foerste dybe dal), eller 0.
pub fn yin(s: &[f32]) -> f64 {
    let n = s.len().min(4096);
    let most = (n / 2).min(1200);
    let d: Vec<f64> = (0..most).map(|l| (0..n - most).map(|i| ((s[i] - s[i + l]) as f64).powi(2)).sum()).collect();
    let mut sum = 0.0;
    let v: Vec<f64> = d.iter().enumerate().map(|(l, x)| { sum += x; if l == 0 { 1.0 } else { x * l as f64 / sum.max(1e-9) } }).collect();
    let low = v.iter().skip(4).cloned().fold(1.0, f64::min);
    let limit = (low + 0.1).max(0.15);
    (4..most.saturating_sub(1)).find(|&l| v[l] < limit && v[l] <= v[l + 1]).unwrap_or(0) as f64
}

/// Afstanden i halvtoner mellem to perioder.
pub fn apart(a: f64, b: f64) -> f64 {
    if a > 0.0 && b > 0.0 { (a / b).log2() * 12.0 } else { 99.0 }
}

pub fn report(src: &impl Source, names: Vec<String>) {
    let names = if names.is_empty() {
        ["Maintune".to_string(), "endtune".into()].into_iter().chain(STYLES.iter().map(|s| format!("{s}/tune"))).collect()
    } else { names };
    for name in names {
        let m = Arc::new(Module::parse(&src.load(&name).unwrap()).unwrap());
        // hvor laenge hvert instrument spilles, efter styrke
        let mut p = Player::new(m.clone(), RATE);
        let (mut t, mut used) = (0.0, vec![0.0f64; m.instruments()]);
        while p.loops == 0 && t < 120.0 {
            let (d, ch) = p.step();
            for (n, _, vol, _) in ch.iter().flatten() { used[*n] += d * *vol as f64 / 64.0 }
            t += d;
        }
        println!("{name}: {t:.0} s");
        let all: f64 = used.iter().sum();
        for (i, v) in instruments(&m).iter().enumerate() {
            let Some(v) = v else { continue };
            if used[i] < all * 0.002 { continue }
            let (data, from) = m.sample(i).unwrap();
            let body = if data.len() - from > 64 { data[from..].repeat(8192 / (data.len() - from) + 1) } else { data.clone() };
            // en akkord eller et slag har ingen enkelt periode
            let (per, two) = (if v.notes.len() == 1 { 1.0 / v.notes[0] } else { 0.0 }, yin(&body));
            let off = apart(per, two);
            println!("  instrument {i:2} {:4.1} %  {:5} punkter, loekke {:5}  {} toner, periode {per:7.2} / {two:5.0} ({off:5.1} halvtoner)  {}{:?}",
                used[i] / all * 100.0, data.len(), data.len() - from, v.notes.len(), if v.notes.len() != 1 || off.abs() < 1.0 { "" } else { "<<< " }, v.wave);
        }
        for (i, c) in written(&m, &instruments(&m), (t / PICTURE) as usize).0.iter().enumerate() {
            let regs = registers(c);
            let mut e = Envelope::default();
            let (mut wanted, mut silent, mut hangs, mut run, mut longest) = (0, 0, 0, 0, 0);
            for (r, t) in regs.iter().zip(c) {
                e.gate(r.ctrl & 1 != 0);
                e.run(FRAME, (r.rate >> 4, r.rate & 15));
                let have = e.level as f32 / 255.0;
                if t.level > 0.05 { wanted += 1; if have < t.level * 0.2 { silent += 1 } }
                if t.level < 0.005 && have > 0.05 { hangs += 1; run += 1 } else { run = 0 }
                longest = longest.max(run);
            }
            let noise = c.iter().filter(|t| t.level > 0.05 && t.wave == Wave::Noise).count();
            println!("  stemme {i}: skal hoeres {wanted} af {} billeder ({noise} stoej), tavs {silent}, haenger {hangs} (laengst {longest})", c.len());
        }
    }
}
