//! As much of an Amiga as the game's intro needs. The intro is a program of its own on the user's disk
//! (`l2intro`, with its pictures, tables and samples in `Data`), and its choreography is code, so the
//! code is run: a 68000, the AmigaDOS and Exec calls it makes, interrupts, blitter, planes and sound.
//!
//! [`Amiga::intro`] starts it, [`Amiga::frame`] runs 1/50 s and gives the picture; the sound of that time
//! is in [`Amiga::take_sound`]. The same machine can call single routines of the main program, which is
//! how the tests compare this engine's screens with the original ([`Amiga::program`]).
//!
//! The timing is close, not exact: the blitter's time is estimated and disks take none.

mod chips;

pub use chips::{H, Picture, W};

use chips::{Bus, FRAME_CYCLES, LINE_CYCLES, RAM};
use l2_data::source::Source;
use m68k::{AddressBus, CpuCore, CpuType, StepResult};
use std::sync::Arc;

/// Where programs are put.
pub const BASE: u32 = 0x1_0000;
const EXIT: u32 = 0x3000;
const EXEC: u32 = 0x4000;
const DOS: u32 = 0x6000;
const STACK: u32 = 0xf000;

pub type Result<T> = std::result::Result<T, String>;

/// A routine of the main program that is answered here instead of being run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hook {
    /// Returns at once.
    Skip,
    /// Loads the file named at `a0` to `a1`, unpacked.
    Load,
    /// Waits until [`Amiga::click`] is set, and takes it.
    Click,
    /// Notes the call with the word at an offset of the program.
    Note(u32),
}

pub struct Amiga {
    cpu: CpuCore,
    bus: Bus,
    src: Arc<dyn Source>,
    /// Free pieces of memory: place and length.
    free: Vec<(u32, u32)>,
    files: Vec<(Vec<u8>, usize)>,
    locks: Vec<String>,
    /// Cycles the last frame ran too long.
    over: u32,
    pub frames: u32,
    /// The program has ended.
    pub done: bool,
    hooks: Vec<(u32, Hook)>,
    pub click: bool,
    /// Calls of [`Hook::Note`]: frame, routine and word.
    pub notes: Vec<(u32, u32, u16)>,
    /// The line at which the picture is taken.
    moment: u32,
    /// A byte set to 1 and a word counted up in every frame, as the main program's interrupt does.
    beat: Option<(u32, u32)>,
}

impl Amiga {
    fn new(src: Arc<dyn Source>, exe: &[u8], rate: u32, top: u32) -> Result<Amiga> {
        let mut bus = Bus::new(rate, top);
        let end = load_hunks(exe, &mut bus.ram, BASE).ok_or("not an Amiga program")?;
        bus.write_long(0, STACK - 4);
        let mut cpu = CpuCore::new();
        cpu.set_cpu_type(CpuType::M68000);
        cpu.reset(&mut bus);
        bus.write_long(4, EXEC);
        cpu.set_sr(0x2000);
        let start = (end + 0xffff) & !0xffff;
        Ok(Amiga {
            cpu,
            bus,
            src,
            free: vec![(start, (RAM as u32 - 0x100).saturating_sub(start))],
            files: Vec::new(),
            locks: Vec::new(),
            over: 0,
            frames: 0,
            done: false,
            hooks: Vec::new(),
            click: false,
            notes: Vec::new(),
            moment: top,
            beat: None,
        })
    }

    /// The intro, before its first frame. `rate` is that of the sound.
    pub fn intro(src: Arc<dyn Source>, rate: u32) -> Result<Amiga> {
        let exe = src.read("l2intro").map_err(|e| e.to_string())?;
        let mut a = Amiga::new(src, &exe, rate, 0x48)?;
        a.call(BASE);
        // An empty command line: started from a hard disk.
        a.bus.ram[0xf100] = b'\n';
        (a.cpu.dar[8], a.cpu.dar[0]) = (0xf100, 1);
        Ok(a)
    }

    /// The game's main program in memory, with nothing running. Offsets are those of `Program`.
    pub fn program(src: Arc<dyn Source>, rate: u32) -> Result<Amiga> {
        let exe = src.load("Lemmings2").map_err(|e| e.to_string())?;
        let mut a = Amiga::new(src, &exe, rate, 0x2c)?;
        a.cpu.dar[13] = BASE + 0x1340e;
        a.cpu.dar[14] = 0xdf_f000;
        a.done = true;
        // The program changes its colours in the first lines of a frame, which takes a while.
        a.moment = 150;
        a.beat = Some((BASE + 0x1340e + 0x1c3, BASE + 0x1340e + 0xfc));
        Ok(a)
    }

    /// The next frame begins with a call of this address; `done` is set when it returns.
    pub fn call(&mut self, at: u32) {
        self.bus.write_long(STACK - 4, EXIT);
        self.cpu.dar[15] = STACK - 4;
        self.cpu.pc = at;
        self.cpu.invalidate_prefetch();
        self.done = false;
    }

