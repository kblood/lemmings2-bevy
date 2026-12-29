//! Laver introen til C64 ud fra brugerens egen kopi af spillet (L2_DATA):
//!
//!   cargo run --release -- [mappe til proevebilleder] [afspiller.bin] [intro.bin]
//!
//! Uden afspiller laves kun proevebillederne. Se ../INTRO.md.

mod amiga;
mod award;
mod convert;
mod encode;
mod sound;
mod dither;
mod slut;

/// slutningens og talismanens billeder ligger et fast sted (intro.h, load.c)
const SCENE_SET: usize = 0x10000;

use amiga::{Amiga, H, Picture, W};
use std::path::{Path, PathBuf};

fn write_png(path: &Path, w: usize, h: usize, data: &[u8]) {
    let file = std::fs::File::create(path).expect("kan ikke skrive billedet");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().and_then(|mut w| w.write_image_data(data)).expect("png");
}

fn to_rgb(p: &Picture) -> Vec<u8> {
    p.pix.iter().flat_map(|&i| convert::rgb12(p.colors[i as usize])).collect()
}

/// Et ark med billederne i halv stoerrelse, fem i bredden.
fn sheet(path: &Path, pictures: &[Vec<u8>]) {
    const COLS: usize = 5;
    let (cw, ch) = (W / 2 + 2, H / 2 + 2);
    let rows = pictures.len().div_ceil(COLS);
    let mut out = vec![90u8; COLS * cw * rows * ch * 3];
    for (n, p) in pictures.iter().enumerate() {
        let (ox, oy) = (n % COLS * cw, n / COLS * ch);
        for y in 0..H / 2 {
            for x in 0..W / 2 {
                let at = ((oy + y) * COLS * cw + ox + x) * 3;
                out[at..at + 3].copy_from_slice(&p[(y * 2 * W + x * 2) * 3..][..3]);
            }
        }
    }
    write_png(path, COLS * cw, rows * ch, &out);
}

