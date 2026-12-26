//! The five bitplanes - four picture planes and one solid - behind one API.
//!
//! On the PC (and in tests) the planes are one `Vec<u16>`, as they always
//! were. On the 6502 they cannot fit in 64 KB of RAM (5 * 15744 words =
//! 157 KB), so every word access goes through the REU instead; see PLAN-C64
//! rounds 10, 17, 19 and 20 for the memory map.

use crate::terrain::PLANE;

/// Word offset of plane `p` at pixel-word `at`.
#[inline]
pub fn word_at(p: usize, at: usize) -> usize
{
    p * PLANE + at
}

#[cfg(not(target_pointer_width = "16"))]
#[derive(Clone, PartialEq)]
pub struct Planes
{
    words: Vec<u16>,
}

#[cfg(target_pointer_width = "16")]
#[derive(Clone, PartialEq)]
pub struct Planes;

#[cfg(not(target_pointer_width = "16"))]
impl Planes
{
    pub fn new() -> Self
    {
        Self { words: vec![0; 5 * PLANE] }
    }

    #[inline]
    pub fn read(&self, i: usize) -> u16
    {
        self.words.get(i).copied().unwrap_or(0)
    }

    #[inline]
    pub fn write(&mut self, i: usize, v: u16)
    {
        if let Some(w) = self.words.get_mut(i) {
            *w = v;
        }
    }

    #[inline]
    pub fn update(&mut self, i: usize, f: impl FnOnce(u16) -> u16)
    {
        if let Some(w) = self.words.get_mut(i) {
            *w = f(*w);
        }
    }

    pub fn fill(&mut self, v: u16)
    {
        self.words.iter_mut().for_each(|w| *w = v);
    }

    pub fn copy_to(&self, dst: &mut [u16], from: usize, n: usize)
    {
        let src = &self.words[from..from + n];
        dst[..n].copy_from_slice(src);
    }

    pub fn owned_slice(&self, from: usize, n: usize) -> Vec<u16>
    {
        self.words[from..from + n].to_vec()
    }
}

/* ---- The 6502: every word lives in the REU ---- */

#[cfg(target_pointer_width = "16")]
mod reu
{
    pub const STASH: u8 = 0x90;
    pub const FETCH: u8 = 0x91;

    static BARRIER: u8 = 0;

    #[inline]
    pub unsafe fn fence()
    {
        core::ptr::read_volatile(&BARRIER);
    }

    #[inline]
    pub unsafe fn transfer(cmd: u8, c64: *const u8, addr: u32, len: u16)
    {
        core::ptr::write_volatile(0xDF02 as *mut u16, c64 as u16);
        core::ptr::write_volatile(0xDF04 as *mut u16, addr as u16);
        core::ptr::write_volatile(0xDF06 as *mut u8, (addr >> 16) as u8);
        core::ptr::write_volatile(0xDF07 as *mut u16, len);
        core::ptr::write_volatile(0xDF0A as *mut u8, 0);
        fence();
        core::ptr::write_volatile(0xDF01 as *mut u8, cmd);
        fence();
    }
}

#[cfg(target_pointer_width = "16")]
impl Planes
{
    pub fn new() -> Self
    {
        Self
    }

    /// REU byte address of word `i` (the planes start at 0 of the REU).
    #[inline]
    fn addr(i: usize) -> u32
    {
        (i as u32) * 2
    }

    pub fn read(&self, i: usize) -> u16
    {
        unsafe {
            let mut w = 0u16;
            reu::transfer(reu::FETCH, &mut w as *mut u16 as *const u8, Self::addr(i), 2);
            w
        }
    }

    pub fn write(&mut self, i: usize, v: u16)
    {
        unsafe {
            reu::transfer(reu::STASH, &v as *const u16 as *const u8, Self::addr(i), 2);
        }
    }

    pub fn update(&mut self, i: usize, f: impl FnOnce(u16) -> u16)
    {
        let v = self.read(i);
        self.write(i, f(v));
    }

    pub fn fill(&mut self, v: u16)
    {
        for i in 0..5 * PLANE {
            self.write(i, v);
        }
    }

    pub fn copy_to(&self, dst: &mut [u16], from: usize, n: usize)
    {
        unsafe {
            reu::transfer(reu::FETCH, dst.as_mut_ptr() as *const u8, Self::addr(from), (n as u16) * 2);
        }
    }

    pub fn owned_slice(&self, from: usize, n: usize) -> Vec<u16>
    {
        let mut v = vec![0u16; n];
        self.copy_to(&mut v, from, n);
        v
    }
}