    /// Calls a routine of the main program and runs it to its end.
    pub fn run(&mut self, offset: u32) -> Result<()> {
        self.call(BASE + offset);
        for _ in 0..500 {
            if self.done {
                return Ok(());
            }
            self.frame()?;
        }
        Err(format!("{offset:x} does not return"))
    }

    pub fn hook(&mut self, offset: u32, h: Hook) {
        self.hooks.push((BASE + offset, h));
    }

    /// Writes a register of the custom chips.
    pub fn chip(&mut self, register: u32, v: u16) {
        self.bus.write_word(0xdf_f000 + register, v);
    }

    pub fn set_register(&mut self, i: usize, v: u32) {
        self.cpu.dar[i] = v;
    }

    /// Memory of the main program.
    pub fn bytes(&self, offset: u32, n: usize) -> &[u8] {
        &self.bus.ram[(BASE + offset) as usize..][..n]
    }
    pub fn poke(&mut self, offset: u32, d: &[u8]) {
        self.bus.ram[(BASE + offset) as usize..][..d.len()].copy_from_slice(d);
    }
    pub fn poke_word(&mut self, offset: u32, v: u16) {
        self.poke(offset, &v.to_be_bytes());
    }

    pub fn take_sound(&mut self) -> Vec<[f32; 2]> {
        std::mem::take(&mut self.bus.sound)
    }

    /// Runs 1/50 s and gives the picture shown in it.
    pub fn frame(&mut self) -> Result<Picture> {
        let mut picture = None;
        if let Some((flag, count)) = self.beat {
            self.bus.ram[flag as usize] = 1;
            let n = self.bus.word(count);
            self.bus.set_word(count, n.wrapping_add(1));
        }
        self.bus.intreq |= 0x20;
        self.bus.clock = self.over;
        while self.bus.clock < FRAME_CYCLES && !self.done {
            if picture.is_none() && self.bus.clock >= self.moment * LINE_CYCLES {
                picture = Some(self.bus.picture());
            }
            self.step()?;
            // Often enough that a channel's interrupt is seen in time.
            self.bus.listen(self.bus.clock);
        }
        self.over = self.bus.clock.saturating_sub(FRAME_CYCLES);
        self.bus.end_frame();
        self.frames += 1;
        if let Some(e) = self.bus.fault.take() {
            return Err(e);
        }
        Ok(picture.unwrap_or_else(|| self.bus.picture()))
    }

    fn step(&mut self) -> Result<()> {
        let pending = self.bus.intena & self.bus.intreq;
        let level = match pending {
            _ if self.bus.intena & 0x4000 == 0 => 0,
            p if p & 0x780 != 0 => 4,
            p if p & 0x70 != 0 => 3,
            _ => 0,
        };
        self.cpu.set_irq(level);
        let pc = self.cpu.pc;
        if pc == EXIT {
            self.done = true;
            return Ok(());
        }
        let hook = self.hooks.iter().find(|h| h.0 == pc).map(|h| h.1);
        if let Some(h) = hook {
            self.bus.clock += 100;
            match h {
                Hook::Click if !std::mem::take(&mut self.click) => return Ok(()),
                Hook::Skip | Hook::Click => {}
                Hook::Note(at) => self.notes.push((self.frames, pc - BASE, self.bus.word(BASE + at))),
                Hook::Load => {
                    let name = text(&self.bus.ram, self.cpu.dar[8]);
                    let name = name.strip_prefix("df0:").unwrap_or(&name);
                    let d = self.src.load(name).map_err(|e| e.to_string())?;
                    let to = self.cpu.dar[9] as usize;
                    self.bus.ram.get_mut(to..to + d.len()).ok_or("file too large")?.copy_from_slice(&d);
                }
            }
            self.give_back();
            return Ok(());
        }
        if (EXIT..DOS + 0x100).contains(&pc) {
            self.cpu.dar[0] = if pc <= EXEC { self.exec(EXEC - pc)? } else { self.dos(DOS.wrapping_sub(pc))? };
            self.give_back();
            self.bus.clock += 100;
            return Ok(());
        }
        match self.cpu.step(&mut self.bus) {
            StepResult::Ok { cycles } => self.bus.clock += cycles.max(4) as u32,
            other => return Err(format!("the 68000 stopped at {:05x}: {other:?}", pc.wrapping_sub(BASE))),
        }
        self.bus.clock += std::mem::take(&mut self.bus.blit_cycles);
        Ok(())
    }

    /// Returns from a routine that was answered here.
    fn give_back(&mut self) {
        self.cpu.pc = self.bus.read_long(self.cpu.dar[15]);
        self.cpu.dar[15] += 4;
        self.cpu.invalidate_prefetch();
    }

    /// Exec calls by the offset of their entry.
    fn exec(&mut self, call: u32) -> Result<u32> {
        let size = self.cpu.dar[0];
        Ok(match call {
            // OldOpenLibrary, CloseLibrary.
            0x198 => DOS,
            0x19e => 0,
            // AllocMem, FreeMem.
            0xc6 => {
                let at = self.alloc(size);
                if at != 0 {
                    self.bus.ram[at as usize..(at + size) as usize].fill(0);
                }
                at
            }
            0xd2 => {
                self.release(self.cpu.dar[9], size);
                0
            }
            n => return Err(format!("Exec call -${n:x} is not there")),
        })
    }

