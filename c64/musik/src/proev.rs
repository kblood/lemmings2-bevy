//! Prøver de færdige filer mod modulerne: er noderne med, i den rigtige
//! oktav, og ligner lydens toner originalens? Se MUSIK.md.
use super::*;
use crate::instr::spectrum;

/// En melodi i filerne: registrene pr. billede og billedet, den gentager fra.
struct Tune { regs: [Vec<Regs>; 3], back: usize }

fn read(slot: &[u8]) -> Tune {
    assert_eq!(&slot[..4], b"L2TU");
    let word = |i: usize| u16::from_le_bytes([slot[i], slot[i + 1]]) as usize;
    let regs = std::array::from_fn(|v| slot[16..16 + word(4) * 16].chunks(16).map(|f| {
        let r = &f[v * 5..v * 5 + 5];
        Regs { freq: u16::from_le_bytes([r[0], r[1]]), width: r[2], ctrl: r[3], rate: r[4] }
    }).collect());
    Tune { regs, back: word(6) }
}

/// Lydens toner omkring hvert tiende billede: `octaves` = 1 lægger alle
/// oktaver sammen. Bånd på en halvtone fra 55 Hz.
fn tones(s: &[f32]) -> Vec<Vec<f32>> {
    let step = (PICTURE * 10.0 * RATE as f64) as usize;
    (0..s.len() / step).map(|i| {
        let a = i * step;
        let p = &s[a..(a + 4096).min(s.len())];
        let mut out = vec![0f32; 60];
        for (k, v) in spectrum(p, 4096).iter().enumerate() {
            let b = 12.0 * (k as f32 * RATE as f32 / 4096.0 / 55.0).log2() + 0.5;
            if b >= 0.0 && b < 60.0 { out[b as usize] += v; }
        }
        out
    }).collect()
}

fn alike(a: &[Vec<f32>], b: &[Vec<f32>], fold: bool) -> f32 {
    let f = |v: &Vec<f32>| if fold { (0..12).map(|n| v.iter().skip(n).step_by(12).sum()).collect::<Vec<f32>>() } else { v.clone() };
    let (mut sum, mut weight) = (0.0, 0.0);
    for (a, b) in a.iter().zip(b) {
        let (a, b) = (f(a), f(b));
        // omkring midten: ellers ligner alt hinanden
        let mid = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        let (ma, mb) = (mid(&a), mid(&b));
        let dot = |x: &[f32], mx: f32, y: &[f32], my: f32| x.iter().zip(y).map(|(p, q)| (p - mx) * (q - my)).sum::<f32>();
        let w = a.iter().sum::<f32>();
        sum += w * dot(&a, ma, &b, mb) / (dot(&a, ma, &a, ma) * dot(&b, mb, &b, mb)).sqrt().max(1e-9);
        weight += w;
    }
    sum / weight.max(1e-9)
}

pub fn all(src: &(impl Source + Sync), folder: &str) {
    let file = |n: &str| std::fs::read(format!("{folder}/{n}")).unwrap();
    let (music, tunes) = (file("music.bin"), file("tunes.bin"));
    let mut work: Vec<(String, &[u8])> = vec![("Maintune".into(), &music[..]), ("endtune".into(), &music[0x20000..])];
    for (i, s) in STYLES.iter().enumerate() { work.push((format!("{s}/tune"), &tunes[i / 3 * BANK + SLOTS[i % 3].0..])); }
    println!("melodi          noder  med  delvis  væk  forkert | toner  +oktav | efter springet");
    let work = std::sync::Mutex::new(work.into_iter().enumerate().collect::<Vec<_>>());
    let done = std::sync::Mutex::new(std::collections::BTreeMap::new());
    std::thread::scope(|s| for _ in 0..4 {
        s.spawn(|| loop {
            let Some((i, (name, slot))) = work.lock().unwrap().pop() else { return };
            let text = one(src, &name, &read(slot));
            done.lock().unwrap().insert(i, text);
        });
    });
    for text in done.into_inner().unwrap().values() { print!("{text}"); }
}

