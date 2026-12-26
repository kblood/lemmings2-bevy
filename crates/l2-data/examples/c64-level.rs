//! Gør Classic-banerne (stub 0) til en binær blob, som C-programmet loader ind i REU'en:
//! `cargo run -p l2-data --example c64-level -- build/levels.bin`. Filen har en lille header
//! (magic + antal baner) og herefter banerne i rækkefølge. Pr. bane, alt i little-endian:
//! cols, rows, ntile, nplace (u16); skills 8 x u16; counts 8 x u8; minutes, seconds, gold_loss
//! (i8); release_rate (u16); de seks scroll-værdier sx, sy, nx, ny, mx, my (i16); fliserne
//! (ntile x 32 u16); cellerne som flisindeks (cols*rows u16); flag pr. celle (u8: 1=ikke-fast,
//! 2=musik, 4=stål; REDRAW droppes because ved nulstilling tegnes alle celler igen);
//! placeringerne (nplace x 5 i16: kind, x, y, across, down); titlen (u8-længde + tekst).
use l2_data::source::Source;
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
    let mut level0: Vec<u8> = Vec::new();
    let mut levels: Vec<Level> = (0..120).map(|i| Level::load(&p, i).unwrap()).collect();
    levels.retain(|l| l.style == 0);
    out.extend_from_slice(&b"L2".to_vec()); // magic, til checksum senere
    out.extend_from_slice(&(levels.len() as u16).to_le_bytes());
    for (n, lv) in levels.iter().enumerate() {
        println!("level {} skills {:?} counts {:?}", n, lv.skills, lv.counts);
        let rec_start = out.len();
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
        if n == 0 {
            level0 = out[rec_start..].to_vec();
            // RLE-variant til 6502: cellerne som loeb i stedet for raw
            // (rodata er dyrt paa C64; PLAN-C64 runde 27).
            let u16at = |b: &[u8], o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
            let cols = u16at(&level0, 0) as usize;
            let rows = u16at(&level0, 2) as usize;
            let ntile = u16at(&level0, 4) as usize;
            let cs = 49 + ntile * 64;
            let mut rle: Vec<u8> = Vec::new();
            rle.extend_from_slice(&level0[..cs]);
            let idxs: Vec<u16> = (0..cols * rows).map(|k| u16at(&level0, cs + k * 2)).collect();
            let flgs: Vec<u8> = level0[cs + cols * rows * 2..cs + cols * rows * 3].to_vec();
            let mut i = 0;
            while i < idxs.len() {
                let mut j = i;
                while j + 1 < idxs.len() && idxs[j + 1] == idxs[i] {
                    j += 1;
                }
                rle.extend_from_slice(&((j - i + 1) as u16).to_le_bytes());
                rle.extend_from_slice(&idxs[i].to_le_bytes());
                i = j + 1;
            }
            i = 0;
            while i < flgs.len() {
                let mut j = i;
                while j + 1 < flgs.len() && flgs[j + 1] == flgs[i] {
                    j += 1;
                }
                // loeb kan vaere over 255: del op, taellet er u8
                let mut k = i;
                while k <= j {
                    let e = core::cmp::min(j, k + 254);
                    rle.push((e - k + 1) as u8);
                    rle.push(flgs[i]);
                    k = e + 1;
                }
                i = j + 1;
            }
            rle.extend_from_slice(&level0[cs + cols * rows * 3..]);
            std::fs::create_dir_all("c64/rs/src/data").unwrap();
            std::fs::write("/tmp/l2rle.rle", &rle).unwrap();
            std::fs::write("c64/rs/src/data/level0.lz", &l2_data::lz::lz_pack(&rle)).unwrap();
            println!("level0.lz: {} byte (rle {} mod blob {})", std::fs::metadata("c64/rs/src/data/level0.lz").unwrap().len(), rle.len(), level0.len());
        }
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

    // Filer til 6502-craten (gitignoreret: ingen spildata i git):
    // astyle.dat, bane 0 som blob, og de 32 programbyte walk-only koerslen
    // laaser (PLAN-C64 runde 23-25).
    let dir = "c64/rs/src/data";
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(format!("{dir}/astyle.dat"), src.load("classic/astyle.dat").unwrap()).unwrap();
    std::fs::write(format!("{dir}/level0.bin"), &level0).unwrap();
    let mut prog = Vec::new();
    for (base, len) in [(0xB54Cu32, 16usize), (0xBA4Cu32, 16)] {
        prog.extend_from_slice(&(base as u16).to_le_bytes());
        prog.extend_from_slice(&(len as u16).to_le_bytes());
        prog.extend_from_slice(&p.bytes(base, len).unwrap());
    }
    std::fs::write(format!("{dir}/prog.bin"), &prog).unwrap();
    println!("{dir}: astyle.dat, level0.bin ({} byte), prog.bin ({} byte)", level0.len(), prog.len());
}