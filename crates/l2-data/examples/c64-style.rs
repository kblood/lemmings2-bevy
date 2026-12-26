//! Maaler og skriver de tabeller C64-versionens Style skal bygges af:
//! objects (data + parts), anims (w, h, frames) for de graphic-id banerne
//! bruger, og sprite-taellderne. PLAN-C64 runde 25-26: astyle.dat kan ikke
//! ligge i RAM paa C64, saaledes skal stilen koeres sammen af generatorer.
//! `cargo run -p l2-data --example c64-style -- c64/build/style.bin`.
use l2_data::source::Source;
use l2_data::{level::Level, program::Program, source::find_folder, style::Style};

fn main()
{
    let src = find_folder().expect("spillets filer (L2_DATA)");
    let p = std::sync::Arc::new(Program::load(&src).unwrap());
    let style = Style::load(&src, 0).unwrap();
    let mut levels: Vec<Level> = (0..120).map(|i| Level::load(&p, i).unwrap()).collect();
    levels.retain(|l| l.style == 0);

    // Hvilke graphic-id bruger banerne? (parts i objects + hatch/lemmer-id)
    let mut used: Vec<u16> = Vec::new();
    for lv in &levels {
        for pl in &lv.placements {
            if pl.kind < 0 {
                continue;
            }
            if let Some(o) = style.objects.get(pl.kind as usize) {
                for q in &o.parts {
                    let g = (q.graphic & 0xff) as u16;
                    if !used.contains(&g) {
                        used.push(g);
                    }
                }
            }
        }
    }
    used.sort();

    let parts: usize = style.objects.iter().map(|o| o.parts.len()).sum();
    let mut anim_words = 0usize;
    for g in &used {
        if let Some(a) = style.anims.get(*g as usize) {
            anim_words += a.frames.len() * a.w * a.h;
        }
    }
    println!(
        "objects {} ({} parts), anims i brug {} af {}, anim-ord {}, sprites {}, tiles {}",
        style.objects.len(),
        parts,
        used.len(),
        style.anims.len(),
        anim_words,
        style.sprites.anims.len(),
        style.tiles.len()
    );

    // Skriv tabellerne: objects, anims (kun brugte), sprite-taellektere.
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(&(style.objects.len() as u16).to_le_bytes());
    for o in &style.objects {
        out.extend_from_slice(&o.kind.to_le_bytes());
        for v in &o.data {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&(o.parts.len() as u16).to_le_bytes());
        for q in &o.parts {
            out.extend_from_slice(&q.dx.to_le_bytes());
            out.extend_from_slice(&q.dy.to_le_bytes());
            out.extend_from_slice(&q.flags.to_le_bytes());
            out.extend_from_slice(&q.graphic.to_le_bytes());
            out.extend_from_slice(&q.bits.to_le_bytes());
        }
    }
    out.extend_from_slice(&(used.len() as u16).to_le_bytes());
    for g in &used {
        out.extend_from_slice(&g.to_le_bytes());
    }
    for g in &used {
        let a = style.anims.get(*g as usize);
        match a {
            None => out.extend_from_slice(&[0, 0, 0, 0]),
            Some(a) => {
                out.extend_from_slice(&(a.w as u16).to_le_bytes());
                out.extend_from_slice(&(a.h as u16).to_le_bytes());
                out.extend_from_slice(&(a.frames.len() as u16).to_le_bytes());
                for f in &a.frames {
                    for w in f {
                        out.extend_from_slice(&w.to_le_bytes());
                    }
                }
            }
        }
    }
    out.extend_from_slice(&(style.sprites.anims.len() as u16).to_le_bytes());
    for s in &style.sprites.anims {
        out.extend_from_slice(&(s.len() as u16).to_le_bytes());
    }
    let dst = std::env::args().nth(1).unwrap_or_else(|| "c64/build/style.bin".into());
    std::fs::write(&dst, &out).unwrap();
    std::fs::create_dir_all("c64/rs/src/data").unwrap();
    std::fs::write("c64/rs/src/data/style.lz", &l2_data::lz::lz_pack(&out)).unwrap();
    println!("{dst}: {} byte (ogsaa skrevet til c64/rs/src/data/style.bin)", out.len());
}

use std::sync::Arc;