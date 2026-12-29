//! Pc-siden af c64/test/klik.py: tilfaeldige klik i flokken. `c64-klik BANE TRIN FROE MAPPE`
//! (bane 0-119) skriver banebilledet, klikkene og figurerne efter hvert trin.
//! Hvert andet trin klikkes der i naerheden af en figur med en af banens evner; lageret er
//! fyldt op, undtagen nu og da, hvor det er tomt. Ind imellem spilles der i hurtig fart, og 200
//! trin foer slut udloeses atombomben (kun fra 600 trin).
#[path = "common/image.rs"]
mod image;

use l2_data::{level::Level, program::Program, source::find_folder};
use l2_sim::{Assets, Button, Input, Mode, Sim};
use std::sync::Arc;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [n, passes, seed] = [0, 1, 2].map(|i| args[i].parse::<usize>().unwrap());
    let out = std::path::Path::new(&args[3]);
    let src = find_folder().expect("set L2_DATA to the game directory");
    let prog = Arc::new(Program::load(&src).unwrap());
    let level = Arc::new(Level::load(&prog, n).unwrap());
    let assets = Arc::new(Assets::load(&src, prog.clone(), level.style).unwrap());
    let mut s = Sim::new(assets, level.clone(), 60);
    let mut reu = image::build(&prog, &s);
    for state in 0..0x90 {
        reu[0x300a0 + state] = prog.u8(0x37dcc + state as u32);     // som c64-gfx
    }
    std::fs::write(out.join("level.reu"), reu).unwrap();

    let mut seed = 0x9e37_79b9u32.wrapping_mul(seed as u32 + 1) | 1;
    let mut random = move |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed >> 8) as usize % n
    };
    // Sigtets evner tager selv imod klikkene.
    let slots: Vec<usize> = (0..8).filter(|&i| !matches!(level.skills[i], 0 | 0x05 | 0x2d)).collect();
    let (mut clicks, mut trace) = (Vec::new(), Vec::new());
    let (mut x, mut y) = (level.start_scroll.0 + 16, level.start_scroll.1 + 16);
    for i in 0..passes {
        let mut input = Input::default();
        s.counts = [99; 8];
        let mut row = [0xff, 99];
        let here: Vec<_> = s.lems.iter().filter(|l| !l.gone()).map(|l| (l.x, l.y)).collect();
        let click = i % 2 == 1 && !here.is_empty();
        if click {
            let (lx, ly) = here[random(here.len())];
            x = (lx + random(17) as i16 - 8).max(0);
            y = (ly + random(19) as i16 - 14).max(0);
            s.slot = slots[random(slots.len())];
            if random(16) == 0 {
                s.counts = [0; 8];
            }
            row = [s.slot as u8, s.counts[0] as u8];
        }
        // Nu og da hurtig fart, til det naeste klik; efter trin 400 lidt laengere ad gangen.
        let quiet = i > 400 && i % 64 >= 24;
        let nuke = if passes >= 600 { passes - 200 } else { usize::MAX };
        let on_nuke = i <= nuke && nuke - i <= 2;
        // Knappen skal vaere sluppet foer det foerste af de to klik.
        // ogsaa trinnet efter: dér er knappen stadig nede fra klikket paa atombomben
        let click = click && !quiet && !(i <= nuke + 1 && nuke + 1 - i <= 4);
        if !click {
            row = [0xff, 99];
        }
        if !on_nuke && matches!(s.mode, Mode::Normal | Mode::Armed) && if quiet { i % 2 == 0 } else { i % 8 == 0 } {
            input.key = Some(Button::Fast);
        }
        // Billedet flyttes, saa stedet er over panelet.
        let (lo, hi) = (level.min_scroll, level.max_scroll);
        let to = |v: i16, lo: i16, hi: i16| v.min(hi).max(lo) & !15;
        y = y.min((hi.1 & !15) + 175);
        let view = (to(x - 176, lo.0, hi.0), to(y - 96, lo.1, hi.1));
        input.view = Some(view);
        input.mouse = (x - view.0 - 16, y - view.1 - 16);
        input.left = click;
        if on_nuke {
            // to klik paa knappen; det sidste udloeser den i trinnet
            (input.mouse, input.left) = ((296, 165), nuke - i != 1);
        }
        for v in [view.0 + 16 + input.mouse.0, view.1 + 16 + input.mouse.1, view.0, view.1] {
            clicks.extend_from_slice(&v.to_le_bytes());
        }
        clicks.extend_from_slice(&[row[0], row[1], if click { level.skills[s.slot] as u8 } else { 0 }, if s.mode == Mode::Fast { 3 } else { 1 }, 0, 0, 0, 0]);
        let (before, nuked) = (s.counts, s.nuke);
        s.pass(&input);
        // Det foerste klik kan ogsaa vaere det andet: fem trin efter et klik paa banen taeller det dobbelt.
        let flag = clicks.len() - 4;
        clicks[flag] = (s.nuke && !nuked) as u8;
        let given = s.counts != before;
        trace.extend_from_slice(&[s.over_lemming() as u8, given as u8, s.alive as u8, s.saved as u8, s.over as u8, s.lems.len() as u8, 0, 0]);
        for k in 0..100 {
            let Some(l) = s.lems.get(k) else {
                trace.extend_from_slice(&[0; 16]);
                continue;
            };
            for v in [l.x, l.y, l.dir, l.state, l.frame] {
                trace.extend_from_slice(&v.to_le_bytes());
            }
            trace.extend_from_slice(&[l.abil, l.gone() as u8, l.fuse, 0, 0, 0]);
        }
    }
    std::fs::write(out.join("klik.bin"), clicks).unwrap();
    std::fs::write(out.join("pc.klik"), trace).unwrap();
}
