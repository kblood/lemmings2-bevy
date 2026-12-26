//! Sound effects: three files of concatenated `FORM 8SVX`. See `FORMATS-AUDIO.md` section 1.

use crate::{Result, be32, iff::Form, program::Program, source::Source};
use crate::prelude::*;

/// PAL colour clock; Paula plays at clock / period.
pub const PAULA_CLOCK: f64 = 3_546_895.0;

const NOTES: u32 = 0x38690;
const PERIODS: u32 = 0x14432;

#[derive(Clone, Debug, Default)]
pub struct Effect {
    /// Playback rate the program uses, not the one in the file.
    pub rate: u32,
    pub samples: Vec<i8>,
}

/// Effects by sound id; missing ids are empty.
pub fn load(src: &dyn Source, prog: &Program) -> Result<Vec<Effect>> {
    let mut out = vec![Effect::default(); 64];
    for (file, first) in [("soundfx/l2basicfx", 1), ("soundfx/L2ExtendedFX", 20), ("l2extendedfx2", 54)] {
        let d = src.load(file)?;
        let (mut p, mut id) = (0, first);
        while d.get(p..p + 4) == Some(b"FORM") && id < out.len() {
            let body = Form::parse(&d[p..])?.chunk(b"BODY")?.data.iter().map(|&b| b as i8).collect();
            let note = prog.u8(NOTES + id as u32).max(1) as usize;
            let period = prog.u16(PERIODS + 2 * (note - 1) as u32).max(113);
            out[id] = Effect { rate: ((PAULA_CLOCK / period as f64) + 0.5) as u32, samples: body };
            p += 8 + be32(&d, p + 4)? as usize;
            id += 1;
        }
    }
    Ok(out)
}
