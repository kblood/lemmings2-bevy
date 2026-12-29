//! Amiga-musikken omsat til SID, taget fra modulets noder.
//!   cargo run --release -- [tune] [ud-mappe] [sekunder]    en melodi som original.wav, sid.wav og tune.sid
//!   cargo run --release -- reu [../build/music.bin]        det, spillet bruger (music.bin og tunes.bin)
//!   cargo run --release -- proev [mappe]                   sammenlign filerne med modulerne (MUSIK.md)
//!   cargo run --release -- maal | effekter | optaget | lyd maalinger, og effekterne alene (MUSIK.md)
//! Kraever L2_DATA.
mod effekter;
mod instr;
mod maal;
mod proev;
use instr::{Instrument, power};
use l2_data::{STYLES, mmd::{Module, Player}, source::{Source, find_folder}};
use retro_c64_sound::{curve::{Curve, Tick, Wave, registers}, heard::{RATE, difference}, sid::{CLOCK, Envelope, FRAME, Regs, play}};
use std::sync::Arc;

const PAULA: f64 = 3_546_895.0;
/// Et billede på en PAL-maskine i sekunder: spillet skriver registrene én gang pr. billede.
const PICTURE: f64 = FRAME as f64 / CLOCK;
/// Melodien ligger under lydeffekterne (som i retro-c64-sound).
const TUNES: f32 = 0.6;

/// Hvad en kanal i modulet spiller i et billede.
#[derive(Clone, Copy)]
struct Sounding {
    ins: usize,
    hz: f64,
    level: f32,
    /// Sekunder siden anslaget.
    age: f64,
    tick: Tick,
    /// Den fik en stemme.
    heard: bool,
}
type Played = Vec<[Option<Sounding>; 4]>;

/// Melodiens længde: alt til og med første gang, den er tilbage, hvor den
/// gentager sig, og hvor det er (sekunder). Et modul kan have en begyndelse,
/// der ikke kommer igen (B-kommandoen og et tempo, der er skiftet undervejs).
fn round(m: &Arc<Module>) -> (f64, f64) {
    let mut p = Player::new(m.clone(), RATE);
    let (mut t, mut ticks, mut marks) = (0.0, vec![], vec![]);
    let mut age = [0u32; 4];
    while p.loops < 3 {
        let before = p.loops;
        let (d, ch) = p.step();
        if p.loops != before { marks.push(ticks.len()); }
        let state: [_; 4] = std::array::from_fn(|i| ch[i].map(|(n, period, vol, struck)| {
            age[i] = if struck { 0 } else { age[i] + 1 };
            (n, period, vol, age[i])
        }));
        ticks.push((t, d.to_bits(), state));
        t += d;
        assert!(t < 3600.0, "melodien gentager sig ikke");
    }
    // den sidste omgang er i ring; gaa baglaens, saa laenge den foerste er ens med den
    let per = marks[2] - marks[1];
    let mut k = ticks.len() - per;
    while k > 0 && (ticks[k - 1].1, ticks[k - 1].2) == (ticks[k - 1 + per].1, ticks[k - 1 + per].2) { k -= 1; }
    (ticks[k + per].0, ticks[k].0)
}

fn instruments(m: &Module) -> Vec<Option<Instrument>> {
    (0..m.instruments()).map(|i| m.sample(i).map(|(data, from)| Instrument::new(data, from))).collect()
}

