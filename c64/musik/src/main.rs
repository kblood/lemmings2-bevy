//! Amiga-musikken omsat til SID, taget fra modulets noder.
//!   cargo run --release -- [tune] [ud-mappe] [sekunder]
//! Kraever L2_DATA. Skriver original.wav, sid.wav (et gaet paa lyden) og tune.sid.
mod effekter;
mod maal;

use l2_data::{STYLES, mmd::{Module, Player}, source::{Source, find_folder}};
use retro_c64_sound::{Kind, convert, curve::{Curve, Tick, Wave}, heard::{RATE, difference}};
use std::sync::Arc;
const PAULA: f64 = 3_546_895.0;

/// Samples per period of the basic tone, and how unclear it is (1 = noise).
fn pitch(s: &[f32]) -> (f64, f32) {
    let n = s.len().min(8192);
    let s = &s[..n];
    let mean = s.iter().sum::<f32>() / n as f32;
    let s: Vec<f32> = s.iter().map(|v| v - mean).collect();
    let corr = |lag: usize| {
        let (mut a, mut b, mut c) = (0.0f32, 0.0f32, 0.0f32);
        for i in 0..n - lag { a += s[i] * s[i + lag]; b += s[i] * s[i]; c += s[i + lag] * s[i + lag]; }
        a / (b * c).sqrt().max(1e-9)
    };
    let v: Vec<f32> = (0..(n / 2).min(1200)).map(|l| if l < 4 { 1.0 } else { corr(l) }).collect();
    let from = v.iter().position(|&x| x < 0.3).unwrap_or(4);
    let best = v[from..].iter().cloned().fold(0.0, f32::max);
    // The shortest lag that is nearly as good: not an octave too low.
    let lag = (from.max(1)..v.len() - 1).find(|&l| v[l] > 0.85 * best && v[l] >= v[l - 1] && v[l] >= v[l + 1]).unwrap_or(64);
    let (a, b, c) = (v[lag - 1], v[lag], v[lag + 1]);
    let fine = lag as f64 + (0.5 * (a - c) / (a - 2.0 * b + c).min(-1e-6)).clamp(-0.5, 0.5) as f64;
    // Two to four periods measure it finer, and the first top may lie a little beside it.
    let mut per = fine;
    for k in 2..=4 {
        let (from, to) = ((per * k as f64 * 0.94) as usize, (per * k as f64 * 1.06) as usize + 1);
        let Some(l) = (from.max(1)..to.min(v.len() - 1)).max_by(|&a, &b| v[a].total_cmp(&v[b])) else { break };
        if v[l] < b || v[l] < v[l - 1] || v[l] < v[l + 1] { break }
        per = l as f64 / k as f64;
    }
    (if (per / fine - 1.0).abs() > 0.01 { per } else { fine }, 1.0 - best)
}

/// The middle distance between swings of what is left without the highest tones, for a drum: its tone glides, so it has no period.
fn swings(s: &[f32]) -> Option<f64> {
    const LOW: usize = 24;
    let low: Vec<f32> = s.windows(LOW).map(|w| w.iter().sum()).collect();
    let up: Vec<usize> = (1..low.len()).filter(|&i| low[i - 1] <= 0.0 && low[i] > 0.0).collect();
    let mut long: Vec<usize> = up.windows(2).map(|w| w[1] - w[0]).filter(|&l| l > LOW).collect();
    long.sort();
    long.get(long.len() / 2).map(|&l| l as f64)
}

