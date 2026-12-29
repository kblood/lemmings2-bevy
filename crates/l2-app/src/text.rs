//! The program's text scripts (`$f0c0`): characters with commands for place, alignment and colour.

use crate::art::Art;
use l2_data::gfx::{CLEAR, Image};

const LINE: i32 = 12;

#[derive(Clone, Copy, PartialEq)]
enum Align {
    Left,
    Centre,
    Right,
}

struct Writer<'a> {
    art: &'a Art,
    out: &'a mut Image,
    numbers: std::slice::Iter<'a, u32>,
    /// Left, top, right.
    area: [i32; 3],
    at: (i32, i32),
    align: Align,
    wrap: bool,
    colour: u8,
    /// The line's start still has to be found.
    fresh: bool,
}

/// Runs a script without its first byte (the surface). `numbers` replace the `#`s.
pub fn run(art: &Art, out: &mut Image, script: &[u8], numbers: &[u32]) {
    let area = [0, 0, out.w as i32];
    let mut w = Writer {
        art,
        out,
        numbers: numbers.iter(),
        area,
        at: (0, 0),
        align: Align::Left,
        wrap: false,
        colour: 0,
        fresh: true,
    };
    let mut i = 0;
    while let Some(&b) = script.get(i) {
        let at = i;
        let arg = |n: usize| script.get(at + n).copied().unwrap_or(0) as i32;
        if b >= 0x20 {
            i = w.text(script, i);
            continue;
        }
        i += 1 + match b {
            1 => 2,
            7 => 4,
            8 => 1,
            _ => 0,
        };
        match b {
            0 => return,
            1 => {
                w.at = (w.area[0] + arg(1), w.area[1] + arg(2));
                w.fresh = false;
            }
            4..=6 => {
                w.align = [Align::Left, Align::Centre, Align::Right][b as usize - 4];
                w.fresh |= b > 4;
            }
            7 => {
                w.area = [arg(1) * 2, arg(2) * 2, arg(3) * 2];
                (w.at, w.fresh) = ((w.area[0], w.area[1]), true);
            }
            8 => w.colour = arg(1) as u8,
            9 => w.wrap = true,
            10 => w.new_line(&script[i..]),
            11 => w.wrap = false,
            _ => {}
        }
    }
}

impl Writer<'_> {
    /// Width and length of the word at the start of `s`.
    fn word(&self, s: &[u8]) -> (i32, usize) {
        let n = s.iter().take_while(|c| **c > 0x20).count();
        let digits = |v: u32| v.to_string().bytes().map(|c| self.art.advance(c)).sum::<i32>();
        let mut numbers = self.numbers.clone();
        let width = |c: &u8| if *c == b'#' { digits(*numbers.next().unwrap_or(&0)) } else { self.art.advance(*c) };
        (s[..n].iter().map(width).sum(), n)
    }

    /// Width of the words that fit in a line; `$f2c0` counts 6 for a space.
    fn line_width(&self, mut s: &[u8]) -> i32 {
        let (mut sum, mut last) = (0, 0);
        loop {
            let (w, n) = self.word(s);
            if n == 0 {
                break;
            }
            s = &s[n..];
            s = s.strip_prefix(b" ").unwrap_or(s);
            if sum + w > self.area[2] - self.area[0] {
                break;
            }
            sum += w + 6;
            last = sum;
        }
        (last - 6).max(0)
    }

    fn start_line(&mut self, rest: &[u8]) {
        self.fresh = false;
        self.at.0 = match self.align {
            Align::Left => self.area[0],
            Align::Centre => self.area[0] + (self.area[2] - self.area[0] - self.line_width(rest)) / 2,
            Align::Right => self.area[2] - self.line_width(rest),
        };
    }

    fn new_line(&mut self, rest: &[u8]) {
        self.start_line(rest);
        self.at.1 += LINE;
    }

    /// Prints a character, or a word and its space when wrapping; the place after it.
    fn text(&mut self, s: &[u8], i: usize) -> usize {
        if self.fresh {
            self.start_line(&s[i..]);
        }
        if !self.wrap {
            self.print(s, i);
            return i + 1;
        }
        let (w, n) = self.word(&s[i..]);
        if self.at.0 + w > self.area[2] {
            self.new_line(&s[i..]);
        }
        for k in i..i + n {
            self.print(s, k);
        }
        if s.get(i + n) == Some(&b' ') {
            self.print(s, i + n);
            return i + n + 1;
        }
        i + n
    }

    fn print(&mut self, s: &[u8], i: usize) {
        if s[i] == b'#' {
            for c in self.numbers.next().unwrap_or(&0).to_string().into_bytes() {
                self.glyph(c);
            }
            return;
        }
        if !self.wrap && self.at.0 + self.art.advance(s[i]) > self.area[2] {
            self.new_line(&s[i..]);
        }
        self.glyph(s[i]);
    }

    fn glyph(&mut self, c: u8) {
        if let Some(img) = (c as usize).checked_sub(33).and_then(|n| self.art.font.get(n)) {
            let colour = self.colour << 2;
            let paint = |v| if v & 2 != 0 { v | colour } else { v };
            self.out.blit_map(img, self.at.0, self.at.1, paint);
            if self.at.0 + img.w as i32 > self.out.w as i32 {
                // The blitter goes on in the next line of the screen.
                self.out.blit_map(img, self.at.0 - self.out.w as i32, self.at.1 + 1, paint);
            }
        }
        self.at.0 += self.art.advance(c);
    }
}

/// Text in the panel's font, 8 pixels a character, on its own ground.
pub fn panel(art: &Art, out: &mut Image, x: i32, y: i32, s: &[u8]) {
    for (i, c) in s.iter().enumerate() {
        if let Some(img) = (*c as usize).checked_sub(32).and_then(|n| art.panel_font.get(n)) {
            debug_assert!(!img.px.contains(&CLEAR));
            out.blit(img, x + i as i32 * 8, y);
        }
    }
}