/// Modulet billede for billede, og de tre kurver: de tre vigtigste af de fire kanaler.
fn written(m: &Arc<Module>, ins: &[Option<Instrument>], pictures: usize) -> (Vec<Curve>, Played) {
    let mut p = Player::new(m.clone(), RATE);
    let mut t = 0.0;
    let mut now = [None::<(usize, i32, i32, f64)>; 4];
    let mut out: Vec<Curve> = vec![vec![]; 3];
    let mut log = vec![];
    // kanalen, der sidst havde stemmen
    let mut held = [usize::MAX; 3];
    let mut was = [false; 4];
    for picture in 0..pictures {
        let frame = picture as f64 * PICTURE;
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
        let mut row: [Option<Sounding>; 4] = std::array::from_fn(|i| {
            let (n, period, vol, age) = now[i]?;
            let v = ins[n].as_ref()?;
            let rate = PAULA / period as f64;
            let at = (age * rate) as usize;
            let (hz, wave) = v.tone(at, rate, (age / PICTURE).round() as usize);
            // styrken er den samme for alle bølgeformer
            let level = (v.level(at, rate) * vol as f32 / 64.0 * 2.0 * 0.577 / power(wave)).min(1.0);
            (level > 0.01).then_some(Sounding { ins: n, hz, level, age, tick: Tick { hz: hz as f32, level: level * TUNES, wave }, heard: false })
        });
        for n in now.iter_mut().flatten() { n.3 += PICTURE; }
        // de tre, der betyder mest
        let mut order: Vec<usize> = (0..4).filter(|&i| row[i].is_some()).collect();
        let weight = |i: usize| {
            let s = row[i].as_ref().unwrap();
            let loud = |s: &Sounding| s.level * power(s.tick.wave);
            // den samme tone på to kanaler behøver kun én stemme
            let double = (0..4).any(|j| j != i && row[j].as_ref().is_some_and(|o| {
                s.tick.wave != Wave::Noise && o.tick.wave != Wave::Noise && (o.hz / s.hz - 1.0).abs() < 0.01 && (loud(o), j) > (loud(s), i)
            }));
            // et anslag skal høres; og en stemme skifter ikke node uden grund
            loud(s) * (1.0 + 2.0 * (-s.age / 0.08).exp() as f32) * if was[i] { 1.3 } else { 1.0 } * if double { 0.1 } else { 1.0 }
        };
        order.sort_by(|&a, &b| weight(b).total_cmp(&weight(a)));
        order.truncate(3);
        let mut put = [None::<usize>; 3];
        order.retain(|&c| match (0..3).find(|&v| held[v] == c && put[v].is_none()) { Some(v) => { put[v] = Some(c); false } None => true });
        for c in order {
            if let Some(v) = (0..3).find(|&v| put[v].is_none()) { put[v] = Some(c); held[v] = c; }
        }
        was = [false; 4];
        for v in 0..3 {
            let tick = match put[v] {
                Some(c) => { was[c] = true; row[c].as_mut().unwrap().heard = true; row[c].unwrap().tick }
                // en stemme, der klinger ud, beholder sin tone
                None => Tick { level: 0.0, ..out[v].last().copied().unwrap_or_default() },
            };
            out[v].push(tick);
        }
        log.push(row);
    }
    (out, log)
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

/// Melodien fra begyndelsen som én kanals lyd.
fn mixed(m: &Arc<Module>, secs: f64) -> Vec<f32> {
    let mut p = Player::new(m.clone(), RATE);
    (0..(secs * RATE as f64) as usize).map(|_| { let [l, r] = p.next_frame(); (l + r) / 2.0 }).collect()
}

/// De tre stemmers registre i hvert billede.
fn voices(curves: &[Curve]) -> [Vec<Regs>; 3] {
    let v: Vec<Vec<Regs>> = std::thread::scope(|s| {
        let work: Vec<_> = curves.iter().map(|c| s.spawn(|| registers(c))).collect();
        work.into_iter().map(|w| w.join().unwrap()).collect()
    });
    v.try_into().unwrap()
}

/// 15 byte pr. billede.
fn bytes(voices: &[Vec<Regs>; 3], frames: usize) -> Vec<u8> {
    (0..frames).flat_map(|f| voices.iter().flat_map(move |v| {
        let r = v.get(f).copied().unwrap_or_default();
        [r.freq as u8, (r.freq >> 8) as u8, r.width, r.ctrl, r.rate]
    }).collect::<Vec<_>>()).collect()
}

/// En stemmes kurve efter hvert billede, når registrene følger `at`.
fn follow(e: &mut Envelope, r: Regs) -> u8 {
    e.gate(r.ctrl & 1 != 0);
    e.run(FRAME, (r.rate >> 4, r.rate & 15));
    e.level
}

/// En melodi, som spillet spiller den: 16 byte pr. billede, og billedet, den
/// fortsætter fra efter det sidste. `most`: så mange billeder er der plads til.
fn frames(src: &impl Source, name: &str, most: usize) -> (Vec<u8>, usize) {
    let m = Arc::new(Module::parse(&src.load(name).unwrap()).unwrap());
    let (end, from) = round(&m);
    let n = (end / PICTURE).round() as usize;
    let first = n - ((end - from) / PICTURE).round() as usize;
    assert!(n <= most, "{name}: {n} billeder, plads til {most}");
    // Lidt af næste omgang med: springet lægges dér, hvor stemmernes kurver er
    // ens de to steder, så intet klikker eller bliver hængende.
    let more = (most - n).min(500);
    let (curves, _) = written(&m, &instruments(&m), n + more);
    let regs = voices(&curves);
    let mut env = [Envelope::default(); 3];
    let states: Vec<[Envelope; 3]> = (0..n + more).map(|f| { let now = env; for v in 0..3 { follow(&mut env[v], regs[v][f]); } now }).collect();
    let (cost, late) = (0..=more).map(|j| {
        let (mut sum, mut a, mut b) = (0u32, states.get(n + j).copied().unwrap_or(env), states[first + j]);
        for f in first + j..(first + j + 500).min(n + j) {
            for v in 0..3 {
                let r = regs[v][f];
                sum += follow(&mut a[v], r).abs_diff(follow(&mut b[v], r)) as u32;
            }
        }
        (sum as f32 / 1500.0, j)
    }).min_by(|a, b| (a.0 + a.1 as f32 * 0.001).total_cmp(&(b.0 + b.1 as f32 * 0.001))).unwrap();
    let (n, first) = (n + late, first + late);
    println!("{name}: {:.1} s, gentager fra {:.1} s; {n} billeder, tilbage til {first}; kurverne afviger i snit {cost:.2} af 255 de næste ti sekunder",
        end, from);
    (bytes(&regs, n).chunks(15).flat_map(|r| r.iter().copied().chain([0])).collect(), first)
}

/// Hoved og registre, som de ligger i REU'en: "L2TU", antal billeder, billedet
/// den gentager fra, og registrene fra +16.
fn tune(src: &impl Source, name: &str, slot: &mut [u8]) {
    let (t, first) = frames(src, name, slot.len() / 16 - 1);
    slot[..4].copy_from_slice(b"L2TU");
    slot[4..6].copy_from_slice(&((t.len() / 16) as u16).to_le_bytes());
    slot[6..8].copy_from_slice(&(first as u16).to_le_bytes());
    slot[16..16 + t.len()].copy_from_slice(&t);
}

/// Stammernes pladser i `tunes.bin` (2 MB) og i REU'en fra $A00000: tre i hver
/// 512 KB, så ingen krydser en grænse. Den første er størst (circus er længst).
/// Samme tal i pack.py, load.c og main.c (tune_slot).
const SLOTS: [(usize, usize); 3] = [(0, 0x2E000), (0x2E000, 0x29000), (0x57000, 0x29000)];
const BANK: usize = 0x80000;

/// Lydeffekterne i `music.bin`: 64 pladser a 512 byte (`effekter.rs`).
const FX: usize = 0x18000;

/// To filer: `music.bin` (REU $80000, 256 KB) med titlen, effekterne på `FX` og på
/// +$20000 slutmelodien, og `tunes.bin` med stammernes tolv.
fn reu(src: &(impl Source + Sync), out: &str) {
    let mut area = vec![0u8; 0x40000];
    let mut tunes = vec![0u8; STYLES.len() / 3 * BANK];
    let mut work: Vec<(String, &mut [u8])> = ["Maintune", "endtune"].iter().map(|n| n.to_string()).zip(area.chunks_mut(0x20000)).collect();
    work[0].1 = &mut std::mem::take(&mut work[0].1)[..FX];
    let names: Vec<String> = STYLES.iter().map(|s| format!("{s}/tune")).collect();
    for (names, bank) in names.chunks(3).zip(tunes.chunks_mut(BANK)) {
        let mut bank = bank;
        for (name, (_, size)) in names.iter().zip(SLOTS) {
            let (slot, rest) = bank.split_at_mut(size);
            bank = rest;
            work.push((name.clone(), slot));
        }
    }
    let work = std::sync::Mutex::new(work);
    std::thread::scope(|s| for _ in 0..4 {
        s.spawn(|| loop {
            let Some((name, slot)) = work.lock().unwrap().pop() else { return };
            tune(src, &name, slot);
        });
    });
    drop(work);
    // lydeffekterne ligger mellem titlen og slutmelodien (irq.s: snd_pump)
    let fx = effekter::area(src);
    area[FX..FX + fx.len()].copy_from_slice(&fx);
    std::fs::write(out, area).unwrap();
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
    if name == "proev" {
        return proev::all(&src, &args.next().unwrap_or("../build".into()));
    }
    let out = args.next().unwrap_or("../build/musik".into());
    let want: usize = args.next().map_or(30, |a| a.parse().expect("sekunder"));
    std::fs::create_dir_all(&out).unwrap();
    let file = src.load(&name).unwrap();
    let m = Arc::new(Module::parse(&file).unwrap());
    let (secs, _) = round(&m);
    let sound = mixed(&m, secs);
    wav(&format!("{out}/original.wav"), &sound);
    let regs = voices(&written(&m, &instruments(&m), (secs / PICTURE) as usize).0);
    let heard = play([&regs[0], &regs[1], &regs[2]], RATE);
    wav(&format!("{out}/sid.wav"), &heard);
    // .sid-filen ligger i C64'ens hukommelse: 15 byte pr. billede, altså knap et minut
    std::fs::write(format!("{out}/tune.sid"), sid(&bytes(&regs, (want * 50).min(3000)))).unwrap();
    println!("{name}: {secs:.1} s, modul {} byte, afstand {:.3}; skrev {out}", file.len(), difference(&sound, &heard));
}
