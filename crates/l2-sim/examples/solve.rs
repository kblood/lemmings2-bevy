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

const FLOATER: u16 = 22;
const BOMBER: u16 = 24;
const BLOCKER: u16 = 51;

/// Coordinated openings for Classic. Keep skill numbers here, translating to
/// inventory slots only when replaying on the loaded map. Each tuple is a
/// pass, release index and skill. The simulator still scores the entire run.
fn classic_plan(level: usize, start: &Sim) -> Option<Plan> {
    let steps: &[(usize, usize, u16)] = match level {
        // Tunnel below the steel. Two short steps clear the overhang.
        // Hold the crowd until the bridge reaches the opposite bank.
        1 => &[
            (81, 0, DIGGER),
            (153, 0, BASHER),
            (375, 10, BUILDER),
            (401, 11, BUILDER),
            (425, 12, BUILDER),
            (500, 20, BLOCKER),
            (625, 12, BUILDER),
            (825, 12, BUILDER),
            (850, 20, BOMBER),
            (1099, 30, BUILDER),
        ],
        // Mine from a ramp to save bashers for the four middle walls.
        2 => &[
            (178, 0, BUILDER),
            (380, 8, MINER),
            (565, 8, BASHER),
            (760, 8, BASHER),
            (879, 8, BASHER),
            (996, 26, BASHER),
            (1219, 33, BUILDER),
            (1342, 19, MINER),
            (1430, 44, BOMBER),
            (1549, 10, BUILDER),
            (1661, 11, MINER),
        ],
        // Let one climber bridge both gaps while the others collect in
        // a pit. Turn the group against each wall only after it arrives.
        3 => &[
            (100, 1, CLIMBER),
            (182, 0, DIGGER),
            (267, 0, MINER),
            (449, 1, BUILDER),
            (880, 1, BUILDER),
            (1080, 1, BUILDER),
            (1481, 2, BLOCKER),
            (1721, 5, BLOCKER),
        ],
        // A floater builds a landing for the crowd. Drop them into the
        // blocker's pit from above, then dig and mine down the diagonal.
        4 => &[
            (104, 0, BASHER),
            (201, 0, BASHER),
            (298, 0, BASHER),
            (395, 0, BASHER),
            (492, 0, BASHER),
            (600, 0, FLOATER),
            (884, 0, BUILDER),
            (1114, 26, BUILDER),
            (1121, 25, DIGGER),
            (1202, 25, BLOCKER),
            (1398, 27, DIGGER),
            (1592, 27, MINER),
        ],
        // Route the scout down the slope. Build a landing from below
        // before the main group drops, then tunnel above the uneven floor.
        5 => &[
            (200, 2, BLOCKER),
            (201, 1, DIGGER),
            (358, 0, BLOCKER),
            (1000, 2, BOMBER),
            (1014, 1, BUILDER),
            (1200, 1, FLOATER),
            (1274, 1, BUILDER),
            (1474, 1, BUILDER),
            (1550, 1, BUILDER),
            (1995, 3, BUILDER),
            (2160, 3, BASHER),
        ],
        // A blocker turns walkers against the wall twice, triggering the
        // simulator's escape state (0x6b). Dig down on the far side.
        6 => &[
            (59, 0, MINER),
            (156, 0, BLOCKER),
            (195, 6, BUILDER),
            (243, 6, BASHER),
            (499, 9, DIGGER),
            (575, 16, BLOCKER),
            (1011, 9, BUILDER),
            (1025, 15, BASHER),
            (1049, 15, BUILDER),
            (1100, 16, BOMBER),
        ],
        // Blast a landing at the tunnel mouth, bridge onto the slope,
        // then mine under the steel ceiling.
        7 => &[
            (153, 0, BASHER),
            (372, 0, DIGGER),
            (450, 0, BOMBER),
            (803, 20, BUILDER),
            (1110, 20, BASHER),
            (1267, 20, MINER),
        ],
        // Blast through the first wall to keep the basher for the exit.
        // Hold the crowd between blockers while the scout builds back
        // to the left. Two diggers on steel stagger the final crossing.
        8 => &[
            (111, 0, BUILDER),
            (212, 5, BOMBER),
            (286, 8, BOMBER),
            (360, 11, BOMBER),
            (538, 12, DIGGER),
            (661, 12, MINER),
            (881, 12, BLOCKER),
            (900, 15, BUILDER),
            (903, 16, BLOCKER),
            (1093, 15, BUILDER),
            (1324, 15, BUILDER),
            (1517, 15, BUILDER),
            (1700, 16, BOMBER),
            (1754, 15, BLOCKER),
            (1755, 15, BOMBER),
            (1877, 28, BOMBER),
            (1930, 27, BLOCKER),
            (1946, 29, DIGGER),
            (1952, 30, DIGGER),
            (1960, 29, BLOCKER),
            (1987, 30, BUILDER),
            (2110, 30, BASHER),
            (2200, 29, BOMBER),
        ],
        // Turn the crowd against the left wall, then mine toward the exit.
        // A second bridge releases the remaining walkers.
        9 => &[
            (93, 0, DIGGER),
            (669, 0, BUILDER),
            (757, 0, BLOCKER),
            (900, 4, BLOCKER),
            (968, 2, MINER),
            (1344, 5, BUILDER),
        ],
        _ => return None,
    };
    steps
        .iter()
        .map(|&(pass, id, skill)| {
            let slot = start.skills.iter().position(|&n| n == skill)?;
            Some((pass, id, slot))
        })
        .collect()
}

