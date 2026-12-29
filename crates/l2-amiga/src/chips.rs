//! Memory and custom chips: blitter (copy and fill, no lines), copper list, up to six bitplanes and
//! Paula's four sample channels. Sprites are not there; the intro does not use them.

use m68k::AddressBus;

pub const RAM: usize = 0x20_0000;
pub const LINES: u32 = 313;
/// Processor cycles in a line.
pub const LINE_CYCLES: u32 = 454;
pub const FRAME_CYCLES: u32 = LINES * LINE_CYCLES;
pub const W: usize = 320;
pub const H: usize = 200;

/// Paula's clock for PAL; the periods count it.
const PAULA: f64 = 3_546_895.0;
/// Output side of the four channels, 0 left and 1 right.
const SIDE: [usize; 4] = [0, 1, 1, 0];

/// A picture as the chips would show it.
#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    /// Colour number, or six bits where hold-and-modify is on.
    pub pix: Vec<u8>,
    pub colours: [u16; 32],
    /// The two upper bits of a pixel change one channel of the pixel to its left.
    pub ham: bool,
}

#[derive(Clone, Copy, Default)]
struct Channel {
    on: bool,
    /// What is left of the sample in play, and the place within its next byte.
    at: u32,
    left: u32,
    part: f64,
}

pub struct Bus {
    pub ram: Vec<u8>,
    custom: [u16; 256],
    dmacon: u16,
    pub intena: u16,
    pub intreq: u16,
    /// Processor cycles since the start of the frame.
    pub clock: u32,
    pub blit_cycles: u32,
    /// Something the chips do here in another way than the real ones.
    pub fault: Option<String>,
    channels: [Channel; 4],
    /// Sound made so far, stereo.
    pub sound: Vec<[f32; 2]>,
    rate: f64,
    heard: usize,
    /// The first line of the picture.
    pub top: u32,
}

impl Bus {
    pub fn new(rate: u32, top: u32) -> Bus {
        Bus {
            ram: vec![0; RAM],
            custom: [0; 256],
            dmacon: 0,
            intena: 0,
            intreq: 0,
            clock: 0,
            blit_cycles: 0,
            fault: None,
            channels: [Channel::default(); 4],
            sound: Vec::new(),
            rate: rate as f64,
            heard: 0,
            top,
        }
    }

    pub fn word(&self, a: u32) -> u16 {
        let a = a as usize & (RAM - 2);
        u16::from_be_bytes([self.ram[a], self.ram[a + 1]])
    }
    pub fn set_word(&mut self, a: u32, v: u16) {
        let a = a as usize & (RAM - 2);
        self.ram[a..a + 2].copy_from_slice(&v.to_be_bytes());
    }
    pub fn reg(&self, r: u32) -> u16 {
        self.custom[(r >> 1) as usize]
    }
    fn ptr(&self, r: u32) -> u32 {
        (self.reg(r) as u32) << 16 | self.reg(r + 2) as u32
    }

    fn custom_read(&mut self, r: u32) -> u16 {
        let line = self.clock / LINE_CYCLES % LINES;
        match r {
            0x002 => self.dmacon,
            0x004 => (line >> 8) as u16 & 1,
            0x006 => (line as u16 & 0xff) << 8 | (self.clock % LINE_CYCLES / 2) as u16,
            0x01c => self.intena,
            0x01e => self.intreq,
            _ => self.reg(r),
        }
    }

    fn custom_write(&mut self, r: u32, v: u16) {
        fn setclr(t: &mut u16, v: u16) {
            if v & 0x8000 != 0 { *t |= v & 0x7fff } else { *t &= !v }
        }
        if matches!(r, 0x096 | 0x0a0..=0x0df) {
            self.listen(self.clock);
        }
        match r {
            0x096 => {
                let old = self.dmacon;
                setclr(&mut self.dmacon, v);
                for i in 0..4 {
                    match (old >> i & 1, self.dmacon >> i & 1) {
                        (0, 1) => {
                            self.channels[i] = Channel { on: true, ..Default::default() };
                            self.next_sample(i);
                        }
                        (1, 0) => self.channels[i].on = false,
                        _ => {}
                    }
                }
            }
            0x09a => setclr(&mut self.intena, v),
            0x09c => setclr(&mut self.intreq, v),
            0x058 => {
                self.custom[(r >> 1) as usize] = v;
                self.blit();
            }
            _ => self.custom[(r >> 1) as usize] = v,
        }
    }

    /// The channel takes over place and length from its registers and says so with an interrupt.
    fn next_sample(&mut self, i: usize) {
        let base = 0x0a0 + 16 * i as u32;
        let words = match self.reg(base + 4) {
            0 => 0x1_0000,
            n => n as u32,
        };
        (self.channels[i].at, self.channels[i].left) = (self.ptr(base) & !1, words * 2);
        self.intreq |= 0x80 << i;
    }

