//! Gør Classic-banerne (stub 0) til færdige tal, som 6502-reglerne kan bruge uden filer:
//! `cargo run -p l2-data --example c64-level -- build/levels.h`. Pr. bane: en liste over de
//! brugte fliser (32 ord hver), cellerne som flisindeks med fire flagbits, banens meta og
//! placeringerne. REDRAW-FLAGET droppes: ved nulstilling tegnes alle celler igen.
use l2_data::{
    level::Level,
    program::Program,
    source::{find_folder, Source},
    style::Style,
};
use std::fmt::Write;

const NOT_SOLID: u32 = 1 << 30;
const MUSIC: u32 = 1 << 29;
const STEEL: u32 = 1 << 28;

fn main() {
    let src = find_folder().expect("spillets filer (L2_DATA)");
    let p = Program::load(&src).unwrap();
    let style = Style::load(&src, 0).unwrap();
    let dst = std::env::args().nth(1).unwrap_or_else(|| "build/levels.h".into());
    let mut out = String::from(
        "/* Lavet af c64-level-eksemplet. Fliser: 32 ord pr. flise; celler: flisindeks;\n\
         \x20   flag: 1=ikke-fast, 2=musik, 4=stål. Placeringer: kind,x,y,across,down. */\n\
         typedef struct {\n\
         \x20   unsigned short cols, rows, ntile, nplace;\n\
         \x20   unsigned short skills[8];\n\
         \x20   unsigned char counts[8];\n\
         \x20   signed char minutes, seconds, gold_loss;\n\
         \x20   unsigned short release_rate;\n\
         \x20   unsigned short sx, sy, nx, ny, mx, my;\n\
         \x20   const unsigned short *tiles, *cells, *place;\n\
         \x20   const unsigned char *flags;\n\
         \x20   const char *title;\n\
         \x20} LevelMeta;\n",
    );
    let mut n = 0usize;
    for i in 0..120 {
        let lv = Level::load(&p, i).unwrap();
        if lv.style != 0 {
            continue;
        }
        // de fliser banen bruger, med numre
        let mut seen: Vec<u16> = Vec::new();
        for &c in &lv.cells {
            let t = (c & 0x3ff) as u16;
            if !seen.contains(&t) {
                seen.push(t);
            }
        }
        let idx = |t: u16| seen.iter().position(|s| *s == t).unwrap() as u16;
        let words: Vec<String> = seen
            .iter()
            .flat_map(|t| style.tiles[*t as usize].iter().map(|w| w.to_string()))
            .collect();
        let cells: Vec<String> = lv.cells.iter().map(|c| idx((*c & 0x3ff) as u16).to_string()).collect();
        let flags: Vec<String> = lv
            .cells
            .iter()
            .map(|c| {
                let f = (c & NOT_SOLID != 0) as u8
                    | ((c & MUSIC != 0) as u8) << 1
                    | ((c & STEEL != 0) as u8) << 2;
                f.to_string()
            })
            .collect();
        let place: Vec<String> = lv
            .placements
            .iter()
            .flat_map(|pl| {
                let a = [pl.kind, pl.x, pl.y, pl.across, pl.down];
                a.iter().map(|v| v.to_string()).collect::<Vec<_>>()
            })
            .collect();
        let tag = format!("LVL{n}");
        writeln!(out, "static const unsigned short {tag}_T[] = {{{}}};", words.join(",")).unwrap();
        writeln!(out, "static const unsigned short {tag}_C[] = {{{}}};", cells.join(",")).unwrap();
        writeln!(out, "static const unsigned char {tag}_F[] = {{{}}};", flags.join(",")).unwrap();
        writeln!(out, "static const short {tag}_P[] = {{{}}};", place.join(",")).unwrap();
        writeln!(
            out,
            "static const LevelMeta {tag} = {{ {}, {}, {}, {}, {{{}}}, {{{}}}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {tag}_T, {tag}_C, {tag}_P, {tag}_F, {:?} }};",
            lv.columns,
            lv.rows,
            seen.len(),
            lv.placements.len(),
            lv.skills.iter().map(|s| s.to_string()).collect::<Vec<_>>().join(","),
            lv.counts.iter().map(|s| s.to_string()).collect::<Vec<_>>().join(","),
            lv.minutes,
            lv.seconds,
            lv.gold_loss,
            lv.release_rate,
            lv.start_scroll.0,
            lv.start_scroll.1,
            lv.min_scroll.0,
            lv.min_scroll.1,
            lv.max_scroll.0,
            lv.max_scroll.1,
            lv.title
        )
        .unwrap();
        println!(
            "bane {n} (level {i}): {}x{} celler, {} fliser, {} placeringer, titel {:?}",
            lv.columns,
            lv.rows,
            seen.len(),
            lv.placements.len(),
            lv.title
        );
        n += 1;
    }
    writeln!(out, "#define LEVEL_COUNT {n}").unwrap();
    std::fs::write(&dst, out).unwrap();
    println!("{dst}: {n} baner");
}