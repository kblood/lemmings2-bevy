//! Player for the `MMD0` (OctaMED) modules of the game, after the game's own replay routine.
//!
//! Only what the 14 modules use is supported: 4 channels, plain samples with optional loop, commands
//! 0 1 2 3 9 B C F. Anything else is an error on loading, so nothing is silently skipped.
//! See `FORMATS-AUDIO.md` section 2. Port of `tools/audio_mmd.py`.

use crate::{Result, be16, be32, bytes, err, sfx::PAULA_CLOCK, u8_at};
use crate::prelude::Arc;
use crate::prelude::*;

const CIA_CLOCK: f64 = 709_379.0;
const TEMPO_DIVIDEND: u32 = 470_000;
const PERIODS: [u16; 36] = [
    856, 808, 762, 720, 678, 640, 604, 570, 538, 508, 480, 453, 428, 404, 381, 360, 339, 320, 302, 285, 269, 254, 240,
    226, 214, 202, 190, 180, 170, 160, 151, 143, 135, 127, 120, 113,
];
/// Output side of the Paula channels: 0 left, 1 right.
const SIDE: [usize; 4] = [0, 1, 1, 0];

#[derive(Clone, Copy, Default)]
struct Note {
    note: u8,
    ins: u8,
    cmd: u8,
    data: u8,
}

#[derive(Default)]
struct Wave {
    /// Running sums of the samples; one longer than the wave.
    sum: Vec<i32>,
    end: usize,
    /// 0 = one shot.
    loop_len: usize,
}

struct Instrument {
    vol: i32,
    transpose: i32,
    wave: Option<Wave>,
}

pub struct Module {
    instruments: Vec<Instrument>,
    blocks: Vec<Vec<[Note; 4]>>,
    seq: Vec<u8>,
    tempo: u32,
    transpose: i32,
    flags: u8,
    ticks_per_line: u32,
    scale: [i32; 4],
}

impl Module {
    pub fn parse(d: &[u8]) -> Result<Module> {
        if !d.starts_with(b"MMD0") {
            return err("not MMD0");
        }
        let (song, blocks_at, samples_at) = (be32(d, 8)? as usize, be32(d, 16)? as usize, be32(d, 24)? as usize);
        let mut instruments = Vec::new();
        for i in 0..u8_at(d, song + 787)? as usize {
            let q = song + 8 * i;
            let (rep, replen) = (be16(d, q)? as usize * 2, be16(d, q + 2)? as usize * 2);
            let p = be32(d, samples_at + 4 * i)? as usize;
            let wave = if p == 0 {
                None
            } else {
                if be16(d, p + 4)? != 0 {
                    return err("synth or multi-octave instrument");
                }
                Some(Wave::new(bytes(d, p + 6, be32(d, p)? as usize & !1)?, rep, replen))
            };
            instruments.push(Instrument { vol: u8_at(d, q + 6)? as i32, transpose: u8_at(d, q + 7)? as i8 as i32, wave });
        }
        let mut blocks = Vec::new();
        for b in 0..be16(d, song + 504)? as usize {
            let p = be32(d, blocks_at + 4 * b)? as usize;
            let (tracks, lines) = (u8_at(d, p)? as usize, u8_at(d, p + 1)? as usize + 1);
            if tracks < 4 {
                return err("block with fewer than 4 tracks");
            }
            let mut rows = Vec::new();
            for l in 0..lines {
                let mut row = [Note::default(); 4];
                for (t, n) in row.iter_mut().enumerate() {
                    let c = bytes(d, p + 2 + (l * tracks + t) * 3, 3)?;
                    *n = Note { note: c[0] & 0x3f, ins: c[1] >> 4 | (c[0] & 0x80) >> 3 | (c[0] & 0x40) >> 1, cmd: c[1] & 15, data: c[2] };
                    let known = matches!(n.cmd, 0..=3 | 9 | 0xb | 0xc) || (n.cmd == 0xf && (n.data == 0 || (11..=0xf0).contains(&n.data)));
                    if !known || n.ins as usize > instruments.len() {
                        return err(format!("module uses command {:X}{:02X}, instrument {}", n.cmd, n.data, n.ins));
                    }
                }
                rows.push(row);
            }
            blocks.push(rows);
        }
        let seq = bytes(d, song + 508, be16(d, song + 506)?.min(256) as usize)?.to_vec();
        if seq.is_empty() || seq.iter().any(|&b| b as usize >= blocks.len()) || u8_at(d, song + 768)? != 0 {
            return err("module with bad sequence or BPM mode");
        }
        // The game lowers the master volume of every module by 20.
        let master = u8_at(d, song + 786)? as i8 as i32 - 20;
        let mut scale = [0; 4];
        for (i, s) in scale.iter_mut().enumerate() {
            *s = (u8_at(d, song + 770 + i)? as i32 * master) >> 4;
        }
        Ok(Module {
            instruments,
            blocks,
            seq,
            tempo: (be16(d, song + 764)? as u32).max(1),
            transpose: u8_at(d, song + 766)? as i8 as i32,
            flags: u8_at(d, song + 767)?,
            ticks_per_line: u8_at(d, song + 769)?.max(1) as u32,
            scale,
        })
    }
}