    /// Makes the sound up to a point of this frame, before anything changes it.
    pub fn listen(&mut self, clock: u32) {
        let frame = (self.rate / 50.0) as usize;
        let end = (clock.min(FRAME_CYCLES) as usize * frame) / FRAME_CYCLES as usize;
        while self.heard < end {
            self.heard += 1;
            let mut out = [0f64; 2];
            for i in 0..4 {
                if !self.channels[i].on {
                    continue;
                }
                let base = 0x0a0 + 16 * i as u32;
                let step = PAULA / (self.reg(base + 6).max(113) as f64 * self.rate);
                let volume = (self.reg(base + 8) & 0x7f).min(64) as f64;
                // The average over the output sample of the bytes the channel holds in that time.
                let (mut rest, mut sum) = (step, 0.0);
                while rest > 0.0 {
                    let c = &mut self.channels[i];
                    let byte = self.ram[c.at as usize & (RAM - 1)] as i8;
                    let n = rest.min(1.0 - c.part);
                    sum += byte as f64 * n;
                    c.part += n;
                    rest -= n.max(1e-9);
                    if c.part >= 1.0 - 1e-9 {
                        (c.part, c.at, c.left) = (0.0, c.at + 1, c.left - 1);
                        if c.left == 0 {
                            self.next_sample(i);
                        }
                    }
                }
                // Two channels of a side at full volume just reach full scale.
                out[SIDE[i]] += sum / step * volume / (64.0 * 256.0);
            }
            self.sound.push(out.map(|v| v as f32));
        }
    }

    pub fn end_frame(&mut self) {
        self.listen(FRAME_CYCLES);
        self.heard = 0;
    }

    fn blit(&mut self) {
        let size = self.reg(0x058);
        let h = match size >> 6 { 0 => 1024, h => h as u32 };
        let w = match size & 63 { 0 => 64, w => w as u32 };
        let (con0, con1) = (self.reg(0x040), self.reg(0x042));
        if con1 & 1 != 0 {
            self.fault = Some("the blitter's lines are not there".into());
            return;
        }
        let desc = con1 & 2 != 0;
        let (ash, bsh) = (con0 >> 12, con1 >> 12);
        let (ifill, efill) = (con1 & 8 != 0, con1 & 0x10 != 0);
        let step: i32 = if desc { -2 } else { 2 };
        // Sources A, B, C and the target D.
        let mut p = [0x050, 0x04c, 0x048, 0x054].map(|r| self.ptr(r) & !1);
        let m = [0x064, 0x062, 0x060, 0x066].map(|r| (self.reg(r) & !1) as i16 as i32);
        let used = [con0 & 0x800 != 0, con0 & 0x400 != 0, con0 & 0x200 != 0, con0 & 0x100 != 0];
        let (mut aold, mut bold) = (0u16, 0u16);
        let (mut adat, mut bdat, mut cdat) = (self.reg(0x074), self.reg(0x072), self.reg(0x070));
        let (first, last) = (self.reg(0x044), self.reg(0x046));
        for _ in 0..h {
            let mut carry = con1 & 4 != 0;
            for x in 0..w {
                let mut take = |i: usize, old: &mut u16| {
                    if used[i] {
                        *old = self.word(p[i]);
                        p[i] = p[i].wrapping_add_signed(step);
                    }
                };
                take(0, &mut adat);
                take(1, &mut bdat);
                take(2, &mut cdat);
                let mut a = adat;
                if x == 0 {
                    a &= first;
                }
                if x == w - 1 {
                    a &= last;
                }
                let shift = |new: u16, old: u16, s: u16| -> u16 {
                    if desc { ((((new as u32) << 16 | old as u32) << s) >> 16) as u16 } else { (((old as u32) << 16 | new as u32) >> s) as u16 }
                };
                let (av, bv) = (shift(a, aold, ash), shift(bdat, bold, bsh));
                (aold, bold) = (a, bdat);
                let mut d = 0u16;
                for term in (0..8).filter(|t| con0 & (1 << t) != 0) {
                    let pick = |bit: u16, v: u16| if term & bit != 0 { v } else { !v };
                    d |= pick(4, av) & pick(2, bv) & pick(1, cdat);
                }
                if ifill || efill {
                    let mut out = 0;
                    for bit in 0..16 {
                        let b = d >> bit & 1 != 0;
                        out |= (if efill { carry ^ b } else { carry | b } as u16) << bit;
                        carry ^= b;
                    }
                    d = out;
                }
                if used[3] {
                    self.set_word(p[3], d);
                    p[3] = p[3].wrapping_add_signed(step);
                }
            }
            for i in (0..4).filter(|i| used[*i]) {
                p[i] = p[i].wrapping_add_signed(if desc { -m[i] } else { m[i] });
            }
        }
        for (i, r) in [0x050, 0x04c, 0x048, 0x054].into_iter().enumerate() {
            self.custom[r >> 1] = (p[i] >> 16) as u16;
            self.custom[(r + 2) >> 1] = p[i] as u16;
        }
        // Four cycles for each word of each channel; the picture takes some of the memory's time too.
        let channels = used.iter().filter(|u| **u).count().max(1) as u32;
        self.blit_cycles += h * w * channels * 5;
    }

