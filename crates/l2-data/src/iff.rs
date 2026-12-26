//! `FORM` containers as the game uses them: big-endian sizes and no pad bytes.

use crate::{Result, be32, bytes, err};
use crate::prelude::*;

pub struct Chunk<'a> {
    pub tag: [u8; 4],
    /// Offset of the payload from the start of the file; pointers inside the files count from there.
    pub at: usize,
    pub data: &'a [u8],
}

pub struct Form<'a> {
    pub kind: [u8; 4],
    pub chunks: Vec<Chunk<'a>>,
}

impl<'a> Form<'a> {
    pub fn parse(d: &'a [u8]) -> Result<Form<'a>> {
        if !d.starts_with(b"FORM") {
            return err("not a FORM");
        }
        let end = d.len().min(8usize.saturating_add(be32(d, 4)? as usize));
        let kind = bytes(d, 8, 4)?.try_into().unwrap();
        let (mut pos, mut chunks) = (12, Vec::new());
        while pos + 8 <= end {
            let n = be32(d, pos + 4)? as usize;
            let at = pos + 8;
            chunks.push(Chunk { tag: d[pos..pos + 4].try_into().unwrap(), at, data: &d[at..at.saturating_add(n).min(d.len())] });
            pos = at.saturating_add(n);
        }
        Ok(Form { kind, chunks })
    }

    pub fn chunk(&self, tag: &[u8; 4]) -> Result<&Chunk<'a>> {
        match self.chunks.iter().find(|c| &c.tag == tag) {
            Some(c) => Ok(c),
            None => err(format!("chunk {} missing", String::from_utf8_lossy(tag))),
        }
    }
}
