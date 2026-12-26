//! Cell-feltet: `Vec<u32>` på host, én REU-blok på 6502 (PLAN-C64 runde 27).
//!
//! Bane 0 alene fylder 1968 celler = 7872 byte, og det kan ikke ligge i
//! RAM-side af 13 KB sammen med resten af Sim. På 16-bit ligger feltet i
//! REU på 0x28800 (REU-kortet er nu: planer 0x0, fliser 0x26700, celler
//! 0x28800, Mem-regioner 0x2A800, kunst 0x34800, baner 0x60000).
use crate::prelude::Vec;

/// REU-adressen for celler på 6502.
#[cfg(target_pointer_width = "16")]
pub const BASE: u32 = 0x28800;

#[cfg(target_pointer_width = "16")]
#[derive(Clone)]
pub struct Cells
{
    n: usize,
}

#[cfg(not(target_pointer_width = "16"))]
#[derive(Clone)]
pub struct Cells
{
    v: Vec<u32>,
}

impl Cells
{
    #[cfg(target_pointer_width = "16")]
    pub fn new(n: usize) -> Cells
    {
        Cells { n }
    }

    #[cfg(not(target_pointer_width = "16"))]
    pub fn new(n: usize) -> Cells
    {
        Cells { v: vec![0; n] }
    }

    /// Fra banens levels: på 6502 én samlet REU-transfer.
    pub fn from_slice(s: &[u32]) -> Cells
    {
        #[cfg(target_pointer_width = "16")]
        {
            let c = Cells { n: s.len() };
            if !s.is_empty() {
                unsafe {
                    crate::planes::reu::transfer(
                        crate::planes::reu::STASH,
                        s.as_ptr() as *const u8,
                        BASE,
                        (s.len() * 4) as u16,
                    )
                };
            }
            c
        }
        #[cfg(not(target_pointer_width = "16"))]
        {
            Cells { v: s.to_vec() }
        }
    }

    pub fn len(&self) -> usize
    {
        #[cfg(target_pointer_width = "16")]
        {
            self.n
        }
        #[cfg(not(target_pointer_width = "16"))]
        {
            self.v.len()
        }
    }

    pub fn get(&self, i: usize) -> Option<u32>
    {
        #[cfg(target_pointer_width = "16")]
        {
            if i >= self.n {
                return None;
            }
            let mut b = [0u8; 4];
            unsafe {
                crate::planes::reu::transfer(
                    crate::planes::reu::FETCH,
                    b.as_mut_ptr(),
                    BASE + (i as u32) * 4,
                    4,
                )
            };
            Some(u32::from_le_bytes(b))
        }
        #[cfg(not(target_pointer_width = "16"))]
        {
            self.v.get(i).copied()
        }
    }

    pub fn set(&mut self, i: usize, v: u32)
    {
        #[cfg(target_pointer_width = "16")]
        {
            if i < self.n {
                unsafe {
                    crate::planes::reu::transfer(
                        crate::planes::reu::STASH,
                        &v as *const u32 as *const u8,
                        BASE + (i as u32) * 4,
                        4,
                    )
                };
            }
        }
        #[cfg(not(target_pointer_width = "16"))]
        {
            if let Some(x) = self.v.get_mut(i) {
                *x = v;
            }
        }
    }

    /// Udvid feltet til `n` celler; de nye bliver nul (baner er kortere end CELLS).
    pub fn resize(&mut self, n: usize)
    {
        #[cfg(target_pointer_width = "16")]
        {
            if n > self.n {
                for i in self.n..n {
                    self.set(i, 0);
                }
                self.n = n;
            }
        }
        #[cfg(not(target_pointer_width = "16"))]
        {
            self.v.resize(n, 0);
        }
    }

    /// Læs-og-skriv i én adgang; erstatter `get_mut` med en reference.
    pub fn update(&mut self, i: usize, f: impl FnOnce(u32) -> u32)
    {
        if let Some(v) = self.get(i) {
            self.set(i, f(v));
        }
    }

    pub fn fill(&mut self, v: u32)
    {
        #[cfg(target_pointer_width = "16")]
        {
            let mut at = 0usize;
            while at < self.n {
                let n = core::cmp::min(1024, self.n - at);
                let mut b = [0u8; 4096];
                for k in 0..n {
                    b[k * 4..k * 4 + 4].copy_from_slice(&v.to_le_bytes());
                }
                unsafe {
                    crate::planes::reu::transfer(
                        crate::planes::reu::STASH,
                        b.as_ptr(),
                        BASE + (at as u32) * 4,
                        (n * 4) as u16,
                    )
                };
                at += n;
            }
        }
        #[cfg(not(target_pointer_width = "16"))]
        {
            self.v.fill(v);
        }
    }

    /// Ryd MUSIC-bitten i hele feltet (enter.rs).
    pub fn clear_music(&mut self)
    {
        for i in 0..self.len() {
            self.update(i, |c| c & !crate::terrain::MUSIC);
        }
    }

    /// Sæt en bit på én celle uden at læse hele feltet (enter.rs).
    pub fn or_at(&mut self, i: usize, bit: u32)
    {
        self.update(i, |c| c | bit);
    }

    /// Store-endian-bytes for de første `n` celler (state.rs, sporing).
    pub fn be_bytes(&self, n: usize) -> Vec<u8>
    {
        let mut out = Vec::new();
        for i in 0..n {
            if let Some(v) = self.get(i) {
                out.extend_from_slice(&v.to_be_bytes());
            }
        }
        out
    }
}