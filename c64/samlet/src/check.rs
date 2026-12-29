//! Prøve af `expand.s` selv: koden fra billedet køres på en lille 6502 med REU for
//! alle baner og sammenlignes med datamappen (`--tjek`). Cyklusserne er 6502'erens og
//! REU'ens, uden skærmens andel.

pub struct Machine {
    pub ram: Vec<u8>,
    pub reu: Vec<u8>,
    dma: [u8; 11],
    a: u8,
    x: u8,
    y: u8,
    sp: u8,
    pc: u16,
    n: bool,
    z: bool,
    c: bool,
    v: bool,
    pub cycles: u64,
}

impl Machine {
    pub fn new(reu: Vec<u8>) -> Self {
        Machine { ram: vec![0; 65536], reu, dma: [0; 11], a: 0, x: 0, y: 0, sp: 0xff, pc: 0, n: false, z: false, c: false, v: false, cycles: 0 }
    }

    fn read(&self, at: u16) -> u8 {
        match at {
            0xdf00..=0xdf0a => self.dma[at as usize & 15],
            0xd030 | 0xd031 => 0xff,
            _ => self.ram[at as usize],
        }
    }

    fn write(&mut self, at: u16, b: u8) {
        match at {
            0xdf00..=0xdf0a => {
                self.dma[at as usize & 15] = b;
                if at == 0xdf01 && b & 0x90 == 0x90 {
                    self.transfer(b);
                }
            }
            _ => self.ram[at as usize] = b,
        }
    }

    fn transfer(&mut self, command: u8) {
        let r = &self.dma;
        let mut c64 = u16::from_le_bytes([r[2], r[3]]);
        let mut reu = u32::from_le_bytes([r[4], r[5], r[6], 0]) as usize;
        let len = match u16::from_le_bytes([r[7], r[8]]) {
            0 => 65536,
            n => n as u32,
        };
        assert_eq!(r[10], 0);
        for _ in 0..len {
            match command & 3 {
                0 => self.reu[reu] = self.ram[c64 as usize],
                1 => self.ram[c64 as usize] = self.reu[reu],
                _ => panic!("REU-kommando {command:02x}"),
            }
            c64 = c64.wrapping_add(1);
            // tæller rundt inden for 512 KB, som den oprindelige REU
            reu = reu & !0x7ffff | (reu + 1) & 0x7ffff;
        }
        self.cycles += u64::from(len);
        if command & 0x20 == 0 {
            self.dma[2..4].copy_from_slice(&c64.to_le_bytes());
            self.dma[4..7].copy_from_slice(&(reu as u32).to_le_bytes()[..3]);
            self.dma[7..9].copy_from_slice(&[1, 0]);
        }
    }

    fn next(&mut self) -> u8 {
        self.pc = self.pc.wrapping_add(1);
        self.ram[self.pc.wrapping_sub(1) as usize]
    }
    fn word(&mut self) -> u16 {
        u16::from_le_bytes([self.next(), self.next()])
    }
    fn flags(&mut self, b: u8) -> u8 {
        self.n = b & 0x80 != 0;
        self.z = b == 0;
        b
    }
    fn push(&mut self, b: u8) {
        self.ram[0x100 + self.sp as usize] = b;
        self.sp = self.sp.wrapping_sub(1);
    }
    fn pop(&mut self) -> u8 {
        self.sp = self.sp.wrapping_add(1);
        self.ram[0x100 + self.sp as usize]
    }
    fn add(&mut self, b: u8) {
        let t = u16::from(self.a) + u16::from(b) + u16::from(self.c);
        self.v = (self.a ^ t as u8) & (b ^ t as u8) & 0x80 != 0;
        self.c = t > 255;
        self.a = self.flags(t as u8);
    }
    fn compare(&mut self, r: u8, b: u8) {
        self.c = r >= b;
        self.flags(r.wrapping_sub(b));
    }

    /// Kalder rutinen med A og X; giver A.
    pub fn call(&mut self, at: u16, a: u8, x: u8) -> u8 {
        (self.a, self.x, self.pc, self.sp) = (a, x, at, 0xfd);
        self.push(0xff);
        self.push(0xfe);
        while self.pc != 0xffff {
            self.step();
        }
        self.a
    }

