//! skriver Lemmings-figurene som talgitter, så C64-skyggen kan laves af dem: `cargo run -p l2-data --example c64-art [UDGANG]`.
//! Hvert billede er farvenumrene 0-31, én pr. pixel, fra `alemms.comp`.

use l2_data::{program::Program, source::{find_folder, Source}};
use std::io::Write;

fn main() {
    let src = find_folder().expect("spillets filer (L2_DATA)");
    let p = Program::load(&src).unwrap();
    let anims = l2_data::gfx::lemmings(&src.load("alemms.comp").unwrap()).unwrap();
    let out: Vec<u8> = std::env::args().nth(1).map(|f| f.into_bytes()).unwrap_or_default();
    let mut w = std::io::stdout();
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