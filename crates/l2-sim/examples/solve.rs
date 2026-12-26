//! Looks for a way to save lemmings by giving random skills at random times: `solve LEVEL SECONDS`.
//! Prints the best plan as (pass, lemming, skill slot).

use l2_data::{level::Level, program::Program, source::find_folder};
use l2_sim::{Assets, Input, Sim};
use std::{sync::{Arc, Mutex}, time::{Duration, Instant}};

type Plan = Vec<(usize, usize, usize)>;

/// Saved lemmings, and how near any lemming came to an exit.
fn play(start: &Sim, exits: &[(i32, i32)], plan: &Plan, heur: bool) -> (usize, i32) {
    let mut near = i32::MAX;
    let mut s = start.clone();
    let mut pass = 0;
    // Stuck-heuristik (PLAN-C64 runde 57): en lem der staar stille i 10
    // pass proever at bruge et af de tilgaengelige skills.
    let mut lastx = vec![i16::MAX; 64];
    let mut lasty = vec![i16::MAX; 64];
    let mut stuck = vec![0u16; 64];
    while !s.over && pass < 2500 {
        for &(_, id, slot) in plan.iter().filter(|p| p.0 == pass) {
            s.assign(id, slot);
        }
        s.pass(&Input::default());
        pass += 1;
        if heur {
            for id in 0..64 {
                let Some(l) = s.lems.get(id) else { continue };
                if l.gone() {
                    continue;
                }
                if l.x == lastx[id] && l.y == lasty[id] {
                    stuck[id] += 1;
                } else {
                    stuck[id] = 0;
                    lastx[id] = l.x;
                    lasty[id] = l.y;
                }
                if stuck[id] == 10 {
                    for slot in 0..8 {
                        if s.counts[slot] > 0 && s.assign(id, slot) {
                            break;
                        }
                    }
                    stuck[id] = 0;
                }
            }
        }
        for l in s.lems.iter().filter(|l| !l.gone() && pass % 4 == 0) {
            for e in exits {
                near = near.min((l.x as i32 - e.0).abs() + (l.y as i32 - e.1).abs());
            }
        }
    }
    (s.saved, -near)
}

fn main() {
    let args: Vec<usize> = std::env::args().skip(1).map(|a| a.parse().unwrap()).collect();
    let src = find_folder().expect("the game's folder (L2_DATA)");
    let prog = Arc::new(Program::load(&src).unwrap());
    let level = Arc::new(Level::load(&prog, args[0]).unwrap());
    let start = Sim::new(Arc::new(Assets::load(&src, prog, level.style).unwrap()), level, 60);
    // Cells of liquid kind 0 are the exits.
    let exits: Vec<_> = (0..start.cells.len())
        .filter(|&i| start.cells.get(i).unwrap_or(0) & 0x1800 == 0x1000 && start.cells.get(i).unwrap_or(0) >> 22 & 63 == 0)
        .map(|i| ((i % start.cols * 16 + 8) as i32, (i / start.cols * 8 + 4) as i32))
        .collect();
    for y in (40..170).step_by(4){println!("{y:3} {}",(120..320).step_by(2).map(|x|if start.solid(x,y){'#'}else{' '}).collect::<String>());}
    let mut s=start.clone();
    let mut leader=0;
    for p in 0..2500 {
      if leader==0 && p>=460 {if let Some(id)=s.lems.iter().position(|l| !l.gone() && l.state==0 && l.dir==1 && l.x==170 && l.y<115){leader=id;}}
      if let Some(l)=s.lems.get(leader) {if !l.gone() && l.state==0 && l.dir==1 {let x=l.x;let y=l.y; let slot=if y<110 && x<120 {7}else if x>=170 && x<205 && y<115 {6}else if s.solid(x+5,y-7){5}else if x<256 && !(0..10).any(|d|s.solid(x+4,y+d)){4}else{9};if slot<8 {println!("assign {p} {slot} {}",s.assign(leader,slot));}}}
      if let Some(l)=s.lems.get(leader){if !l.gone() && p%25==0 {println!("{p} {} {} {} {}",l.x,l.y,l.dir,l.state);}}
      s.pass(&Input::default());
    }
    println!("saved {} {:?}",s.saved,s.lems.iter().take(6).map(|l|(l.x,l.y,l.state)).collect::<Vec<_>>());
    let until = Instant::now() + Duration::from_secs(args[1] as u64);
    // Tredje argument: 0 = ren tilfældig sögning, 1 (default) = stuck-heuristik.
    let heur = args.get(2).copied().unwrap_or(1) == 1;
    let best: Mutex<((usize, i32), usize, Plan)> = Mutex::new(((0, i32::MIN), 0, Vec::new()));
    let threads = std::thread::available_parallelism().map_or(4, |n| (n.get() / 2).max(1));
    std::thread::scope(|scope| {
        for t in 0..threads {
            let (best, start, exits) = (&best, &start, &exits);
            scope.spawn(move || {
                let mut seed = 0x9e37_79b9_7f4a_7c15u64.wrapping_mul(t as u64 + 1);
                let mut random = |n: usize| {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    (seed >> 16) as usize % n
                };
                while Instant::now() < until {
                    // Most tries change the best plan so far a little.
                    let mut plan = if random(8) != 0 { best.lock().unwrap().2.clone() } else { Vec::new() };
                    if !plan.is_empty() && random(2) == 0 {
                        let i = random(plan.len());
                        plan.remove(i);
                    }
                    if !plan.is_empty() && random(2) == 0 {
                        let i = random(plan.len());
                        plan[i].0 = (plan[i].0 + random(41)).saturating_sub(20);
                    }
                    for _ in 0..random(4) {
                        // Most new steps go to a lemming that already has one.
                        let id = if plan.is_empty() || random(4) == 0 { random(6) } else { plan[random(plan.len())].1 };
                        plan.push((50 + random(1800), id, random(8)));
                    }
                    plan.sort();
                    let score = play(start, exits, &plan, heur);
                    let mut b = best.lock().unwrap();
                    b.1 += 1;
                    if score > b.0 || score == b.0 && plan.len() <= b.2.len() + 1 && plan.len() < 12 {
                        (b.0, b.2) = (score, plan);
                    }
                }
            });
        }
    });
    let ((saved, near), tries, plan) = best.into_inner().unwrap();
    // Medalmaerket-goer resultatet laeseligt som vundet/tabt (PLAN-C64
    // kriterie 71): guld/soelv er bevist loeseligt, bronze/ingen er det ikke.
    let m = l2_sim::medal(start.total, saved, start.level.gold_loss);
    println!("level {}: {saved}/{total} saved, medal {m:?}, nearest {near}, {tries} tries, plan {plan:?}",
        args[0], total = start.total);
}