impl Module {
    /// The samples of an instrument, and where the looped part begins.
    pub fn sample(&self, i: usize) -> Option<(Vec<f32>, usize)> {
        let w = self.instruments[i].wave.as_ref()?;
        let s: Vec<f32> = w.sum.windows(2).map(|p| (p[1] - p[0]) as f32 / 128.0).collect();
        Some((s, w.end - w.loop_len))
    }
    pub fn instruments(&self) -> usize { self.instruments.len() }
}

impl Wave {
    fn new(data: &[u8], rep: usize, replen: usize) -> Wave {
        let mut s: Vec<i8> = data.iter().map(|&b| b as i8).collect();
        let (mut end, mut loop_len) = (s.len(), 0);
        if replen > 2 && rep < end {
            end = end.min(rep + replen);
            loop_len = end - rep;
            s.truncate(end);
        }
        let mut sum = vec![0];
        sum.extend(s.iter().scan(0, |a, &v| {
            *a += v as i32;
            Some(*a)
        }));
        Wave { sum, end, loop_len }
    }

    /// Integral of the wave from 0 to `x`, which is at most `end`.
    fn area(&self, x: f64) -> f64 {
        let i = (x as usize).min(self.end);
        let next = self.sum.get(i + 1).copied().unwrap_or(self.sum[i]);
        self.sum[i] as f64 + (next - self.sum[i]) as f64 * (x - i as f64)
    }
}

#[derive(Default, Clone)]
struct Channel {
    note: i32,
    cmd: u8,
    data: u8,
    ins: Option<usize>,
    vol: i32,
    period: i32,
    target: i32,
    speed: i32,
    hw_period: i32,
    hw_vol: i32,
    playing: Option<usize>,
    pos: f64,
}

/// Endless stereo stream of a module.
#[derive(Clone)]
pub struct Player {
    m: Arc<Module>,
    rate: f64,
    ch: [Channel; 4],
    tempo: u32,
    tpl: u32,
    counter: u32,
    seq: usize,
    line: usize,
    /// Output samples left in this tick, with the fraction carried on.
    left: f64,
    side: Option<f32>,
    /// Times the song has started again from an earlier line.
    pub loops: u32,
}