    fn step(&mut self) {
        let op = self.next();
        // adressen for de almindelige måder at adressere på, og cyklusserne
        let (at, cost) = match op & 0x1f {
            0x09 | 0x00 | 0x02 if op & 0x1f == 9 || op >= 0xa0 => {
                self.pc = self.pc.wrapping_add(1);
                (self.pc.wrapping_sub(1), 2)
            }
            0x04..=0x07 => (u16::from(self.next()), 3),
            0x0c..=0x0f if op != 0x4c && op != 0x6c => (self.word(), 4),
            0x11 => {
                let z = self.next();
                let base = u16::from_le_bytes([self.ram[z as usize], self.ram[z.wrapping_add(1) as usize]]);
                (base.wrapping_add(self.y.into()), 5)
            }
            0x19 => (self.word().wrapping_add(self.y.into()), 4),
            0x1c..=0x1f => (self.word().wrapping_add(if matches!(op, 0xbe) { self.y } else { self.x }.into()), 4),
            _ => (0, 2),
        };
        self.cycles += cost;
        let known = |m: &Self| m.read(at);
        match op {
            0xa9 | 0xa5 | 0xad | 0xb1 | 0xb9 | 0xbd => { let b = known(self); self.a = self.flags(b) }
            0xa2 | 0xa6 | 0xae | 0xbe => { let b = known(self); self.x = self.flags(b) }
            0xa0 | 0xa4 | 0xac | 0xbc => { let b = known(self); self.y = self.flags(b) }
            0x85 | 0x8d | 0x91 | 0x99 | 0x9d => self.write(at, self.a),
            0x86 | 0x8e => self.write(at, self.x),
            0x84 | 0x8c => self.write(at, self.y),
            0x09 | 0x05 | 0x0d => { let b = self.a | known(self); self.a = self.flags(b) }
            0x29 | 0x25 | 0x2d => { let b = self.a & known(self); self.a = self.flags(b) }
            0x49 | 0x45 | 0x4d => { let b = self.a ^ known(self); self.a = self.flags(b) }
            0x69 | 0x65 | 0x6d => { let b = known(self); self.add(b) }
            0xe9 | 0xe5 | 0xed => { let b = !known(self); self.add(b) }
            0xc9 | 0xc5 | 0xcd => { let b = known(self); self.compare(self.a, b) }
            0xe0 | 0xe4 | 0xec => { let b = known(self); self.compare(self.x, b) }
            0xc0 | 0xc4 | 0xcc => { let b = known(self); self.compare(self.y, b) }
            0x06 | 0x0e | 0x26 | 0x2e | 0xe6 | 0xee | 0xc6 | 0xce => {
                let b = known(self);
                let t = match op >> 5 {
                    0 => { self.c = b & 0x80 != 0; b << 1 }
                    1 => { let c = u8::from(self.c); self.c = b & 0x80 != 0; b << 1 | c }
                    6 => b.wrapping_sub(1),
                    _ => b.wrapping_add(1),
                };
                self.flags(t);
                self.write(at, t);
                self.cycles += 2;
            }
            0x0a => { self.c = self.a & 0x80 != 0; self.a = self.flags(self.a << 1) }
            0x2a => { let t = self.a << 1 | u8::from(self.c); self.c = self.a & 0x80 != 0; self.a = self.flags(t) }
            0xaa => self.x = self.flags(self.a),
            0xa8 => self.y = self.flags(self.a),
            0x8a => self.a = self.flags(self.x),
            0x98 => self.a = self.flags(self.y),
            0xe8 => self.x = self.flags(self.x.wrapping_add(1)),
            0xca => self.x = self.flags(self.x.wrapping_sub(1)),
            0xc8 => self.y = self.flags(self.y.wrapping_add(1)),
            0x88 => self.y = self.flags(self.y.wrapping_sub(1)),
            0x18 => self.c = false,
            0x38 => self.c = true,
            0xea => {}
            0x48 => { self.push(self.a); self.cycles += 1 }
            0x68 => { let b = self.pop(); self.a = self.flags(b); self.cycles += 2 }
            0x10 | 0x30 | 0x50 | 0x70 | 0x90 | 0xb0 | 0xd0 | 0xf0 => {
                let to = self.next() as i8;
                let flag = [self.n, self.v, self.c, self.z][usize::from(op >> 6)];
                if flag == (op & 0x20 != 0) {
                    self.pc = self.pc.wrapping_add_signed(to.into());
                    self.cycles += 1;
                }
            }
            0x4c => { self.pc = self.word(); self.cycles += 1 }
            0x20 => {
                let to = self.word();
                let back = self.pc.wrapping_sub(1).to_be_bytes();
                self.push(back[0]);
                self.push(back[1]);
                self.pc = to;
                self.cycles += 4;
            }
            0x60 => { self.pc = u16::from_le_bytes([self.pop(), self.pop()]).wrapping_add(1); self.cycles += 4 }
            _ => panic!("ukendt ordre {op:02x} på {:04x}", self.pc.wrapping_sub(1)),
        }
    }
}
