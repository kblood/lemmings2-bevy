//! Level records (`FORM L2LV`, 8648 bytes). See `LEVEL-FORMAT.md` section 3.

use crate::{Result, be32, bytes, err, iff::Form, le16, program::Program, u8_at};
use crate::prelude::*;

pub const RECORD: usize = 8648;
/// Cells in the map chunk. The map itself is columns x rows of them.
pub const CELLS: usize = 1971;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub kind: i16,
    pub x: i16,
    pub y: i16,
    pub across: i16,
    pub down: i16,
}

#[derive(Clone, Debug)]
pub struct Level {
    pub title: String,
    pub skills: [u16; 8],
    pub counts: [u8; 8],
    pub minutes: i8,
    pub seconds: i8,
    pub start_scroll: (i16, i16),
    pub min_scroll: (i16, i16),
    pub max_scroll: (i16, i16),
    /// Lemmings that may be lost for a gold medal.
    pub gold_loss: i16,
    pub release_rate: i16,
    pub style: usize,
    pub columns: usize,
    pub rows: usize,
    pub cells: Vec<u32>,
    pub placements: Vec<Placement>,
}

impl Level {
    pub fn parse(d: &[u8], prog: &Program) -> Result<Level> {
        let form = Form::parse(d)?;
        let (h, m) = (form.chunk(b"L2LH")?.data, form.chunk(b"L2MH")?.data);
        let (map, objects) = (form.chunk(b"L2MP")?.data, form.chunk(b"L2BO")?.data);
        let (style, shape) = (le16(m, 0)? as usize, le16(m, 2)? as usize);
        if style > 11 || shape > 6 {
            return err(format!("level with style {style}, shape {shape}"));
        }
        let word = |at: usize| le16(h, at).map(|v| v as i16);
        let mut skills = [0; 8];
        for (i, s) in skills.iter_mut().enumerate() {
            *s = le16(h, 0x18 + i * 2)?;
            if *s > 51 {
                return err(format!("level with skill {s}"));
            }
        }
        // Size of the map in cells of 16x8 pixels, from the program's table of shapes.
        let (columns, rows) = (prog.u16(0x1c248 + shape as u32 * 4) as usize, prog.u16(0x1c24a + shape as u32 * 4) as usize);
        if columns * rows > CELLS || columns < 22 || rows < 24 {
            return err(format!("map of {columns}x{rows} cells"));
        }
        let mut placements = Vec::new();
        for i in 0..64 {
            let w = |k: usize| le16(objects, i * 10 + k * 2).map(|v| v as i16);
            placements.push(Placement { kind: w(0)?, x: w(1)?, y: w(2)?, across: w(3)?, down: w(4)? });
        }
        Ok(Level {
            title: bytes(h, 0, 24)?.iter().map(|&c| if (32..127).contains(&c) { c as char } else { ' ' }).collect::<String>().trim().into(),
            skills,
            counts: bytes(h, 0x28, 8)?.try_into().unwrap(),
            minutes: u8_at(h, 0x30)? as i8,
            seconds: u8_at(h, 0x32)? as i8,
            start_scroll: (word(0x36)?, word(0x38)?),
            min_scroll: (word(0x3a)?, word(0x3c)?),
            max_scroll: (word(0x3e)?, word(0x40)?),
            gold_loss: word(0x42)?,
            release_rate: word(0x44)?,
            style,
            columns,
            rows,
            cells: (0..CELLS).map(|i| be32(map, i * 4)).collect::<Result<_>>()?,
            placements,
        })
    }

    /// Level 0-119 = tribe x 10 + slot, 120-123 = practice levels.
    pub fn load(prog: &Program, index: usize) -> Result<Level> {
        let bank = prog.level_bank((index / 10) as u32)?;
        Level::parse(bytes(&bank, index % 10 * RECORD, RECORD)?, prog)
    }
}
