//! Gør Classic-banerne (stub 0) til en binær blob, som C-programmet loader ind i REU'en:
//! `cargo run -p l2-data --example c64-level -- build/levels.bin`. Filen har en lille header
//! (magic + antal baner) og herefter banerne i rækkefølge. Pr. bane, alt i little-endian:
//! cols, rows, ntile, nplace (u16); skills 8 x u16; counts 8 x u8; minutes, seconds, gold_loss
//! (i8); release_rate (u16); de seks scroll-værdier sx, sy, nx, ny, mx, my (i16); fliserne
//! (ntile x 32 u16); cellerne som flisindeks (cols*rows u16); flag pr. celle (u8: 1=ikke-fast,
//! 2=musik, 4=stål; REDRAW droppes because ved nulstilling tegnes alle celler igen);
//! placeringerne (nplace x 5 i16: kind, x, y, across, down); titlen (u8-længde + tekst).
use l2_data::{level::Level, program::Program, source::find_folder, style::Style};

const NOT_SOLID: u32 = 1 << 30;
const MUSIC: u32 = 1 << 29;
const STEEL: u32 = 1 << 28;

fn main() {
    let src = find_folder().expect("spillets filer (L2_DATA)");
    let p = Program::load(&src).unwrap();
    let style = Style::load(&src, 0).unwrap();
    let dst = std::env::args().nth(1).unwrap_or_else(|| "build/levels.bin".into());
    let mut out: Vec<u8> = Vec::new();
    let mut levels: Vec<Level> = (0..120).map(|i| Level::load(&p, i).unwrap()).collect();
    levels.retain(|l| l.style == 0);
    out.extend_from_slice(&b"L2".to_vec()); // magic, til checksum senere
    out.extend_from_slice(&(levels.len() as u16).to_le_bytes());
    for (n, lv) in levels.iter().enumerate() {
        // de fliser banen bruger, med numre
        let mut seen: Vec<u16> = Vec::new();
        for &c in &lv.cells {
            let t = (c & 0x3ff) as u16;
            if !seen.contains(&t) {
                seen.push(t);
            }
        }
        let idx = |t: u16| seen.iter().position(|s| *s == t).unwrap() as u16;
        let u16s = |v: &[i16]| {
            let mut b = Vec::new();
            for x in v {
                b.extend_from_slice(&x.to_le_bytes());
            }
            b
        };
        out.extend_from_slice(&(lv.columns as u16).to_le_bytes());
        out.extend_from_slice(&(lv.rows as u16).to_le_bytes());
        out.extend_from_slice(&(seen.len() as u16).to_le_bytes());
        out.extend_from_slice(&(lv.placements.len() as u16).to_le_bytes());
        for s in &lv.skills {
            out.extend_from_slice(&s.to_le_bytes());
        }
        for c in &lv.counts {
            out.push(*c);
        }
        out.push(lv.minutes as u8);
        out.push(lv.seconds as u8);
        out.push(lv.gold_loss as u8);
        out.extend_from_slice(&(lv.release_rate as u16).to_le_bytes());
        out.extend_from_slice(&u16s(&[
            lv.start_scroll.0,
            lv.start_scroll.1,
            lv.min_scroll.0,
            lv.min_scroll.1,
            lv.max_scroll.0,
            lv.max_scroll.1,
        ]));
        for t in &seen {
            for w in style.tiles[*t as usize] {
                out.extend_from_slice(&w.to_le_bytes());
            }
        }
        for c in &lv.cells {
            out.extend_from_slice(&idx((*c & 0x3ff) as u16).to_le_bytes());
        }
        for c in &lv.cells {
            let f = (c & NOT_SOLID != 0) as u8
                | ((c & MUSIC != 0) as u8) << 1
                | ((c & STEEL != 0) as u8) << 2;
            out.push(f);
        }
        for pl in &lv.placements {
            out.extend_from_slice(&u16s(&[pl.kind, pl.x, pl.y, pl.across, pl.down]));
        }
        out.push(lv.title.len().min(255) as u8);
        out.extend_from_slice(lv.title.as_bytes());
        println!(
            "bane {n}: {}x{} celler, {} fliser, {} placeringer, titel {:?}",
            lv.columns,
            lv.rows,
            seen.len(),
            lv.placements.len(),
            lv.title
        );
    }
    let size = out.len();
    std::fs::write(&dst, out).unwrap();
    println!("{dst}: {} baner, {} bytes", levels.len(), size);
}