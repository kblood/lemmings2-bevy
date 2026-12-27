//! Replay solve.rs plans before movement, as in solve.rs.
use l2_data::{level::Level, program::Program, source::find_folder};
use l2_sim::{Assets, Input, Sim};
use std::sync::Arc;
fn main() {
    let n: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    let dump = std::env::args().any(|arg| arg == "--dump");
    let src = find_folder().unwrap();
    let prog = Arc::new(Program::load(&src).unwrap());
    let level = Arc::new(Level::load(&prog, n).unwrap());
    let assets = Arc::new(Assets::load(&src, prog, level.style).unwrap());
    let mut s = Sim::new(assets, level, 60);
    let data = std::fs::read(format!("c64/build/plan{n}.bin")).unwrap();
    let count = u32::from_le_bytes(data[..4].try_into().unwrap()) as usize;
    assert_eq!(data.len(), 4 + 4 * count);
    assert!(count <= 24, "plan exceeds C64 capacity");
    let mut plan = data[4..].chunks_exact(4).peekable();
    for i in 0..2400u16 {
        while let Some(e) = plan.next_if(|e| u16::from_le_bytes([e[0], e[1]]) == i) {
            assert!(s.assign(e[2] as usize, e[3] as usize));
        }
        s.pass(&Input::default());
        if dump {
            for (k, l) in s.lems.iter().enumerate().filter(|(_, l)| !l.gone()) {
                println!("{i} {k} {} {} {} {}", l.x, l.y, l.state, l.frame);
            }
            continue;
        }
        let active = s.lems.iter().filter(|l| !l.gone()).count();
        println!(
            "{i:4} {:08x} {active:2} {:2} {}",
            l2_sim::state_hash(&s),
            s.saved,
            s.over
        );
    }
    assert!(plan.next().is_none(), "unplayed plan entries");
}