    fn dos(&mut self, call: u32) -> Result<u32> {
        let d: [u32; 4] = std::array::from_fn(|i| self.cpu.dar[i]);
        let file = |a: &Amiga, name: &str| a.src.read(&format!("Data/{name}")).map_err(|e| e.to_string());
        Ok(match call {
            // Lock and Examine: only the length is asked for.
            0x54 => {
                self.locks.push(base_name(&self.bus.ram, d[1]));
                self.locks.len() as u32
            }
            0x66 => {
                let name = self.locks.get((d[1] as usize).wrapping_sub(1)).ok_or("odd lock")?.clone();
                let size = file(self, &name)?.len() as u32;
                self.bus.write_long(d[2] + 124, size);
                1
            }
            // UnLock, Close.
            0x5a | 0x24 => 0,
            // Open.
            0x1e => {
                let name = base_name(&self.bus.ram, d[1]);
                let data = file(self, &name)?;
                self.files.push((data, 0));
                // The program relies on Kickstart 1.3 leaving the handle in d1 as well.
                self.cpu.dar[1] = self.files.len() as u32;
                self.files.len() as u32
            }
            // Read.
            0x2a => {
                let (data, at) = self.files.get_mut((d[1] as usize).wrapping_sub(1)).ok_or("odd file")?;
                let n = (data.len() - *at).min(d[3] as usize);
                let to = d[2] as usize;
                self.bus.ram.get_mut(to..to.saturating_add(n)).ok_or("read past the memory")?.copy_from_slice(&data[*at..*at + n]);
                *at += n;
                n as u32
            }
            n => return Err(format!("AmigaDOS call -${n:x} is not there")),
        })
    }

    fn alloc(&mut self, size: u32) -> u32 {
        let Some(size) = size.checked_add(15).map(|n| n & !7) else { return 0 };
        let Some(f) = self.free.iter_mut().find(|f| f.1 >= size) else { return 0 };
        let at = f.0;
        *f = (f.0 + size, f.1 - size);
        at
    }

    fn release(&mut self, at: u32, size: u32) {
        self.free.push((at, (size + 15) & !7));
        self.free.sort();
        let mut out: Vec<(u32, u32)> = Vec::new();
        for &(a, n) in self.free.iter().filter(|f| f.1 > 0) {
            match out.last_mut() {
                Some(l) if l.0 + l.1 == a => l.1 += n,
                _ => out.push((a, n)),
            }
        }
        self.free = out;
    }
}

fn text(ram: &[u8], at: u32) -> String {
    let s = ram.get(at as usize..).unwrap_or(&[]);
    s.iter().take_while(|c| **c != 0).map(|c| *c as char).collect()
}

fn base_name(ram: &[u8], at: u32) -> String {
    text(ram, at).rsplit(['/', ':']).next().unwrap_or("").to_string()
}

/// Puts a hunk file into memory from `base` on and corrects its addresses; gives the end.
fn load_hunks(d: &[u8], ram: &mut [u8], base: u32) -> Option<u32> {
    let mut at = 0;
    let mut get = || -> Option<u32> {
        at += 4;
        Some(u32::from_be_bytes(d.get(at - 4..at)?.try_into().ok()?))
    };
    if get()? != 0x3f3 || get()? != 0 {
        return None;
    }
    let n = get()?;
    get()?;
    get()?;
    let (mut starts, mut end) = (Vec::new(), base);
    for _ in 0..n {
        starts.push(end);
        end = end.checked_add((get()? & 0x3fff_ffff).checked_mul(4)?).filter(|e| (*e as usize) < ram.len())?;
    }
    let (mut hunk, mut seen) = (0, 0);
    while let Some(kind) = get() {
        match kind & 0x3fff_ffff {
            k @ 0x3e9..=0x3eb => {
                (hunk, seen) = (seen, seen + 1);
                let words = get()?;
                if k == 0x3eb {
                    continue;
                }
                let to = *starts.get(hunk)? as usize;
                for i in 0..words as usize {
                    ram.get_mut(to + i * 4..to + i * 4 + 4)?.copy_from_slice(&get()?.to_be_bytes());
                }
            }
            0x3ec => loop {
                let n = get()?;
                if n == 0 {
                    break;
                }
                let target = *starts.get(get()? as usize)?;
                for _ in 0..n {
                    let at = (*starts.get(hunk)?).checked_add(get()?)? as usize;
                    let w = ram.get_mut(at..at + 4)?;
                    let v = u32::from_be_bytes(w.try_into().ok()?).wrapping_add(target);
                    w.copy_from_slice(&v.to_be_bytes());
                }
            },
            0x3f2 => {}
            _ => return None,
        }
    }
    Some(end)
}
