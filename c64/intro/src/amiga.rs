//! Saa meget af en Amiga 500, som `l2intro` bruger: chipram, AmigaDOS- og Exec-kald, VBL- og
//! lydafbrydelser, kobberlisten, blitteren (flade- og fyldtilstand) og fem bitplaner i lores.
//! Sprites og linjetegning findes ikke; programmet bruger dem ikke (emulatoren stopper, hvis det sker).

use l2_data::source::{Folder, Source};
use m68k::{AddressBus, CpuCore, CpuType, StepResult};

const RAM: usize = 0x20_0000;
const BASE: u32 = 0x1_0000;
const EXEC: u32 = 0x4000;
const DOS: u32 = 0x6000;
const EXIT: u32 = 0x3000;
const LINES: u32 = 313;
const LINE_CYCLES: u32 = 454;
pub const W: usize = 320;
pub const H: usize = 200;

/// Et billede: farveindeks pr. punkt og de 32 farveregistre (12 bit).
#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    pub pix: Vec<u8>,
    pub colors: [u16; 32],
}

/// En lyd, der saettes i gang (DMA til), eller en aendring af styrke/tonehoejde.
#[derive(Clone, Debug)]
pub struct Sound {
    pub frame: u32,
    pub ch: u8,
    /// Laengde i ord, da lyden startede (0 ved ren aendring).
    pub words: u16,
    pub period: u16,
    pub volume: u16,
    /// Samplets byte, da lyden startede (hukommelsen genbruges senere).
    pub data: std::sync::Arc<Vec<i8>>,
    /// Gentages samplet? Ellers skifter programmets lydafbrydelse til et tomt sample.
    pub looped: bool,
}

struct Bus {
    ram: Vec<u8>,
    custom: [u16; 256],
    dmacon: u16,
    intena: u16,
    intreq: u16,
    clock: u32,
    blit_cycles: u32,
    started: u8,
    stopped: u8,
}

impl Bus {
    fn word(&self, a: u32) -> u16 {
        let a = a as usize & (RAM - 2);
        u16::from_be_bytes([self.ram[a], self.ram[a + 1]])
    }
    fn set_word(&mut self, a: u32, v: u16) {
        let a = a as usize & (RAM - 2);
        self.ram[a..a + 2].copy_from_slice(&v.to_be_bytes());
    }
    fn reg(&self, r: u32) -> u16 {
        self.custom[(r >> 1) as usize]
    }
    fn ptr(&self, r: u32) -> u32 {
        (self.reg(r) as u32) << 16 | self.reg(r + 2) as u32
    }

    fn custom_read(&mut self, r: u32) -> u16 {
        let line = self.clock / LINE_CYCLES % LINES;
        let h = self.clock % LINE_CYCLES / 2;
        match r {
            0x002 => self.dmacon,
            0x004 => (line >> 8) as u16 & 1,
            0x006 => ((line as u16 & 0xff) << 8) | h as u16,
            0x01c => self.intena,
            0x01e => self.intreq,
            _ => self.reg(r),
        }
    }

