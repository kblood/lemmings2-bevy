//! Datasaettet, afspilleren (player.c) laeser. Se ../INTRO.md for formatet.

use crate::amiga::Picture;
use crate::convert::{BITMAP, BYTES, COLOR, Converter, Frame, Own, SCREEN};

/// Hver fjerde PAL-ramme: 12,5 billeder i sekundet.
pub const STEP: usize = 4;
/// Laengste stykke i een DMA; afspilleren skal naa at skifte tilstand ved rasterlinjen.
const RUN: usize = 160;
/// Huller, der hellere kopieres med, end at starte en ny DMA.
const GAP: usize = 4;

/// Hvor de 10000 byte hoerer hjemme i C64'en, for skaerm 0 og 1.
pub fn address(at: usize, buffer: usize) -> u16 {
    (match at {
        a if a < BITMAP => [0xa000, 0xe000][buffer] + a,
        a if a < COLOR => [0x8c00, 0xc000][buffer] + a - SCREEN,
        a => 0xd800 + a - COLOR,
    }) as u16
}

pub fn runs(out: &mut Vec<u8>, have: &mut [u8], want: &[u8], offset: usize, buffer: usize) {
    let mut i = 0;
    while i < want.len() {
        if have[i] == want[i] {
            i += 1;
            continue;
        }
        let mut end = i + 1;
        let mut j = end;
        while j < want.len() && j - i < RUN && j - end <= GAP {
            if have[j] != want[j] {
                end = j + 1;
            }
            j += 1;
        }
        // et stykke maa ikke gaa fra bitmap ind i skaerm-RAM
        let edge = if offset == 0 && i < BITMAP { BITMAP } else { want.len() };
        end = end.min(edge);
        out.extend_from_slice(&address(offset + i, buffer).to_le_bytes());
        out.push((end - i) as u8);
        out.extend_from_slice(&want[i..end]);
        have[i..end].copy_from_slice(&want[i..end]);
        i = end;
    }
    out.extend_from_slice(&[0, 0, 0]);
}

pub struct Set {
    pub data: Vec<u8>,
    pub pictures: usize,
    /// Til proevebilleder: (PAL-ramme, billede, farver).
    pub shown: Vec<(usize, Frame, [[u8; 3]; 16])>,
}

pub fn set(conv: &Converter, frames: &[Picture], own_colors: bool) -> Set {
    let mut shadow = [vec![0u8; COLOR], vec![0u8; COLOR]];
    let mut color = vec![0u8; BYTES - COLOR];
    let (mut last_frame, mut last_own): (Option<Frame>, Option<Own>) = (None, None);
    let (mut last_bg, mut last_hires, mut last_rgb) = (0u8, 0u32, [[0u8; 3]; 16]);
    let mut last_source: Option<&Picture> = None;
    let mut out = Set { data: Vec::new(), pictures: 0, shown: Vec::new() };
    let mut since = 0usize;
    for (n, pic) in frames.iter().enumerate().step_by(STEP) {
        if last_source == Some(pic) && n - since < 248 {
            continue;
        }
        last_source = Some(pic);
        let own = own_colors.then(|| conv.own(pic, last_own.as_ref()));
        let f = conv.convert(pic, own.as_ref(), last_frame.as_ref());
        let rgb = own.as_ref().map_or(crate::convert::C64, |o| o.rgb);
        let same = last_frame.as_ref().is_some_and(|l| l.data == f.data) && f.background == last_bg && f.hires == last_hires && rgb == last_rgb;
        if same && n - since < 248 {
            last_own = own;
            continue;
        }
        let buffer = (out.pictures + 1) & 1;
        let palette = own_colors && rgb != last_rgb;
        out.data.push((n - since).clamp(1, 255) as u8);
        out.data.push(f.background);
        out.data.extend_from_slice(&f.hires.to_le_bytes());
        out.data.push(palette as u8);
        if palette {
            out.data.extend(rgb.iter().flatten());
        }
        runs(&mut out.data, &mut shadow[buffer], &f.data[..COLOR], 0, buffer);
        // farve-RAM har kun een udgave og skal naa at blive skrevet mellem to billeder: eet stykke
        // fra foerste til sidste aendrede byte (sted, laengde, byte; laengde 0 = ingen)
        let want = &f.data[COLOR..];
        let first = (0..want.len()).find(|&i| color[i] != want[i]);
        let (at, end) = match first {
            Some(at) => (at, (at..want.len()).rev().find(|&i| color[i] != want[i]).unwrap() + 1),
            None => (0, 0),
        };
        out.data.extend_from_slice(&(address(COLOR + at, buffer)).to_le_bytes());
        out.data.extend_from_slice(&((end - at) as u16).to_le_bytes());
        out.data.extend_from_slice(&want[at..end]);
        color.copy_from_slice(want);
        since = n;
        last_bg = f.background;
        last_hires = f.hires;
        last_rgb = rgb;
        out.shown.push((n, f.clone(), rgb));
        out.pictures += 1;
        last_frame = Some(f);
        last_own = own;
    }
    out.data.push(0);
    out
}

/// Lydstroemmen: pr. ramme antal skrivninger og derefter (register, vaerdi).
pub fn sound(frames: &[Vec<(u8, u8)>]) -> Vec<u8> {
    let mut out = Vec::new();
    for f in frames {
        out.push(f.len() as u8);
        out.extend(f.iter().flat_map(|&(r, v)| [r, v]));
    }
    out
}
