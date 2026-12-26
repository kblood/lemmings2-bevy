//! skriver Lemmings-figurene som talgitter, så C64-skyggen kan laves af dem: `cargo run -p l2-data --example c64-art [UDGANG]`.
//! Hvert billede er farvenumrene 0-31, én pr. pixel, fra `alemms.comp`. Forude står klassens
//! 16 Amiga-farver som `#PAL r g b` (0-255), så gen.py kan reduce til de 16 C64-farver.

use l2_data::{program::Program, source::{find_folder, Source}, style::Style};
use std::io::Write;

fn main() {
    let src = find_folder().expect("spillets filer (L2_DATA)");
    let p = Program::load(&src).unwrap();
    let anims = l2_data::gfx::lemmings(&src.load("alemms.comp").unwrap()).unwrap();
    let out: Vec<u8> = std::env::args().nth(1).map(|f| f.into_bytes()).unwrap_or_default();
    let mut w = std::io::stdout();
    // klassens palet (tribe 0): 16 farver, 0RGB, som 888
    let style = Style::load(&src, 0).unwrap();
    for c in style.colours {
        let [r, g, b] = l2_data::gfx::rgb(c);
        writeln!(w.lock(), "#PAL {r} {g} {b}").unwrap();
    }
    for (id, a) in anims.iter().enumerate() {
        if a.frames.is_empty() {
            continue;
        }
        for (i, f) in a.frames.iter().enumerate() {
            writeln!(w.lock(), "# {id} {i} {}x{}", f.w, f.h).unwrap();
            for y in 0..f.h {
                let row: Vec<String> = (0..f.w).map(|x| format!("{:02x} ", f.px[y * f.w + x])).collect();
                writeln!(w.lock(), "{}", row.join("")).unwrap();
            }
        }
    }
    let _ = out;
}