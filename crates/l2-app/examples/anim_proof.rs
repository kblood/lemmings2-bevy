//! Compares what is drawn with pictures of the original, pixel by pixel:
//!
//!     node tools/oracle_pictures.mjs raw FOLDER NAME...
//!     cargo run --release -p l2-app --example anim_proof -- compare FOLDER
//!     cargo run --release -p l2-app --example anim_proof -- sheet FOLDER OUT.png X Y W H N[,N...] [NAME...]
//!
//! `sheet` writes the named scenes as a PNG file: a column per picture number, and for each scene the
//! original's row above ours. X Y W H is the part of the 320x160 view to show. The files contain
//! original pictures: keep them out of the repository.

#[path = "../tests/pictures/replay.rs"]
mod replay;

use l2_app::canvas::W;
use l2_data::gfx::rgb;
use replay::{Studio, int, list};
use serde_json::Value;
use std::{fs::{self, File}, io::BufWriter, path::{Path, PathBuf}};

const SIZE: usize = W * 160;

/// Name, level, whether it is a pose, and the entry of the plan.
fn entries(studio: &Studio) -> Vec<(String, usize, bool, &Value)> {
    let level = |v: &Value| int(&v["level"]) as usize;
    let poses = list(&studio.plan["poses"]).iter().map(|p| (format!("state {:x} {}", int(&p["state"]), int(&p["dir"])), level(p), true, p));
    let scenes = list(&studio.plan["scenes"]).iter().map(|s| (s["name"].as_str().unwrap().to_owned(), level(s), false, s));
    poses.chain(scenes).collect()
}

fn file(dir: &Path, name: &str) -> PathBuf {
    dir.join(name.replace(' ', "_")).with_extension("raw")
}

fn ours(studio: &Studio, pose: bool, v: &Value) -> Vec<(Vec<u8>, String)> {
    let mut out = Vec::new();
    if pose {
        studio.pose(v, |f, i| out.push((i.px, format!("frame {f}"))));
    } else {
        studio.scene(v, |pass, sim, i| {
            // Where the lemmings stand on the screen.
            let near = |l: &&l2_sim::Lem| !l.gone() && (sim.scroll.0..sim.scroll.0 + 340).contains(&l.x) && sim.lems.len() < 12;
            let text = |l: &l2_sim::Lem| format!(" [{:x}/{} dir {} at ({}, {})]", l.state, l.frame, l.dir, l.x - 16 - sim.scroll.0, l.y - 16 - sim.scroll.1);
            out.push((i.px, format!("pass {pass}{}", sim.lems.iter().filter(near).map(text).collect::<String>())));
        });
    }
    out
}

fn compare(studio: &Studio, dir: &Path) {
    for (name, _, pose, v) in entries(studio) {
        let Ok(raw) = fs::read(file(dir, &name)) else { continue };
        let ours = ours(studio, pose, v);
        let mut bad = 0;
        for (want, (have, what)) in raw.chunks(SIZE).zip(&ours) {
            let d: Vec<usize> = (0..SIZE).filter(|&i| want[i] != have[i]).collect();
            if d.is_empty() {
                continue;
            }
            bad += 1;
            if bad <= 4 {
                let (x0, x1) = (d.iter().map(|i| i % W).min().unwrap(), d.iter().map(|i| i % W).max().unwrap());
                println!("{name}, {what}: {} pixels in ({x0}, {})-({x1}, {})", d.len(), d[0] / W, d[d.len() - 1] / W);
                if bad == 1 {
                    let row = |p: &[u8], y: usize| (x0..=x1.min(x0 + 40)).map(|x| [b'.', b'0' + p[y * W + x]][(p[y * W + x] != 0) as usize] as char).collect::<String>();
                    for y in d[0] / W..=(d[d.len() - 1] / W).min(d[0] / W + 24) {
                        println!("  {} | {}", row(want, y), row(have, y));
                    }
                }
            }
        }
        println!("{name}: {bad} of {} pictures differ", ours.len());
    }
}

fn sheet(studio: &Studio, dir: &Path, args: &[String]) {
    const ZOOM: usize = 4;
    const GAP: usize = 3;
    let n: Vec<usize> = args[1..5].iter().map(|v| v.parse().unwrap()).collect();
    let [x0, y0, w, h] = n[..] else { unreachable!() };
    let at: Vec<usize> = args[5].split(',').map(|v| v.parse().unwrap()).collect();
    let all = entries(studio);
    let (cw, ch) = (w * ZOOM + GAP, h * ZOOM + GAP);
    let (width, height) = (cw * at.len(), ch * 2 * (args.len() - 6));
    let mut px = vec![90u8; width * height * 3];
    for (row, name) in args[6..].iter().enumerate() {
        let (_, level, pose, v) = all.iter().find(|e| e.0 == *name).unwrap_or_else(|| panic!("no scene {name:?}"));
        let raw = fs::read(file(dir, name)).unwrap();
        let ours = ours(studio, *pose, v);
        let mut colours = studio.colours(*level).map(rgb);
        // The built ground has colour 1, that of the lemmings' clothes; the background gets a grey.
        colours[0] = [40, 40, 48];
        for (col, &k) in at.iter().enumerate() {
            for (half, p) in [raw.get(k * SIZE..(k + 1) * SIZE), ours.get(k).map(|o| &o.0[..])].into_iter().enumerate() {
                let Some(p) = p else { continue };
                for (y, x) in (0..h * ZOOM).flat_map(|y| (0..w * ZOOM).map(move |x| (y, x))) {
                    let to = ((row * 2 + half) * ch + y) * width + col * cw + x;
                    px[to * 3..to * 3 + 3].copy_from_slice(&colours[p[(y0 + y / ZOOM) * W + x0 + x / ZOOM] as usize & 15]);
                }
            }
        }
    }
    let mut e = png::Encoder::new(BufWriter::new(File::create(&args[0]).unwrap()), width as u32, height as u32);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&px).unwrap();
    println!("{}", args[0]);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let studio = Studio::new();
    match args.first().map(String::as_str) {
        Some("compare") if args.len() == 2 => compare(&studio, Path::new(&args[1])),
        Some("sheet") if args.len() > 8 => sheet(&studio, Path::new(&args[1]), &args[2..]),
        _ => panic!("anim_proof compare FOLDER | sheet FOLDER OUT.png X Y W H N[,N...] NAME..."),
    }
}
