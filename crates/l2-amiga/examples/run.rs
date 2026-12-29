//! Runs the intro without a window and says how it went: `run [every N frames] [folder]` writes raw RGB
//! pictures (320x200) and the sound as `intro.f32` (stereo, 44100) into the folder.

use l2_amiga::{Amiga, Picture};
use std::{sync::Arc, time::Instant};

fn main() {
    let mut args = std::env::args().skip(1);
    let every: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(0);
    let dir = args.next().unwrap_or(".".into());
    let src = l2_data::source::find_folder().expect("set L2_DATA to the game's folder");
    let mut a = Amiga::intro(Arc::new(src), 44_100).expect("l2intro");
    let (mut sound, mut slowest) = (Vec::new(), 0.0f64);
    let start = Instant::now();
    while !a.done && a.frames < 10_000 {
        let t = Instant::now();
        let p = a.frame().unwrap_or_else(|e| panic!("frame {}: {e}", a.frames));
        slowest = slowest.max(t.elapsed().as_secs_f64());
        sound.extend(a.take_sound());
        if every > 0 && a.frames.is_multiple_of(every) {
            std::fs::write(format!("{dir}/{:05}.rgb", a.frames), rgb(&p)).unwrap();
        }
    }
    let loud = sound.iter().flatten().fold(0f32, |m, v| m.max(v.abs()));
    println!("{} frames in {:.1} s, the slowest {:.1} ms; ended: {}; {} samples, up to {loud:.2}", a.frames,
        start.elapsed().as_secs_f64(), slowest * 1000.0, a.done, sound.len());
    if every > 0 {
        let bytes: Vec<u8> = sound.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
        std::fs::write(format!("{dir}/intro.f32"), bytes).unwrap();
    }
}

fn rgb(p: &Picture) -> Vec<u8> {
    p.pix.iter().flat_map(|v| l2_data::gfx::rgb(p.colours[*v as usize & 31])).collect()
}