impl Player {
    pub fn new(m: Arc<Module>, rate: u32) -> Player {
        Player {
            ch: Default::default(),
            tempo: m.tempo,
            tpl: m.ticks_per_line,
            counter: m.ticks_per_line,
            seq: 0,
            line: 0,
            left: 0.0,
            side: None,
            loops: 0,
            rate: rate as f64,
            m,
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.rate as u32
    }

    fn period(&self, c: &Channel, note: i32) -> i32 {
        let Some(ins) = c.ins else { return 0 };
        let mut n = note - 1 + self.m.transpose + self.m.instruments[ins].transpose;
        while n < 0 {
            n += 12;
        }
        if n > 62 {
            n -= 12;
        }
        // The player's table repeats its top octave.
        let n = n as usize;
        PERIODS[if n < 36 { n } else { 24 + n % 12 }] as i32
    }

    fn tick(&mut self) {
        let m = self.m.clone();
        self.counter += 1;
        if self.counter >= self.tpl {
            self.counter = 0;
            let (mut jump, mut brk) = (None, false);
            let block = &m.blocks[m.seq[self.seq] as usize];
            for i in 0..4 {
                let n = block[self.line][i];
                let mut c = core::mem::take(&mut self.ch[i]);
                (c.cmd, c.data) = (n.cmd, n.data);
                let data = n.data as i32;
                if n.ins != 0 {
                    c.ins = Some(n.ins as usize - 1);
                    c.vol = (m.instruments[n.ins as usize - 1].vol * m.scale[i]) >> 8;
                }
                let mut note = n.note as i32;
                match n.cmd {
                    0xf if data == 0 => brk = true,
                    0xf => self.tempo = data as u32,
                    0xc => {
                        let v = if m.flags & 0x10 != 0 { data } else { (data >> 4) * 10 + (data & 15) };
                        c.vol = (v * m.scale[i]) >> 8;
                    }
                    9 => self.tpl = data.max(1) as u32,
                    0xb => jump = Some(data as usize),
                    3 => {
                        if note != 0 && c.ins.is_some() {
                            c.target = self.period(&c, note);
                            c.speed = data;
                        } else if data != 0 {
                            c.speed = data;
                        }
                        note = 0;
                    }
                    _ => {}
                }
                if let (true, Some(ins)) = (note != 0, c.ins) {
                    c.note = note;
                    if m.instruments[ins].wave.is_some() {
                        c.period = self.period(&c, note);
                        (c.hw_period, c.hw_vol) = (c.period, c.vol);
                        (c.playing, c.pos) = (Some(ins), 0.0);
                    } else {
                        c.playing = None;
                    }
                }
                self.ch[i] = c;
            }
            self.line += 1;
            if self.line >= block.len() || jump.is_some() || brk {
                let next = jump.unwrap_or(self.seq + 1);
                let next = if next >= m.seq.len() { 0 } else { next };
                if next <= self.seq {
                    self.loops += 1;
                }
                (self.seq, self.line) = (next, 0);
            }
        }
        if m.flags & 0x20 != 0 && self.counter == 0 {
            return; // this module slides only between lines
        }
        for i in 0..4 {
            let c = &self.ch[i];
            let arpeggio = [c.data & 15, c.data >> 4, 0][self.counter as usize % 3] as i32;
            let chord = self.period(c, c.note + arpeggio);
            let c = &mut self.ch[i];
            let data = c.data as i32;
            match c.cmd {
                0 if data != 0 && c.ins.is_some() => c.hw_period = chord,
                1 => {
                    c.period = (c.period - data).max(113);
                    c.hw_period = c.period;
                }
                2 => {
                    c.period += data;
                    c.hw_period = c.period;
                }
                3 if c.target != 0 => {
                    c.period = if c.period > c.target { c.target.max(c.period - c.speed) } else { c.target.min(c.period + c.speed) };
                    if c.period == c.target {
                        c.target = 0;
                    }
                    c.hw_period = c.period;
                }
                _ => {}
            }
            c.hw_vol = c.vol;
        }
    }

    /// One tick on; for each channel (instrument, period, volume) if it sounds, and whether it was struck now.
    pub fn step(&mut self) -> (f64, [Option<(usize, i32, i32, bool)>; 4]) {
        let before: [f64; 4] = core::array::from_fn(|i| self.ch[i].pos);
        self.tick();
        let secs = (TEMPO_DIVIDEND / self.tempo.max(1) + 1) as f64 / CIA_CLOCK;
        let mut out = [None; 4];
        for (i, c) in self.ch.iter_mut().enumerate() {
            let Some(p) = c.playing else { continue };
            let Some(w) = self.m.instruments[p].wave.as_ref() else { continue };
            if c.hw_period == 0 { continue; }
            let struck = c.pos == 0.0 && before[i] >= 0.0;
            out[i] = Some((p, c.hw_period, c.hw_vol, struck));
            c.pos += PAULA_CLOCK / c.hw_period as f64 * secs;
            if c.pos >= w.end as f64 && w.loop_len == 0 { c.playing = None; }
            else { while c.pos >= w.end as f64 { c.pos -= w.loop_len as f64; } }
        }
        (secs, out)
    }

    /// Next stereo pair, -1..1.
    pub fn next_frame(&mut self) -> [f32; 2] {
        while self.left < 1.0 {
            self.tick();
            self.left += (TEMPO_DIVIDEND / self.tempo.max(1) + 1) as f64 / CIA_CLOCK * self.rate;
        }
        self.left -= 1.0;
        let mut out = [0f64; 2];
        for (i, c) in self.ch.iter_mut().enumerate() {
            let Some(wave) = c.playing.and_then(|p| self.m.instruments[p].wave.as_ref()) else { continue };
            if c.hw_period == 0 {
                continue;
            }
            let step = PAULA_CLOCK / (c.hw_period as f64 * self.rate);
            // Average of the held samples over the output sample.
            let (mut rest, mut sum) = (step, 0.0);
            while rest > 0.0 {
                let end = wave.end as f64;
                if c.pos >= end {
                    if wave.loop_len == 0 {
                        c.playing = None;
                        break;
                    }
                    c.pos -= wave.loop_len as f64;
                    continue;
                }
                let to = end.min(c.pos + rest);
                sum += wave.area(to) - wave.area(c.pos);
                rest -= (to - c.pos).max(1e-9);
                c.pos = to;
            }
            // Two channels per side at volume 64 just reach full scale.
            out[SIDE[i]] += sum / step * c.hw_vol as f64 / (64.0 * 256.0);
        }
        out.map(|v| v as f32)
    }
}

impl Iterator for Player {
    type Item = f32;
    /// Interleaved left and right samples.
    fn next(&mut self) -> Option<f32> {
        if let Some(r) = self.side.take() {
            return Some(r);
        }
        let [l, r] = self.next_frame();
        self.side = Some(r);
        Some(l)
    }
}
