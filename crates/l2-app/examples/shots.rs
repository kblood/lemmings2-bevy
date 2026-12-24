//! Plays through the screens without a window and saves pictures: `shots OUT_FOLDER`.

use l2_app::{canvas::{H, W}, front::{Front, Key, Pad, Place}, save::Forgetful};
use l2_data::{program::Program, source::find_folder};
use l2_sim::Button;
use std::{fs::File, io::BufWriter, path::PathBuf, sync::Arc};

struct Shooter {
    front: Front,
    out: PathBuf,
    mouse: (i16, i16),
}

impl Shooter {
    fn wait(&mut self, ticks: usize) {
        for _ in 0..ticks {
            self.front.tick(&Pad { mouse: self.mouse, ..Default::default() });
        }
    }

    fn click(&mut self, x: i16, y: i16) {
        self.mouse = (x, y);
        self.front.tick(&Pad { mouse: self.mouse, left: true, ..Default::default() });
        self.wait(70);
    }

    fn key(&mut self, k: Key) {
        self.front.tick(&Pad { mouse: self.mouse, keys: vec![k], ..Default::default() });
        self.wait(8);
    }

    fn save(&mut self, name: &str) {
        let path = self.out.join(name).with_extension("png");
        let mut e = png::Encoder::new(BufWriter::new(File::create(&path).unwrap()), W as u32 * 2, H as u32 * 2);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        let px = self.front.canvas.rgba();
        let mut big = Vec::with_capacity(px.len() * 4);
        for y in 0..H * 2 {
            for x in 0..W * 2 {
                let at = (y / 2 * W + x / 2) * 4;
                big.extend_from_slice(&px[at..at + 4]);
            }
        }
        e.write_header().unwrap().write_image_data(&big).unwrap();
        println!("{} ({:?})", path.display(), self.front.place());
    }
}

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("shots OUT_FOLDER"));
    std::fs::create_dir_all(&out).unwrap();
    let src = Arc::new(find_folder().expect("the game's folder (L2_DATA)"));
    let prog = Arc::new(Program::load(&*src).unwrap());
    let front = Front::new(src, prog, Box::new(Forgetful::default())).unwrap();
    let mut s = Shooter { front, out, mouse: (160, 100) };

    s.wait(60);
    s.save("01-main");
    s.click(30, 150);
    s.wait(200);
    s.save("02-map");
    // The Classic tribe lies to the lower right of the middle.
    s.click(300, 100);
    s.wait(40);
    s.save("03-preview");
    s.click(20, 100);
    assert_eq!(s.front.place(), Place::Level);
    s.wait(400);
    s.save("04-level");
    s.key(Key::Level(Button::Skill(1)));
    s.wait(400);
    s.save("05-level-later");

    // A result without playing: the counts are set, then the player gives up.
    for (name, saved) in [("06-gold", 60), ("07-silver", 45), ("08-bronze", 10), ("09-none", 0)] {
        s.front.jump(0).unwrap();
        s.wait(200);
        s.front.sim_mut().unwrap().saved = saved;
        s.key(Key::Leave);
        s.wait(200);
        s.save(name);
    }
    s.front.jump(0).unwrap();
    s.wait(8);
    s.key(Key::Leave);
    s.wait(150);
    s.click(200, 160);
    assert_eq!(s.front.place(), Place::Main);
    s.click(150, 185);
    s.wait(40);
    for i in 0..5 {
        s.click(i * 64 + 16, 30);
    }
    s.save("10-practice");
    for i in 0..3 {
        s.click(i * 64 + 16, 60);
    }
    s.wait(10);
    s.save("11-practice-tribe");
    s.click(100, 180);
    s.wait(300);
    s.save("12-practice-level");

    for tribe in 0..12 {
        s.front.jump(tribe * 10 + 1).unwrap();
        s.mouse = (160, 80);
        s.wait(700);
        s.save(&format!("20-tribe-{tribe:02}"));
    }
}
