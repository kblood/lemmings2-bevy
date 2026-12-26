//! Prints what one lemming does with a skill in front of a wall or on level ground:
//! `trace SKILL_NAME WALL_HEIGHT PASSES [FALL]`.

use l2_data::{SKILLS, level::Level, program::Program, source::find_folder};
use l2_sim::{Assets, Input, Sim, terrain::{SOLID, PLANE}};
use std::sync::Arc;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| args.get(i).map_or(0, |a| a.parse::<usize>().unwrap());
    let src = find_folder().expect("the game's folder (L2_DATA)");
    let prog = Arc::new(Program::load(&src).unwrap());
    let level = Arc::new(Level::load(&prog, 60).unwrap());
    let assets = Arc::new(Assets::load(&src, prog, level.style).unwrap());
    let mut s = Sim::new(assets, level, 60);
    s.clear_map();
    println!("map {} x {}", s.cols * 16, s.rows * 8);
    s.fill(32, 150, 400, 40);
    s.fill(180, 150 - n(1), 100, n(1));
    let id = s.put_lemming(120, 150 - n(3) as i16, 1, if n(3) > 0 { 0x40 } else { 0 });
    if let Some(skill) = SKILLS.iter().position(|k| *k == args[0]) {
        s.pass(&Input { give: Some((id, skill as u16)), ..Default::default() });
    }
    for pass in 0..n(2) {
        let l = s.lems[id];
        let ground: u32 = s.planes.owned_slice(SOLID as u32, PLANE as u32).iter().map(|w| w.count_ones()).sum();
        println!("{pass:4} state {:02x} at {},{} dir {} count {} ground {ground}", l.state, l.x, l.y, l.dir, s.counts[0]);
        s.pass(&Input::default());
    }
}