/// Follow one pathfinder. A walker on its bridge can take over at the far wall.
fn terrain_plan(start: &Sim, exits: &[(i32, i32)]) -> Plan {
    let mut s = start.clone();
    let mut plan = Plan::new();
    let mut leader = 0;
    for pass in 0.. {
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
    // Both the opening and the mutations are in pass order.
    let mut steps = plan.iter().peekable();
    while !s.over {
        while let Some(&&(_, id, slot)) = steps.peek().filter(|step| step.0 == pass) {
            steps.next();
            s.assign(id, slot);
        }
        s.pass(&Input::default());
        pass += 1;
        if pass % 4 != 0 {
            continue;
        }
        for l in s.lems.iter().filter(|l| !l.gone()) {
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
        classic_plan(args[0], &start).unwrap_or_else(|| terrain_plan(&start, &exits))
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
    // Plan-dump til C64-autoplay (PLAN-C64 kriterie 70): u32 antal +
    // poster (u16 pass, u8 lemming, u8 slot) i c64/build/plan<N>.bin.
    {
        let mut bin: Vec<u8> = Vec::with_capacity(4 + plan.len() * 4);
        bin.extend_from_slice(&(plan.len() as u32).to_le_bytes());
        for (pass, id, slot) in &plan {
            bin.extend_from_slice(&(*pass as u16).to_le_bytes());
            bin.push(*id as u8);
            bin.push(*slot as u8);
        }
        let path = format!("c64/build/plan{}.bin", args[0]);
        std::fs::write(&path, bin).unwrap();
        println!("level {}: plan skrevet {} poster", args[0], plan.len());
    }
    println!(
        "level {}: {saved}/{total} saved, medal {m:?}, nearest {near}, {tries} tries, plan {plan:?}",
        args[0],
        total = start.total
    );
}

#[test]
fn classic_openings_reach_silver() {
    let Some(src) = find_folder() else {
        assert!(
            std::env::var_os("L2_ALLOW_MISSING").is_some(),
            "set L2_DATA to run the Classic replays"
        );
        return;
    };
    let prog = Arc::new(Program::load(&src).unwrap());
    for number in 1..=9 {
        let level = Arc::new(Level::load(&prog, number).unwrap());
        let assets = Arc::new(Assets::load(&src, prog.clone(), level.style).unwrap());
        let mut sim = Sim::new(assets, level, 60);
        let plan = classic_plan(number, &sim).unwrap();
        let mut elapsed = 0;
        for &(pass, id, slot) in &plan {
            while !sim.over && elapsed < pass {
                elapsed += 1;
                sim.pass(&Input::default());
            }
            assert_eq!(elapsed, pass);
            assert!(sim.assign(id, slot), "level {number}, pass {pass}");
        }
        while !sim.over {
            sim.pass(&Input::default());
        }
        assert!(
            matches!(sim.medal(), l2_sim::Medal::Gold | l2_sim::Medal::Silver),
            "level {number}: {} saved",
            sim.saved
        );
    }
}
