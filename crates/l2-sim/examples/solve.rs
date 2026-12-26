//! Looks for a way to save lemmings with `solve LEVEL SECONDS [TERRAIN]`.
//! Prints the best plan as (pass, lemming, skill slot).

use l2_data::{level::Level, program::Program, source::find_folder};
use l2_sim::{Assets, Input, Sim};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

type Plan = Vec<(usize, usize, usize)>;

const DIGGER: u16 = 17;
const CLIMBER: u16 = 18;
const BUILDER: u16 = 19;
const BASHER: u16 = 20;
const MINER: u16 = 21;

/// Follow one pathfinder. A walker on its bridge can take over at the far wall.
fn terrain_plan(start: &Sim, exits: &[(i32, i32)]) -> Plan {
    let mut s = start.clone();
    let mut plan = Plan::new();
    let mut leader = 0;
    for pass in 0..2500 {
        if s.over {
            break;
        }
        if let Some(l) = s.lems.get(leader).filter(|l| !l.gone())
            && let Some(&(ex, ey)) = exits
                .iter()
                .min_by_key(|&&(x, y)| (x - i32::from(l.x)).abs() + (y - i32::from(l.y)).abs())
        {
            let (x, y) = (ex as i16, ey as i16);
            if let Some((id, skill)) = next_skill(&s, leader, x, y)
                && let Some(slot) = s.level.skills.iter().position(|&n| n == skill)
                && s.counts[slot] > 0
                && s.assign(id, slot)
            {
                plan.push((pass, id, slot));
                leader = id;
            }
        }
        s.pass(&Input::default());
    }
    plan
}

fn next_skill(s: &Sim, leader: usize, ex: i16, ey: i16) -> Option<(usize, u16)> {
    let lead = &s.lems[leader];
    for (id, l) in s.lems.iter().enumerate() {
        if l.gone() || l.state != 0 || (ex - l.x).signum() != l.dir {
            continue;
        }
        let (x, y, d) = (l.x, l.y, l.dir);
        let ahead = |n: i16| x + n * d;
        if !(0..s.cols as i16 * 16).contains(&ahead(6))
            || y < 7
            || y + 32 >= s.level.rows as i16 * 8
        {
            continue;
        }
        let steel = |x, y| s.cell(x, y) & l2_sim::terrain::STEEL != 0;
        // Mine down from the bridge lip when the exit is below the wall.
        if lead.state == BUILDER as i16
            && (2..=6).contains(&((lead.x - x) * d))
            && (lead.y - y).abs() <= 4
            && y + 12 < ey
            && s.solid(ahead(6), y - 6)
            && !steel(ahead(6), y - 6)
        {
            return Some((id, MINER));
        }
        if id != leader {
            continue;
        }
        // Dig through thin floors only if the next landing is in reach.
        if (ex - x).abs() > 24
            && y + 12 < ey
            && !steel(x, y)
            && s.solid(x, y)
            && (1..=16).any(|h| !s.solid(x, y + h))
            && (17..=32).any(|h| s.solid(x, y + h))
        {
            return Some((id, DIGGER));
        }
        if s.solid(ahead(5), y - 7) {
            return Some((
                id,
                if steel(ahead(5), y - 7) {
                    CLIMBER
                } else {
                    BASHER
                },
            ));
        }
        // Stop extending a bridge once we can drop onto the exit platform.
        if !(0..10).any(|h| s.solid(ahead(4), y + h))
            && !(y.max(ey - 6)..=ey).any(|h| s.solid(ahead(4), h))
        {
            return Some((id, BUILDER));
        }
    }
    None
}

/// Saved lemmings, and how near any lemming came to an exit.
fn play(start: &Sim, exits: &[(i32, i32)], plan: &Plan) -> (usize, i32) {
    let mut near = i32::MAX;
    let mut s = start.clone();
    let mut pass = 0;
    while !s.over && pass < 2500 {
        for &(_, id, slot) in plan.iter().filter(|p| p.0 == pass) {
            s.assign(id, slot);
        }
        s.pass(&Input::default());
        pass += 1;
        for l in s.lems.iter().filter(|l| !l.gone() && pass % 4 == 0) {
            for e in exits {
                near = near.min((l.x as i32 - e.0).abs() + (l.y as i32 - e.1).abs());
            }
        }
    }
    (s.saved, -near)
}

fn main() {
    let args: Vec<usize> = std::env::args()
        .skip(1)
        .map(|a| a.parse().unwrap())
        .collect();
    let src = find_folder().expect("the game's folder (L2_DATA)");
    let prog = Arc::new(Program::load(&src).unwrap());
    let level = Arc::new(Level::load(&prog, args[0]).unwrap());
    let start = Sim::new(
        Arc::new(Assets::load(&src, prog, level.style).unwrap()),
        level,
        60,
    );
    // Cells of liquid kind 0 are the exits.
    let exits: Vec<_> = (0..start.cells.len())
        .filter(|&i| {
            start.cells.get(i).unwrap_or(0) & 0x1800 == 0x1000
                && start.cells.get(i).unwrap_or(0) >> 22 & 63 == 0
        })
        .map(|i| {
            (
                (i % start.cols * 16 + 8) as i32,
                (i / start.cols * 8 + 4) as i32,
            )
        })
        .collect();
    let until = Instant::now() + Duration::from_secs(args[1] as u64);
    // Replay the terrain seed without any automatic assignments. Mode 0
    // retains the original random search. Stop once silver is proven.
    let terrain = args.get(2).copied().unwrap_or(1) == 1;
    let seed = if terrain {
        terrain_plan(&start, &exits)
    } else {
        Vec::new()
    };
    let score = play(&start, &exits, &seed);
    let best = Mutex::new((score, 1usize, seed));
    let solved = |saved| {
        terrain
            && matches!(
                l2_sim::medal(start.total, saved, start.level.gold_loss),
                l2_sim::Medal::Gold | l2_sim::Medal::Silver
            )
    };
    let threads = std::thread::available_parallelism().map_or(4, |n| (n.get() / 2).max(1));
    std::thread::scope(|scope| {
        if solved(score.0) {
            return;
        }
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
                    if terrain && solved(best.lock().unwrap().0.0) {
                        break;
                    }
                    // Most tries change the best plan so far a little.
                    let mut plan = if random(8) != 0 {
                        best.lock().unwrap().2.clone()
                    } else {
                        Vec::new()
                    };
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
                        let id = if plan.is_empty() || random(4) == 0 {
                            random(6)
                        } else {
                            plan[random(plan.len())].1
                        };
                        plan.push((50 + random(1800), id, random(8)));
                    }
                    plan.sort();
                    let score = play(start, exits, &plan);
                    let mut b = best.lock().unwrap();
                    b.1 += 1;
                    if score > b.0 || score == b.0 && plan.len() <= b.2.len() + 1 && plan.len() < 12
                    {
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
    println!(
        "level {}: {saved}/{total} saved, medal {m:?}, nearest {near}, {tries} tries, plan {plan:?}",
        args[0],
        total = start.total
    );
}