/// The wave of the chip that is most like one period.
fn shape(s: &[f32], per: f64) -> Wave {
    let amp = |h: f64| {
        let n = (per * 8.0) as usize;
        let n = n.min(s.len());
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

struct Voice { per: f64, noise: bool, wave: Wave, data: Vec<f32>, from: usize }

fn instruments(m: &Module) -> Vec<Option<Voice>> {
    (0..m.instruments()).map(|i| m.sample(i).map(|(data, from)| {
        // the looped part, if it is long enough to hold a tone; else the whole
        let body = if data.len() - from > 64 { data[from..].repeat(8192 / (data.len() - from) + 1) } else { data.clone() };
        let (per, unclear) = pitch(&body);
        let noise = unclear > 0.55;
        // two ways to find the period that agree but for a whole number of octaves and fifths: a tone. Else a drum.
        let off = (per.max(1.0) / maal::yin(&body).max(1.0)).log2().abs().exp2();
        let glides = !noise && (off - off.round()).abs() > 0.06 * off && data.len() < 6000;
        match swings(&data) {
            Some(per) if glides => Voice { per, noise, wave: Wave::Tri, data, from },
            _ => Voice { per, noise, wave: if noise { Wave::Noise } else { shape(&body, per) }, data, from },
        }
    })).collect()
}

/// Three curves, one point a picture: the loudest three of the four channels.
fn written(m: &Arc<Module>, secs: f64) -> Vec<Curve> {
    let ins = instruments(m);
    let mut p = Player::new(m.clone(), RATE);
    let (mut t, mut frame) = (0.0, 0.0f64);
    let mut now = [None::<(usize, i32, i32, f64)>; 4];
    let mut out: Vec<Curve> = vec![vec![]; 3];
    let mut held = [usize::MAX; 3];
    while frame < secs {
        while t <= frame {
            let (d, ch) = p.step();
            for i in 0..4 {
                now[i] = ch[i].map(|(n, period, vol, struck)| {
                    let age = if struck || now[i].is_none_or(|o| o.0 != n) { 0.0 } else { now[i].unwrap().3 };
                    (n, period, vol, age)
                });
            }
            t += d;
        }
        // every channel as a tick, the loudest three are kept
        let mut ticks: Vec<(usize, Tick)> = (0..4).filter_map(|i| {
            let (n, period, vol, age) = now[i]?;
            let v = ins[n].as_ref()?;
            let rate = PAULA / period as f64;
            let at = (age * rate) as usize;
            let size = if at < v.data.len() || v.from + 64 < v.data.len() {
                let a = if at < v.data.len() { at } else { v.from };
                let piece = &v.data[a..(a + (rate / 50.0) as usize + 1).min(v.data.len())];
                (piece.iter().map(|v| v * v).sum::<f32>() / piece.len().max(1) as f32).sqrt()
            } else { 0.0 };
            let level = (size * vol as f32 / 64.0 * 2.0).min(1.0);
            let hz = if v.noise { (rate / 8.0).min(3900.0) } else { rate / v.per };
            (level > 0.01).then_some((i, Tick { hz: hz as f32, level, wave: v.wave }))
        }).collect();
        for n in now.iter_mut().flatten() { n.3 += 0.02; }
        ticks.sort_by(|a, b| b.1.level.total_cmp(&a.1.level));
        ticks.truncate(3);
        let mut put: [Option<(usize, Tick)>; 3] = [None; 3];
        ticks.retain(|&(c, tick)| match (0..3).find(|&v| held[v] == c) { Some(v) => { put[v] = Some((c, tick)); false } None => true });
        for (c, tick) in ticks {
            if let Some(v) = (0..3).find(|&v| put[v].is_none()) { put[v] = Some((c, tick)); held[v] = c; }
        }
        for v in 0..3 {
            out[v].push(put[v].map_or(Tick::default(), |p| p.1));
        }
        frame += 0.02;
    }
    out
}

fn wav(path: &str, s: &[f32]) {
    let n = s.len() as u32 * 2;
    let mut d = Vec::new();
    d.extend(b"RIFF"); d.extend((36 + n).to_le_bytes()); d.extend(b"WAVEfmt ");
    for v in [16u32, 0x0001_0001, RATE, RATE * 2, 0x0010_0002] { d.extend(v.to_le_bytes()); }
    d.extend(b"data"); d.extend(n.to_le_bytes());
    let peak = s.iter().fold(1e-6f32, |m, v| m.max(v.abs()));
    for v in s { d.extend(((v / peak * 28000.0) as i16).to_le_bytes()); }
    std::fs::write(path, d).unwrap();
}

/// The player in the .sid: at `BASE` an init routine, then play (once a
/// picture, round and round), then the registers, 15 bytes a picture.
const BASE: u16 = 0x1000;

fn sid(data: &[u8]) -> Vec<u8> {
    let frames = data.len() / 15;
    let count = (0x1_0000 - frames) as u16; // counts up to zero
    let build = |dat: u16| {
        let [dl, dh] = dat.to_le_bytes();
        let [nl, nh] = count.to_le_bytes();
        let [bl, bh] = BASE.to_le_bytes();
        let init = vec![0xA9, dl, 0x85, 0xFB, 0xA9, dh, 0x85, 0xFC, 0xA9, nl, 0x85, 0xFD, 0xA9, nh, 0x85, 0xFE,
            0xA9, 15, 0x8D, 0x18, 0xD4, 0x60];
        let mut body = Vec::new();
        // (byte of the voice's five, SID register, what is done to it)
        for (from, reg, op) in [(0, 0, None), (1, 1, None), (2, 3, None), (4, 5, Some([0x29, 0xF0])), (4, 6, Some([0x09, 0xF0])), (3, 4, None)] {
            body.extend([0xA0, from, 0xB1, 0xFB]);
            body.extend(op.into_iter().flatten());
            body.extend([0x9D, reg, 0xD4]);
        }
        body.extend([0xA5, 0xFB, 0x18, 0x69, 5, 0x85, 0xFB, 0x90, 2, 0xE6, 0xFC, 0x8A, 0x18, 0x69, 7, 0xAA, 0xE0, 21]);
        let mut play = vec![0xA2, 0];
        play.extend(&body);
        play.extend([0xD0, (body.len() + 2).wrapping_neg() as u8]);
        play.extend([0xE6, 0xFD, 0xD0, 7, 0xE6, 0xFE, 0xD0, 3, 0x4C, bl, bh, 0x60]);
        (init, play)
    };
    let (init, play) = build(0);
    let (init_len, len) = (init.len() as u16, (init.len() + play.len()) as u16);
    let (init, play) = build(BASE + len);
    let text = |t: &str| {
        let mut b: Vec<u8> = t.bytes().take(31).collect();
        b.resize(32, 0);
        b
    };
    let mut out = b"PSID".to_vec();
    for v in [2u16, 0x7C, 0, BASE, BASE + init_len, 1, 1, 0, 0] {
        out.extend(v.to_be_bytes());
    }
    out.extend(text("Lemmings 2"));
    out.extend(text("Amiga-melodien, omsat til SID"));
    out.extend(text(""));
    out.extend([0x00, 0x24, 0, 0, 0, 0]); // PAL, 8580
    assert_eq!(out.len(), 0x7C);
    out.extend(BASE.to_le_bytes());
    out.extend(init);
    out.extend(play);
    out.extend(data);
    out
}

/// Once round the tune (at most two minutes) as one channel's mix.
fn mixed(m: &Arc<Module>) -> Vec<f32> {
    let mut p = Player::new(m.clone(), RATE);
    let mut sound = Vec::new();
    while p.loops == 0 && sound.len() < RATE as usize * 120 {
        let [l, r] = p.next_frame();
        sound.push((l + r) / 2.0);
    }
    sound
}

/// The registers, 15 bytes a picture.
fn registers(c: &retro_c64_sound::Converted, frames: usize) -> Vec<u8> {
    let regs: Vec<_> = c.voices.iter().map(|v| retro_c64_sound::curve::read(&v.concat())).collect();
    let mut data = Vec::with_capacity(frames * 15);
    for f in 0..frames {
        for v in &regs {
            let r = v.get(f).copied().unwrap_or_default();
            data.extend([r.freq as u8, (r.freq >> 8) as u8, r.width, r.ctrl, r.rate]);
        }
    }
    data
}

/// One tune as the game plays it: 16 bytes a picture, at most two minutes.
fn frames(src: &impl Source, name: &str) -> Vec<u8> {
    let m = Arc::new(Module::parse(&src.load(name).unwrap()).unwrap());
    let sound = mixed(&m);
    let secs = sound.len() as f64 / RATE as f64;
    let c = convert(Kind::Music, sound, Some(written(&m, secs)));
    let n = ((secs * 50.0) as usize).min(6000);
    let mut out = vec![0; n * 16];
    for (f, r) in registers(&c, n).chunks(15).enumerate() {
        out[f * 16..f * 16 + 15].copy_from_slice(r);
    }
    println!("{name}: {secs:.1} s");
    out
}

/// Room for a tribe's tune in `tunes.bin` and in the REU.
const SLOT: usize = 0x18000;

/// The sound effects in `music.bin`: 64 of 512 bytes (`effekter.rs`).
const FX: usize = 0x18000;

/// Two files. `music.bin`, the area at REU $80000: "L2MU", the two lengths in
/// pictures, the menu's tune at +$10, the effects at `FX` and the ending's tune
/// at +$20000, 256 KB in all. `tunes.bin`, the twelve tribes' tunes, a slot each: "L2TU", the length
/// in pictures, and the registers at +16.
fn reu(src: &impl Source, out: &str) {
    let mut area = vec![0u8; 0x40000];
    area[..4].copy_from_slice(b"L2MU");
    for (i, (name, at)) in [("Maintune", 0x10), ("endtune", 0x20000)].into_iter().enumerate() {
        let t = frames(src, name);
        area[at..at + t.len()].copy_from_slice(&t);
        area[4 + i * 2..6 + i * 2].copy_from_slice(&((t.len() / 16) as u16).to_le_bytes());
    }
    // lydeffekterne ligger mellem de to melodier (irq.s: snd_pump)
    let fx = effekter::area(src);
    area[FX..FX + fx.len()].copy_from_slice(&fx);
    std::fs::write(out, area).unwrap();
    let mut tunes = vec![0u8; STYLES.len() * SLOT];
    for (style, slot) in STYLES.iter().zip(tunes.chunks_mut(SLOT)) {
        let t = frames(src, &format!("{style}/tune"));
        slot[..4].copy_from_slice(b"L2TU");
        slot[4..6].copy_from_slice(&((t.len() / 16) as u16).to_le_bytes());
        slot[16..16 + t.len()].copy_from_slice(&t);
    }
    std::fs::write(std::path::Path::new(out).with_file_name("tunes.bin"), tunes).unwrap();
}

fn main() {
    let src = find_folder().expect("L2_DATA");
    let mut args = std::env::args().skip(1);
    let name = args.next().unwrap_or("classic/tune".into());
    if name == "effekter" {
        return effekter::report(&src, args.next().as_deref());
    }
    if name == "optaget" {
        return effekter::recorded(&src, args.collect());
    }
    if name == "lyd" {
        // kun effekterne forfra i en music.bin, der findes
        let path = args.next().unwrap_or("../build/music.bin".into());
        let (mut area, fx) = (std::fs::read(&path).expect("music.bin"), effekter::area(&src));
        area[FX..FX + fx.len()].copy_from_slice(&fx);
        return std::fs::write(path, area).unwrap();
    }
    if name == "maal" {
        return maal::report(&src, args.collect());
    }
    if name == "reu" {
        return reu(&src, &args.next().unwrap_or("../build/music.bin".into()));
    }
    let out = args.next().unwrap_or("../build/musik".into());
    let want: usize = args.next().map_or(30, |a| a.parse().expect("sekunder"));
    std::fs::create_dir_all(&out).unwrap();
    let bytes = src.load(&name).unwrap();
    let m = Arc::new(Module::parse(&bytes).unwrap());
    let sound = mixed(&m);
    let secs = sound.len() as f64 / RATE as f64;
    wav(&format!("{out}/original.wav"), &sound);
    let c = convert(Kind::Music, sound.clone(), Some(written(&m, secs)));
    let heard = c.listen();
    wav(&format!("{out}/sid.wav"), &heard);
    // the .sid lies in C64 memory: 15 bytes a picture, so not much over a minute
    let data = registers(&c, (want * 50).min(3000));
    std::fs::write(format!("{out}/tune.sid"), sid(&data)).unwrap();
    println!("{name}: {secs:.1} s, modul {} byte, SID-ordrer {} byte, afstand {:.3}; skrev {out}",
        bytes.len(), c.bytes(), difference(&sound, &heard));
}