fn one(src: &impl Source, name: &str, t: &Tune) -> String {
    use std::fmt::Write;
    let m = Arc::new(Module::parse(&src.load(name).unwrap()).unwrap());
    let ins = instruments(&m);
    let n = t.regs[0].len();
    let (_, log) = written(&m, &ins, n);
    // kurverne, som SID'en laver dem af registrene
    let mut env = [Envelope::default(); 3];
    let level: Vec<[u8; 3]> = (0..n).map(|f| std::array::from_fn(|v| follow(&mut env[v], t.regs[v][f]))).collect();
    // en node: fra et anslag til det næste på samme kanal
    let (mut total, mut full, mut part, mut gone, mut wrong) = (0, 0, 0, 0, 0);
    let mut lost = std::collections::BTreeMap::<usize, (u32, u32)>::new();
    for c in 0..4 {
        let mut f = 0;
        while f < n {
            let Some(s) = log[f][c] else { f += 1; continue };
            let mut to = f + 1;
            while to < n && log[to][c].is_some_and(|x| x.age > log[to - 1][c].map_or(0.0, |y| y.age)) { to += 1; }
            let (mut have, mut octave, mut all) = (0, 0, 0);
            for g in f..to.min(f + 25) {
                let x = log[g][c].unwrap();
                if x.level < 0.03 { continue; }
                all += 1;
                let near = |by: f64| (0..3).any(|v| {
                    let r = t.regs[v][g];
                    let hz = r.freq as f64 * CLOCK / 16_777_216.0;
                    let noise = r.ctrl & 0x80 != 0;
                    level[g][v] >= 4 && noise == (x.tick.wave == retro_c64_sound::curve::Wave::Noise) && (hz * by / x.hz - 1.0).abs() < 0.03
                });
                if near(1.0) { have += 1; } else if [0.25, 0.5, 2.0, 4.0].into_iter().any(near) { octave += 1; }
            }
            if all > 0 {
                total += 1;
                let l = lost.entry(s.ins).or_default();
                l.0 += 1;
                if have * 5 >= all * 4 { full += 1; }
                else if octave * 2 > all { wrong += 1; l.1 += 1; }
                else if have * 3 >= all { part += 1; }
                else { gone += 1; l.1 += 1; }
            }
            f = to;
        }
    }
    // hele lyden: SID'ens omgang og springet tilbage mod modulet
    let extra = 500;
    let again: [Vec<Regs>; 3] = std::array::from_fn(|v| t.regs[v].iter().copied().chain(t.regs[v][t.back..].iter().copied().take(extra)).collect());
    let secs = |f: usize| f as f64 * PICTURE;
    let original = mixed(&m, secs(n + extra));
    let sid = play([&again[0], &again[1], &again[2]], RATE);
    let (a, b) = (tones(&original), tones(&sid));
    let cut = n / 10;
    let cost = {
        // kurverne lige efter springet mod første gang samme sted
        let mut sum = 0;
        for f in 0..extra.min(n - t.back) { for v in 0..3 { sum += follow(&mut env[v], t.regs[v][t.back + f]).abs_diff(level[t.back + f][v]) as u32; } }
        sum as f32 / extra as f32 / 3.0
    };
    let mut out = String::new();
    writeln!(out, "{name:15} {total:5} {full:4} {part:5} {gone:5} {wrong:5}    | {:.3}  {:.3}  | {:.3}, kurver {cost:.2}/255", alike(&a[..cut], &b[..cut], false), alike(&a[..cut], &b[..cut], true), alike(&a[cut..], &b[cut..], false)).unwrap();
    if std::env::var_os("ALT").is_some() {
        // lydens gennemsnit over oktaver og toner, original og SID
        for (what, t) in [("original", &a), ("sid", &b)] {
            let all: f32 = t.iter().flatten().sum();
            let row: Vec<String> = (0..60).map(|k| format!("{:3.0}", t.iter().map(|v| v[k]).sum::<f32>() / all * 1000.0)).collect();
            writeln!(out, "    {what:8} {}", row.join("")).unwrap();
        }
        for (i, v) in ins.iter().enumerate() {
            let (Some(v), Some(l)) = (v, lost.get(&i)) else { continue };
            writeln!(out, "    {i:2} {:?} toner {:?} utydelig {:.2}: {} noder, {} væk/forkert", v.wave, v.notes.iter().map(|f| (f * 16574.0).round()).collect::<Vec<_>>(), v.unclear, l.0, l.1).unwrap();
        }
    }
    out
}