/// intro.bin: hoved (256 byte), afspiller, lyd, billeder til de faste farver, billeder med egne.
/// Tallene i hovedet er afstande fra filens start; de faste farver begynder paa et multiplum af `align`.
fn file(player: &[u8], sound: &[u8], fixed: &[u8], own: &[u8], align: usize) -> Vec<u8> {
    let mut out = vec![0u8; 256];
    out[..4].copy_from_slice(b"L2IN");
    out[4..6].copy_from_slice(&(player.len() as u16).to_le_bytes());
    out.extend_from_slice(player);
    for (at, part) in [(8, sound), (16, fixed), (24, own)] {
        out.resize(out.len().next_multiple_of(if at == 16 { align } else { 256 }), 0);
        let start = out.len() as u32;
        out[at..at + 4].copy_from_slice(&start.to_le_bytes());
        out[at + 4..at + 8].copy_from_slice(&(part.len() as u32).to_le_bytes());
        out.extend_from_slice(part);
    }
    out
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("slut") {
        let path = |n: usize| PathBuf::from(std::env::args().nth(n).expect("slut <mappe> <afspiller.bin> <slut.bin>"));
        return slut::run(&path(2), &path(3), &path(4));
    }
    if std::env::args().nth(1).as_deref() == Some("award") {
        let path = |n: usize| PathBuf::from(std::env::args().nth(n).expect("award <mappe> <afspiller.bin> <award.bin>"));
        return award::run(&path(2), &path(3), &path(4));
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = PathBuf::from(args.first().map(String::as_str).unwrap_or("../build/intro"));
    std::fs::create_dir_all(&dir).expect("udmappen");
    let folder = l2_data::source::find_folder().expect("saet L2_DATA til mappen med spillet");
    let mut amiga = Amiga::new(folder).expect("l2intro");
    let mut frames: Vec<Picture> = Vec::new();
    while !amiga.done {
        assert!(amiga.frame < 50 * 60 * 10, "introen slutter ikke (pc {:05x})", amiga.pc());
        frames.push(amiga.run_frame().unwrap_or_else(|e| panic!("ramme {}: {e}", amiga.frame)));
    }
    println!("{} rammer ({:.1} s), {} lydhaendelser", amiga.frame, amiga.frame as f32 / 50.0, amiga.sounds.len());
    for (f, n) in &amiga.loads {
        println!("  ramme {f}: {n}");
    }
    let conv = convert::Converter::new();
    let audio = sound::render(&amiga.sounds, amiga.frame);
    println!("lyd: {} rammer med skrivninger", audio.iter().filter(|f| !f.is_empty()).count());
    let audio = encode::sound(&audio);
    let fixed = encode::set(&conv, &frames, false);
    let own = encode::set(&conv, &frames, true);
    println!("faste farver: {} billeder, {} byte", fixed.pictures, fixed.data.len());
    println!("egne farver:  {} billeder, {} byte", own.pictures, own.data.len());
    println!("lyd: {} byte", audio.len());

    // proevebilleder: originalen og C64-udgaverne paa de samme tidspunkter
    let times: Vec<usize> = (0..frames.len()).step_by(150).collect();
    for (k, part) in times.chunks(25).enumerate() {
        let original: Vec<Vec<u8>> = part.iter().map(|&t| to_rgb(&frames[t])).collect();
        sheet(&dir.join(format!("amiga{k}.png")), &original);
        for (name, set) in [("fast", &fixed), ("egen", &own)] {
            let shown: Vec<Vec<u8>> = part
                .iter()
                .map(|&t| {
                    let i = set.shown.partition_point(|s| s.0 <= t).saturating_sub(1);
                    conv.show(&set.shown[i].1, &set.shown[i].2)
                })
                .collect();
            sheet(&dir.join(format!("{name}{k}.png")), &shown);
        }
    }
    // enkelte billeder i fuld stoerrelse: L2_INTRO_BILLEDER=300,750 (PAL-rammer)
    let asked = std::env::var("L2_INTRO_BILLEDER").unwrap_or_default();
    let asked = asked.split(',').filter_map(|t| t.trim().parse().ok());
    for t in (0..frames.len()).step_by(750).chain(asked).filter(|&t| t < frames.len()) {
        write_png(&dir.join(format!("amiga-{t:05}.png")), W, H, &to_rgb(&frames[t]));
        for (name, set) in [("fast", &fixed), ("egen", &own)] {
            let i = set.shown.partition_point(|s| s.0 <= t).saturating_sub(1);
            write_png(&dir.join(format!("{name}-{t:05}.png")), W, H, &conv.show(&set.shown[i].1, &set.shown[i].2));
        }
    }

    // til proeven af afspilleren (ramme.py): de viste billeder som farvenumre
    if std::env::var_os("L2_INTRO_DUMP").is_some() {
        for (name, set) in [("fast", &fixed), ("egen", &own)] {
            let mut out = Vec::new();
            for (n, f, rgb) in &set.shown {
                out.extend_from_slice(&(*n as u32).to_le_bytes());
                out.extend(rgb.iter().flatten());
                out.extend(conv.numbers(f));
            }
            std::fs::write(dir.join(format!("{name}.dump")), out).expect("dump");
        }
    }

    if let (Some(player), Some(to)) = (args.get(1), args.get(2)) {
        let player = std::fs::read(player).expect("afspilleren");
        assert!((0x1000..=0x1614).contains(&player.len()), "afspilleren er {} byte", player.len());
        let out = file(&player, &audio, &fixed.data, &own.data, 256);
        let fixed_end = u32::from_le_bytes(out[16..20].try_into().unwrap()) as usize + fixed.data.len();
        println!("{to}: {} byte; de foerste {fixed_end} (faste farver) skal kunne vaere i REU $C00000-$FFFFFF", out.len());
        assert!(fixed_end <= 0x40_0000 && out.len() - fixed_end <= 0x40_0000, "datasaettet er for stort");
        std::fs::write(to, out).expect("intro.bin");
    }
}
