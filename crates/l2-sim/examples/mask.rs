use l2_data::{program::Program, source::find_folder};
use l2_sim::Assets;
use std::sync::Arc;
fn main() {
    let src = find_folder().unwrap();
    let p = Arc::new(Program::load(&src).unwrap());
    let a = Assets::load(&src, p, 1).unwrap();
    let n: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    for i in 0.. {
        let Some(f) = a.masks.frame(n, i) else { break };
        println!("frame {i} dx {} dy {} {}x{} mask {} data {}", f.dx, f.dy, f.w, f.h, f.mask.is_some(), f.data.len());
        for y in 0..f.h {
            let r = |d: &[u16]| (0..f.w / 16).map(|x| format!("{:016b}", d[y * f.w / 16 + x])).collect::<String>().replace('0', ".").replace('1', "#");
            println!("{} | {}", r(&f.data), f.mask.as_ref().map(|m| r(m)).unwrap_or_default());
        }
    }
}