    /// Runs the copper list and draws the planes.
    pub fn picture(&mut self) -> Picture {
        if self.dmacon & 0x280 == 0x280 {
            let mut at = self.ptr(0x080);
            for _ in 0..512 {
                let (a, b) = (self.word(at), self.word(at + 2));
                at += 4;
                if a == 0xffff && b == 0xfffe {
                    break;
                }
                if a & 1 == 0 {
                    self.custom[(a & 0x1fe) as usize >> 1] = b;
                }
            }
        }
        let colours = std::array::from_fn(|i| self.reg(0x180 + 2 * i as u32) & 0xfff);
        let mut pix = vec![0u8; W * H];
        let con0 = self.reg(0x100);
        let planes = (con0 >> 12 & 7) as usize;
        if planes > 0 && self.dmacon & 0x300 == 0x300 {
            if con0 & 0x8400 != 0 || planes > 6 {
                self.fault = Some(format!("display mode {con0:04x} is not there"));
                return Picture { pix, colours, ham: false };
            }
            let (from, to) = (self.reg(0x092) as i32, self.reg(0x094) as i32);
            let words = (to - from) / 8 + 1;
            let skip = (0x38 - from) * 2;
            let con = self.reg(0x102);
            let mut ptr: [u32; 6] = std::array::from_fn(|p| self.ptr(0x0e0 + 4 * p as u32) & !1);
            // The planes start with the window's first line.
            let line = |v: u16| (v as i32 >> 8) - self.top as i32;
            let top = line(self.reg(0x08e)).max(0) as usize;
            let bottom = match self.reg(0x090) {
                v if v & 0x8000 != 0 => line(v),
                v => line(v) + 256,
            };
            for y in top..H.min(bottom.max(0) as usize) {
                for (p, ptr) in ptr.iter_mut().enumerate().take(planes) {
                    let delay = (if p & 1 == 0 { con & 15 } else { con >> 4 & 15 }) as i32;
                    for x in 0..W {
                        let bit = x as i32 + skip - delay;
                        if bit >= 0 && bit < words * 16 {
                            let v = self.word(*ptr + (bit as u32 / 16) * 2);
                            pix[y * W + x] |= ((v >> (15 - bit % 16) & 1) as u8) << p;
                        }
                    }
                    let m = self.reg(if p & 1 == 0 { 0x108 } else { 0x10a }) & !1;
                    *ptr = ptr.wrapping_add_signed(words * 2 + m as i16 as i32);
                }
            }
        }
        Picture { pix, colours, ham: con0 & 0x800 != 0 }
    }
}

impl AddressBus for Bus {
    fn read_byte(&mut self, a: u32) -> u8 {
        let a = a & 0xff_ffff;
        if (a as usize) < RAM {
            self.ram[a as usize]
        } else if a & 0xff_f000 == 0xdf_f000 {
            let v = self.custom_read(a & 0x1fe);
            if a & 1 == 0 { (v >> 8) as u8 } else { v as u8 }
        } else if a == 0xbf_e001 {
            // No button is held.
            0xff
        } else {
            0
        }
    }
    fn read_word(&mut self, a: u32) -> u16 {
        if a & 0xff_f000 == 0xdf_f000 {
            self.custom_read(a & 0x1fe)
        } else {
            (self.read_byte(a) as u16) << 8 | self.read_byte(a.wrapping_add(1)) as u16
        }
    }
    fn read_long(&mut self, a: u32) -> u32 {
        (self.read_word(a) as u32) << 16 | self.read_word(a.wrapping_add(2)) as u32
    }
    fn write_byte(&mut self, a: u32, v: u8) {
        let a = a & 0xff_ffff;
        if (a as usize) < RAM {
            self.ram[a as usize] = v;
        } else if a & 0xff_f000 == 0xdf_f000 {
            self.custom_write(a & 0x1fe, (v as u16) << 8 | v as u16);
        }
    }
    fn write_word(&mut self, a: u32, v: u16) {
        let a = a & 0xff_ffff;
        if (a as usize) < RAM {
            self.set_word(a, v);
        } else if a & 0xff_f000 == 0xdf_f000 {
            self.custom_write(a & 0x1fe, v);
        }
    }
    fn write_long(&mut self, a: u32, v: u32) {
        self.write_word(a, (v >> 16) as u16);
        self.write_word(a.wrapping_add(2), v as u16);
    }
}