    fn custom_write(&mut self, r: u32, v: u16) {
        fn setclr(t: &mut u16, v: u16) {
            if v & 0x8000 != 0 { *t |= v & 0x7fff } else { *t &= !v }
        }
        match r {
            0x096 => {
                let old = self.dmacon;
                setclr(&mut self.dmacon, v);
                self.started |= (self.dmacon & !old & 0xf) as u8;
                self.stopped |= (old & !self.dmacon & 0xf) as u8;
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

    fn blit(&mut self) {
        let size = self.reg(0x058);
        let h = match size >> 6 { 0 => 1024, h => h as u32 };
        let w = match size & 63 { 0 => 64, w => w as u32 };
        let (con0, con1) = (self.reg(0x040), self.reg(0x042));
        assert!(con1 & 1 == 0, "blitterens linjetilstand bruges, men er ikke efterlignet");
        let desc = con1 & 2 != 0;
        let (ash, bsh) = (con0 >> 12, con1 >> 12);
        let (ifill, efill) = (con1 & 8 != 0, con1 & 0x10 != 0);
        let step: i32 = if desc { -2 } else { 2 };
        // 0x50 A, 0x4c B, 0x48 C, 0x54 D; modulo 0x64, 0x62, 0x60, 0x66
        let mut p = [self.ptr(0x050), self.ptr(0x04c), self.ptr(0x048), self.ptr(0x054)].map(|x| x & !1);
        let m = [0x064, 0x062, 0x060, 0x066].map(|r| (self.reg(r) & !1) as i16 as i32);
        let used = [con0 & 0x800 != 0, con0 & 0x400 != 0, con0 & 0x200 != 0, con0 & 0x100 != 0];
        let (mut aold, mut bold) = (0u16, 0u16);
        let (mut adat, mut bdat, mut cdat) = (self.reg(0x074), self.reg(0x072), self.reg(0x070));
        let (afwm, alwm) = (self.reg(0x044), self.reg(0x046));
        for _ in 0..h {
            let mut carry = con1 & 4 != 0;
            for x in 0..w {
                if used[0] { adat = self.word(p[0]); p[0] = p[0].wrapping_add_signed(step) }
                if used[1] { bdat = self.word(p[1]); p[1] = p[1].wrapping_add_signed(step) }
                if used[2] { cdat = self.word(p[2]); p[2] = p[2].wrapping_add_signed(step) }
                let mut a = adat;
                if x == 0 { a &= afwm }
                if x == w - 1 { a &= alwm }
                let sh = |new: u16, old: u16, s: u16| -> u16 {
                    if desc { ((((new as u32) << 16 | old as u32) << s) >> 16) as u16 }
                    else { (((old as u32) << 16 | new as u32) >> s) as u16 }
                };
                let (av, bv) = (sh(a, aold, ash), sh(bdat, bold, bsh));
                aold = a;
                bold = bdat;
                let mut d = 0u16;
                for term in 0..8 {
                    if con0 & (1 << term) != 0 {
                        d |= (if term & 4 != 0 { av } else { !av })
                            & (if term & 2 != 0 { bv } else { !bv })
                            & (if term & 1 != 0 { cdat } else { !cdat });
                    }
                }
                if ifill || efill {
                    let mut out = 0;
                    for bit in 0..16 {
                        let b = d >> bit & 1 != 0;
                        let o = if efill { carry ^ b } else { carry | b };
                        out |= (o as u16) << bit;
                        carry ^= b;
                    }
                    d = out;
                }
                if used[3] { self.set_word(p[3], d); p[3] = p[3].wrapping_add_signed(step) }
            }
            for i in 0..4 {
                if used[i] {
                    p[i] = p[i].wrapping_add_signed(if desc { -m[i] } else { m[i] });
                }
            }
        }
        for (i, r) in [0x050, 0x04c, 0x048, 0x054].into_iter().enumerate() {
            self.custom[r >> 1] = (p[i] >> 16) as u16;
            self.custom[(r + 2) >> 1] = p[i] as u16;
        }
        let channels = used.iter().filter(|u| **u).count().max(1) as u32;
        // 4 cpu-cykler pr. ord og kanal; bitplanerne stjaeler desuden tid.
        self.blit_cycles += h * w * channels * 5;
    }

    fn picture(&mut self) -> Picture {
        // kobberlisten saetter bitplanpegerne hver ramme
        if self.dmacon & 0x280 == 0x280 {
            let mut at = self.ptr(0x080);
            for _ in 0..512 {
                let (a, b) = (self.word(at), self.word(at + 2));
                at += 4;
                if a == 0xffff && b == 0xfffe { break }
                if a & 1 == 0 {
                    let r = (a & 0x1fe) as u32;
                    self.custom[(r >> 1) as usize] = b;
                }
            }
        }
        let mut colors = [0u16; 32];
        for (i, c) in colors.iter_mut().enumerate() {
            *c = self.reg(0x180 + 2 * i as u32) & 0xfff;
        }
        let mut pix = vec![0u8; W * H];
        let con0 = self.reg(0x100);
        let planes = (con0 >> 12 & 7) as usize;
        if planes > 0 && self.dmacon & 0x300 == 0x300 {
            assert!(con0 & 0x8c00 == 0 && planes <= 5, "uventet skaermtilstand {con0:04x}");
            let (ddfstrt, ddfstop) = (self.reg(0x092) as i32, self.reg(0x094) as i32);
            let words = (ddfstop - ddfstrt) / 8 + 1;
            let skip = (0x38 - ddfstrt) * 2;
            let con = self.reg(0x102);
            let mut ptr: [u32; 5] = core::array::from_fn(|p| self.ptr(0x0e0 + 4 * p as u32) & !1);
            for y in 0..H {
                for p in 0..planes {
                    let delay = (if p & 1 == 0 { con & 15 } else { con >> 4 & 15 }) as i32;
                    for x in 0..W {
                        let bit = x as i32 + skip - delay;
                        if bit >= 0 && bit < words * 16 {
                            let v = self.word(ptr[p] + (bit as u32 / 16) * 2);
                            pix[y * W + x] |= ((v >> (15 - bit % 16) & 1) as u8) << p;
                        }
                    }
                    let m = self.reg(if p & 1 == 0 { 0x108 } else { 0x10a }) & !1;
                    ptr[p] = ptr[p].wrapping_add_signed(words * 2 + m as i16 as i32);
                }
            }
        }
        Picture { pix, colors }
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
            0xff
        } else {
            0
        }
    }
    fn read_word(&mut self, a: u32) -> u16 {
        if a & 0xff_f000 == 0xdf_f000 {
            self.custom_read(a & 0x1fe)
        } else {
            (self.read_byte(a) as u16) << 8 | self.read_byte(a + 1) as u16
        }
    }
    fn read_long(&mut self, a: u32) -> u32 {
        (self.read_word(a) as u32) << 16 | self.read_word(a + 2) as u32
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
        self.write_word(a + 2, v as u16);
    }
}

pub struct Amiga {
    cpu: CpuCore,
    bus: Bus,
    data: Folder,
    /// Ledige stykker (adresse, laengde).
    free: Vec<(u32, u32)>,
    open: Vec<Option<(Vec<u8>, usize)>>,
    locks: Vec<String>,
    pub frame: u32,
    pub done: bool,
    pub sounds: Vec<Sound>,
    /// Filer, programmet har hentet, med den ramme det skete i.
    pub loads: Vec<(u32, String)>,
    last_audio: [(u16, u16); 4],
    frame_done: u32,
}

impl Amiga {
    pub fn new(data: Folder) -> Result<Amiga, String> {
        let exe = data.read("l2intro").map_err(|e| e.to_string())?;
        let mut bus = Bus {
            ram: vec![0; RAM],
            custom: [0; 256],
            dmacon: 0,
            intena: 0,
            intreq: 0,
            clock: 0,
            blit_cycles: 0,
            started: 0,
            stopped: 0,
        };
        let end = load_hunks(&exe, &mut bus.ram, BASE)?;
        bus.write_long(4, EXEC);
        let stack = 0xf000;
        bus.write_long(stack - 4, EXIT);
        bus.write_long(0, stack - 4);
        bus.write_long(4 + 0x1000, 0);
        let mut cpu = CpuCore::new();
        cpu.set_cpu_type(CpuType::M68000);
        cpu.reset(&mut bus);
        bus.write_long(4, EXEC);
        cpu.set_sr(0x2000);
        cpu.dar[15] = stack - 4;
        cpu.pc = BASE;
        cpu.invalidate_prefetch();
        // argumentlinjen (a0): en tom linje, altsaa start fra harddisk
        bus.ram[0xf100] = b'\n';
        cpu.dar[8] = 0xf100;
        cpu.dar[0] = 1;
        let free = vec![((end + 0xffff) & !0xffff, RAM as u32 - ((end + 0xffff) & !0xffff) - 0x100)];
        Ok(Amiga {
            cpu,
            bus,
            data,
            free,
            open: Vec::new(),
            locks: Vec::new(),
            frame: 0,
            done: false,
            sounds: Vec::new(),
            loads: Vec::new(),
            last_audio: [(0, 0); 4],
            frame_done: 0,
        })
    }

    pub fn pc(&self) -> u32 {
        self.cpu.pc.wrapping_sub(BASE)
    }

    /// Koerer en PAL-ramme (1/50 s) og giver skaermen ved billedets start.
    pub fn run_frame(&mut self) -> Result<Picture, String> {
        let mut picture = None;
        self.bus.intreq |= 0x20; // VERTB
        self.bus.clock = self.frame_done;
        while self.bus.clock < LINES * LINE_CYCLES && !self.done {
            if picture.is_none() && self.bus.clock >= 0x2c * LINE_CYCLES {
                picture = Some(self.bus.picture());
            }
            let pending = self.bus.intena & self.bus.intreq;
            let level = if self.bus.intena & 0x4000 == 0 {
                0
            } else if pending & 0x780 != 0 {
                4
            } else if pending & 0x70 != 0 {
                3
            } else {
                0
            };
            self.cpu.set_irq(level);
            let pc = self.cpu.pc;
            if (EXIT..DOS + 0x100).contains(&pc) {
                if pc == EXIT {
                    self.done = true;
                    break;
                }
                self.library(pc)?;
                self.cpu.pc = self.bus.read_long(self.cpu.dar[15]);
                self.cpu.dar[15] += 4;
                self.cpu.invalidate_prefetch();
                self.bus.clock += 100;
                continue;
            }
            match self.cpu.step(&mut self.bus) {
                StepResult::Ok { cycles } => self.bus.clock += cycles.max(4) as u32,
                other => return Err(format!("68000 stoppede ved {:05x}: {other:?}", pc.wrapping_sub(BASE))),
            }
            self.bus.clock += std::mem::take(&mut self.bus.blit_cycles);
            if self.bus.started | self.bus.stopped != 0 {
                self.audio_dma();
            }
        }
        self.frame_done = self.bus.clock.saturating_sub(LINES * LINE_CYCLES);
        self.audio_changes();
        self.frame += 1;
        Ok(match picture {
            Some(p) => p,
            None => self.bus.picture(),
        })
    }

    fn audio_dma(&mut self) {
        for ch in 0..4u32 {
            let base = 0x0a0 + ch * 16;
            if self.bus.stopped & (1 << ch) != 0 {
                self.sounds.push(Sound { frame: self.frame, ch: ch as u8, words: 0, period: 0, volume: 0, data: Default::default(), looped: false });
            }
            if self.bus.started & (1 << ch) != 0 {
                let (period, volume) = (self.bus.reg(base + 6), self.bus.reg(base + 8) & 0x7f);
                let (at, words) = (self.bus.ptr(base), self.bus.reg(base + 4));
                let from = (at as usize).min(RAM);
                let data = self.bus.ram[from..(from + 2 * words as usize).min(RAM)].iter().map(|&b| b as i8).collect();
                self.sounds.push(Sound {
                    data: std::sync::Arc::new(data),
                    looped: false,
                    frame: self.frame,
                    ch: ch as u8,
                    words,
                    period,
                    volume,
                });
                self.last_audio[ch as usize] = (period, volume);
                self.bus.intreq |= 0x80 << ch;
            }
        }
        self.bus.started = 0;
        self.bus.stopped = 0;
    }

    fn audio_changes(&mut self) {
        for ch in 0..4u32 {
            let base = 0x0a0 + ch * 16;
            let now = (self.bus.reg(base + 6), self.bus.reg(base + 8) & 0x7f);
            // en lyd, der lige er startet: gentages den, staar laengden stadig til hele samplet
            let words = self.bus.reg(base + 4);
            if let Some(s) = self.sounds.iter_mut().rev().find(|s| s.ch == ch as u8 && s.words > 0) {
                if s.frame == self.frame {
                    s.looped = words > 1;
                }
            }
            if self.bus.dmacon & (1 << ch) != 0 && now != self.last_audio[ch as usize] {
                self.last_audio[ch as usize] = now;
                self.sounds.push(Sound { frame: self.frame, ch: ch as u8, words: 0, period: now.0, volume: now.1, data: Default::default(), looped: false });
            }
        }
    }

    fn alloc(&mut self, size: u32) -> u32 {
        let size = (size + 15) & !7;
        for f in &mut self.free {
            if f.1 >= size {
                let at = f.0;
                f.0 += size;
                f.1 -= size;
                return at;
            }
        }
        0
    }

    fn release(&mut self, at: u32, size: u32) {
        let size = (size + 15) & !7;
        self.free.push((at, size));
        self.free.sort();
        let mut out: Vec<(u32, u32)> = Vec::new();
        for &(a, n) in &self.free {
            match out.last_mut() {
                Some(l) if l.0 + l.1 == a => l.1 += n,
                _ if n > 0 => out.push((a, n)),
                _ => {}
            }
        }
        self.free = out;
    }

    fn name(&self, at: u32) -> String {
        let s = &self.bus.ram[at as usize..];
        let s = &s[..s.iter().position(|&c| c == 0).unwrap_or(0)];
        let s = String::from_utf8_lossy(s);
        s.rsplit(['/', ':']).next().unwrap_or("").to_string()
    }

    fn file(&mut self, name: &str) -> Result<Vec<u8>, String> {
        self.data.read(&format!("Data/{name}")).map_err(|e| e.to_string())
    }

    fn library(&mut self, pc: u32) -> Result<(), String> {
        let d = |cpu: &CpuCore, i: usize| cpu.dar[i];
        let ret = if pc <= EXEC + 0x100 {
            match EXEC as i32 - pc as i32 {
                0x198 => DOS,
                0x19e => 0,
                0xc6 => {
                    let n = d(&self.cpu, 0);
                    let at = self.alloc(n);
                    if at != 0 {
                        self.bus.ram[at as usize..(at + n) as usize].fill(0);
                    }
                    at
                }
                0xd2 => {
                    self.release(self.cpu.dar[9], d(&self.cpu, 0));
                    0
                }
                n => return Err(format!("ukendt Exec-kald -${n:x}")),
            }
        } else {
            match DOS as i32 - pc as i32 {
                0x54 => {
                    let name = self.name(d(&self.cpu, 1));
                    self.locks.push(name);
                    self.locks.len() as u32
                }
                0x66 => {
                    let name = self.locks[d(&self.cpu, 1) as usize - 1].clone();
                    let size = self.file(&name)?.len() as u32;
                    self.bus.write_long(d(&self.cpu, 2) + 124, size);
                    1
                }
                0x5a | 0x24 => 0,
                0x1e => {
                    let name = self.name(d(&self.cpu, 1));
                    let data = self.file(&name)?;
                    self.loads.push((self.frame, name));
                    self.open.push(Some((data, 0)));
                    // programmet regner med, at Open ogsaa lader haandtaget staa i d1 (Kickstart 1.3)
                    self.cpu.dar[1] = self.open.len() as u32;
                    self.open.len() as u32
                }
                0x2a => {
                    let (handle, to, len) = (d(&self.cpu, 1) as usize - 1, d(&self.cpu, 2), d(&self.cpu, 3));
                    let (data, pos) = self.open[handle].as_mut().ok_or("lukket fil")?;
                    let n = (data.len() - *pos).min(len as usize);
                    self.bus.ram[to as usize..to as usize + n].copy_from_slice(&data[*pos..*pos + n]);
                    *pos += n;
                    n as u32
                }
                n => return Err(format!("ukendt DOS-kald -${n:x}")),
            }
        };
        self.cpu.dar[0] = ret;
        Ok(())
    }
}

/// Laegger en hunk-fil i hukommelsen fra `base` og retter dens adresser; giver slutadressen.
fn load_hunks(d: &[u8], ram: &mut [u8], base: u32) -> Result<u32, String> {
    let mut p = 0usize;
    let mut next = || -> Option<u32> {
        let v = u32::from_be_bytes(d.get(p..p + 4)?.try_into().ok()?);
        p += 4;
        Some(v)
    };
    let bad = || "l2intro er ikke en Amiga-programfil".to_string();
    let mut get = || next().ok_or_else(bad);
    if get()? != 0x3f3 || get()? != 0 {
        return Err(bad());
    }
    let n = get()?;
    get()?;
    get()?;
    let mut starts = Vec::new();
    let mut at = base;
    for _ in 0..n.min(16) {
        let size = (get()? & 0x3fff_ffff) * 4;
        starts.push(at);
        at = at.checked_add(size).filter(|&e| (e as usize) < ram.len()).ok_or_else(bad)?;
    }
    let end = at;
    let mut hunk = 0usize;
    let mut i = 0usize;
    while let Ok(t) = get() {
        match t & 0x3fff_ffff {
            0x3e9 | 0x3ea => {
                hunk = i;
                i += 1;
                let len = get()? as usize * 4;
                let mut to = *starts.get(hunk).ok_or_else(bad)? as usize;
                for _ in 0..len / 4 {
                    ram.get_mut(to..to + 4).ok_or_else(bad)?.copy_from_slice(&get()?.to_be_bytes());
                    to += 4;
                }
            }
            0x3eb => {
                hunk = i;
                i += 1;
                get()?;
            }
            0x3ec => loop {
                let count = get()?;
                if count == 0 {
                    break;
                }
                let target = *starts.get(get()? as usize).ok_or_else(bad)?;
                for _ in 0..count {
                    let o = (starts[hunk] + get()?) as usize;
                    let w = ram.get_mut(o..o + 4).ok_or_else(bad)?;
                    let v = u32::from_be_bytes(w.try_into().unwrap()).wrapping_add(target);
                    w.copy_from_slice(&v.to_be_bytes());
                }
            },
            0x3f2 => {}
            _ => return Err(bad()),
        }
    }
    Ok(end)
}
