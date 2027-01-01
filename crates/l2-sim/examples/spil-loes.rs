//! Finder loesninger til stammernes baner, som c64/test/spil.py kan spille
//! med rigtige klik: `spil-loes MAPPE SEKUNDER [--i-alt N] BANE...` (bane 1-120).
//! `spil-loes --tjek BANE FIL [I_ALT [FIGUR]]` spiller en plan og skriver resultatet; med
//! FIGUR foelger billedet den figur (som C64'ens demo; animeret jord tegnes kun i billedet).
//!
//! Soegningen gemmer steder i banen, som en figur er naaet til (celle, retning,
//! tilstand), og proever nye evner derfra; det bedste sted er det, der er
//! naermest udgangen. De fundne loesninger proeves med smaa forskydninger af
//! tiderne (et trin for tidligt til to for sent), og den, der taaler dem bedst,
//! gemmes i MAPPE/<bane>.plan; ligger der en plan i forvejen, skal den slaas.
//! Planen har samme form som listerne til paritet.py: `trin evne lemming`.
use l2_data::{level::Level, program::Program, source::find_folder};
use l2_sim::{Assets, Input, Sim, medal};
use std::{
    collections::HashMap,
    fmt::Write,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

/// (trin, lemming, evne)
type Plan = Vec<(usize, usize, u16)>;

/// Evner, der kraever musen (sigte, flyvning efter markoeren).
const MOUSE: [u16; 3] = [0x05, 0x25, 0x2d];

struct Random(u64);
impl Random {
    fn n(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize % n.max(1)
    }
}

/// Kan figuren faa evnen (lidt strengere end reglerne: ikke een, den har i forvejen)?
fn takes(s: &Sim, id: usize, skill: u16) -> bool {
    let Some(l) = s.lems.get(id) else { return false };
    if l.gone() || l.state as u16 == skill || skill == 0x18 && l.fuse != 0 {
        return false;
    }
    if s.a.classic() {
        if l.state == 0x5e {
            return false;
        }
        return match skill {
            0x18 => true,
            0x16 => !l.can(2),
            0x12 => !l.can(3),
            _ => matches!(l.state, 0 | 0x7b | 0x11 | 0x13..=0x15),
        };
    }
    let bit = match skill {
        0x02 => Some(0),
        0x0c => Some(1),
        0x16 => Some(2),
        0x12 => Some(3),
        0x29 => Some(4),
        0x2a => Some(5),
        0x28 => Some(6),
        0x0a => Some(7),
        _ => None,
    };
    if bit.is_some_and(|b| l.can(b)) {
        return false;
    }
    let words = 0xb104 + l.state as i32 as u32 * 8 + if skill < 32 { 4 } else { 0 };
    s.m.l(words) >> (skill & 31) & 1 != 0
}

/// Som `pick_find` i c64/pick.c (pc'ens find_hover): er der et sted at klikke, saa netop
/// den figur faar evnen? Den sidste i listen med den hoejeste rang vinder.
fn pickable(s: &Sim, id: usize) -> bool {
    let me = &s.lems[id];
    let rank = |k: usize| (s.m.b(0x37dcc + s.lems[k].state as u32) + (s.lems[k].abil != 0) as u8).min(4);
    let mine = rank(id);
    (-11..=0).any(|dy| {
        (-5..=4).any(|dx| {
            let (x, y) = (me.x + dx, me.y + dy);
            s.lems.iter().enumerate().all(|(k, l)| {
                k == id
                    || l.gone()
                    || !(-5..=4).contains(&(x - l.x))
                    || !(-11..=0).contains(&(y - l.y))
                    || rank(k) < mine
                    || rank(k) == mine && k < id
            })
        })
    })
}

/// Et trin med den tildeling, der hoerer til. Som C64'en og pc'en: figuren faar evnen
/// lige efter trinnet. `click`: kun, hvis figuren ogsaa kan rammes med et klik.
fn step(s: &mut Sim, give: Option<(usize, u16)>, click: bool) -> bool {
    step_with(s, &Input::default(), give, click)
}

fn step_with(s: &mut Sim, input: &Input, give: Option<(usize, u16)>, click: bool) -> bool {
    s.pass(input);
    let Some((id, skill)) = give else { return true };
    if click && (!takes(s, id, skill) || !pickable(s, id)) {
        return false;
    }
    let Some(slot) = s.level.skills.iter().position(|&n| n == skill) else { return false };
    s.counts[slot] > 0 && s.assign(id, slot)
}

/// Hele banen med en plan: reddede, antal tildelinger, der lykkedes, trinnet for
/// den sidste redning og banens slutning. Kan figuren ikke tage evnen, proeves
/// der igen i de naeste trin, som spil.py goer.
fn play(start: &Sim, plan: &Plan, limit: usize, click: bool) -> (usize, usize, usize, usize) {
    play_seen(start, plan, limit, click, None)
}

/// Det samme i banen selv, saa den kan ses efter bagefter (crates/l2-app/tests/demo.rs).
pub fn follow(s: &mut Sim, plan: &Plan, limit: usize, click: bool) -> (usize, usize, usize, usize) {
    run(s, plan, limit, click, None)
}

/// Billedet midt om en figur; musen bliver paa sit sted i banen (`scroll0` er banens start).
fn view_of(scroll0: (i16, i16), s: &Sim, id: usize) -> Input {
    let Some(l) = s.lems.get(id) else { return Input::default() };
    let (lo, hi) = (s.level.min_scroll, s.level.max_scroll);
    let view = ((l.x - 176).min(hi.0).max(lo.0), (l.y - 96).min(hi.1).max(lo.1));
    Input { view: Some(view), mouse: (scroll0.0 - view.0, scroll0.1 - view.1), ..Input::default() }
}

fn play_seen(start: &Sim, plan: &Plan, limit: usize, click: bool, seen: Option<usize>) -> (usize, usize, usize, usize) {
    run(&mut start.clone(), plan, limit, click, seen)
}

fn run(s: &mut Sim, plan: &Plan, limit: usize, click: bool, seen: Option<usize>) -> (usize, usize, usize, usize) {
    let scroll0 = s.scroll;
    let (mut at, mut given, mut tries, mut last, mut pass) = (0, 0, 0, 0, 0);
    while pass < limit && !s.over {
        let give = plan.get(at).filter(|p| p.0 <= pass).map(|p| (p.1, p.2));
        let before = s.saved;
        let input = seen.map_or_else(Input::default, |id| view_of(scroll0, s, id));
        let ok = step_with(s, &input, give, click);
        pass += 1;
        if give.is_some() {
            tries += 1;
            given += ok as usize;
            if ok || tries == 4 {
                (at, tries) = (at + 1, 0);
            }
        }
        if s.saved != before {
            last = pass;
        }
    }
    (s.saved, given, last, pass)
}

/// Afstande til udgangen gennem banen: luft er billig, blod jord dyrere, staal
/// meget dyrt, og opad koster mere end nedad.
fn distances(s: &Sim, exits: &[usize]) -> Vec<u32> {
    let (cols, rows) = (s.cols, s.rows);
    let cost: Vec<u32> = (0..cols * rows)
        .map(|i| {
            let (x, y) = ((i % cols * 16) as i16, (i / cols * 8) as i16);
            let solid = (0..4).filter(|k| s.solid(x + k * 4 + 2, y + 4)).count() as u32;
            let steel = s.cell(x + 8, y + 4) & l2_sim::terrain::STEEL != 0;
            2 + solid * if steel { 20 } else { 1 }
        })
        .collect();
    let mut dist = vec![u32::MAX; cols * rows];
    let mut open = std::collections::BinaryHeap::new();
    for &e in exits {
        dist[e] = 0;
        open.push(std::cmp::Reverse((0, e)));
    }
    while let Some(std::cmp::Reverse((d, i))) = open.pop() {
        if d > dist[i] {
            continue;
        }
        let (x, y) = (i % cols, i / cols);
        let mut to = |j: usize, extra: u32| {
            let n = d + cost[j] + extra;
            if n < dist[j] {
                dist[j] = n;
                open.push(std::cmp::Reverse((n, j)));
            }
        };
        if x > 0 {
            to(i - 1, 2);
        }
        if x + 1 < cols {
            to(i + 1, 2);
        }
        // baglaens: fra naboen under skal figuren op
        if y > 0 {
            to(i - cols, 0);
        }
        if y + 1 < rows {
            to(i + cols, 4);
        }
    }
    dist
}

struct Place {
    sim: Arc<Sim>,
    plan: Plan,
    pass: usize,
    focus: usize,
    dist: u32,
    tries: u32,
}

#[derive(Default)]
struct Archive {
    places: Vec<Place>,
    at: HashMap<(usize, i16, u8, usize), usize>,
    found: Vec<(usize, Plan)>,
    tries: usize,
}

fn exits(s: &Sim) -> Vec<usize> {
    (0..s.cells.len())
        .filter(|&i| {
            let c = s.cells.get(i).unwrap_or(0);
            c & 0x1800 == 0x1000 && c >> 22 & 63 == 0
        })
        .collect()
}

/// Gennemsnit af reddede, naar hver tildeling kommer fra et trin for tidligt til
/// to for sent, og det daarligste forsoeg.
fn robust(start: &Sim, plan: &Plan, tries: usize) -> (usize, usize) {
    let mut random = Random(0x1234_5678_9abc_def1);
    let mut sum = 0;
    let mut worst = usize::MAX;
    for _ in 0..tries {
        let mut p = plan.clone();
        for e in &mut p {
            e.0 = (e.0 + random.n(4)).saturating_sub(1);
        }
        p.sort();
        let (saved, ..) = play(start, &p, 6000, true);
        sum += saved;
        worst = worst.min(saved);
    }
    (sum / tries, worst)
}

fn search(few: &Sim, dist: &[u32], until: Instant, threads: usize, want: usize) -> Vec<(usize, Plan)> {
    let skills: Vec<u16> = few.level.skills.iter().copied().filter(|&k| k != 0 && !MOUSE.contains(&k)).collect();
    let cols = few.cols;
    let near = |x: i16, y: i16| dist.get((y / 8) as usize * cols + (x / 16) as usize).copied().unwrap_or(u32::MAX);
    let mut first = few.clone();
    let mut pass = 0;
    while first.lems.is_empty() && pass < 400 {
        step(&mut first, None, true);
        pass += 1;
    }
    let archive = Mutex::new(Archive::default());
    for focus in 0..2 {
        let mut sim = first.clone();
        sim.shown = Vec::new();
        archive.lock().unwrap().places.push(Place { sim: Arc::new(sim), plan: Plan::new(), pass, focus, dist: u32::MAX - 1, tries: 0 });
    }
    std::thread::scope(|scope| {
        for t in 0..threads {
            let (archive, skills, near) = (&archive, &skills, &near);
            scope.spawn(move || {
                let mut random = Random(0x9e37_79b9_7f4a_7c15u64.wrapping_mul(t as u64 + 1));
                let blank = few.shown.clone();
                while Instant::now() < until {
                    let (sim, mut plan, mut pass, mut focus);
                    {
                        let mut a = archive.lock().unwrap();
                        if a.found.len() >= want {
                            break;
                        }
                        a.tries += 1;
                        // Bedste af nogle faa tilfaeldige: taet paa og lidt proevet
                        let greedy = random.n(3) != 0;
                        let i = (0..if greedy { 12 } else { 4 })
                            .map(|_| random.n(a.places.len()))
                            .min_by_key(|&i| {
                                let p = &a.places[i];
                                let d = if greedy { p.dist.min(1 << 20) as u64 } else { 1 };
                                (d + 8) * (p.tries as u64 + 1) * (p.plan.len() as u64 + 4)
                            })
                            .unwrap();
                        let p = &mut a.places[i];
                        p.tries += 1;
                        sim = p.sim.clone();
                        (plan, pass, focus) = (p.plan.clone(), p.pass, p.focus);
                    }
                    let mut s = Sim::clone(&sim);
                    drop(sim);
                    s.shown = blank.clone();
                    if random.n(6) == 0 && s.lems.len() > 1 {
                        focus = random.n(s.lems.len());
                    }
                    for _ in 0..1 + random.n(3) {
                        let mut wait = if random.n(2) == 0 { random.n(12) } else { random.n(90) };
                        let skill = skills[random.n(skills.len())];
                        let mut gave = false;
                        let mut quiet = 0;
                        for _ in 0..260 {
                            let mut give = None;
                            if wait == 0 && !gave {
                                if s.lems.get(focus).is_none_or(|l| l.gone()) {
                                    break;
                                }
                                let slot = s.level.skills.iter().position(|&n| n == skill).unwrap();
                                if s.counts[slot] > 0 && takes(&s, focus, skill) {
                                    give = Some((focus, skill));
                                }
                            } else {
                                wait = wait.saturating_sub(1);
                            }
                            let ok = step(&mut s, give, true);
                            if let Some((id, skill)) = give {
                                if !ok {
                                    break;
                                }
                                plan.push((pass, id, skill));
                                gave = true;
                            }
                            pass += 1;
                            if s.saved > 0 {
                                let mut a = archive.lock().unwrap();
                                a.found.push((pass, plan.clone()));
                                return_to_start(&mut a, &plan);
                                quiet = 1000;
                            }
                            if s.over || quiet >= 1000 || pass > 3500 || plan.len() > 22 {
                                quiet = 1000;
                                break;
                            }
                            if pass % 4 == 0 {
                                let Some(l) = s.lems.get(focus).copied() else { continue };
                                if l.gone() {
                                    if gave {
                                        quiet = 1000;
                                        break;
                                    }
                                    continue;
                                }
                                let cell = (l.y / 8) as usize * cols + (l.x / 16) as usize;
                                let kind = match l.state {
                                    0 => 0,
                                    0x40 | 0x41 => 1,
                                    k if skills.contains(&(k as u16)) => 2 + skills.iter().position(|&n| n == k as u16).unwrap() as u8,
                                    _ => 12,
                                };
                                let key = (cell, l.dir, kind | (l.abil != 0) as u8 * 16, 0);
                                let new = {
                                    let a = archive.lock().unwrap();
                                    a.at.get(&key).map_or(a.places.len() < 9000, |&n| a.places[n].plan.len() > plan.len())
                                };
                                if !new {
                                    quiet += 1;
                                    if gave && quiet > 24 {
                                        break;
                                    }
                                    continue;
                                }
                                let shown = std::mem::take(&mut s.shown);
                                let sim = Arc::new(s.clone());
                                s.shown = shown;
                                let mut a = archive.lock().unwrap();
                                match a.at.get(&key).copied() {
                                    None => {
                                        let n = a.places.len();
                                        a.at.insert(key, n);
                                        let dist = near(l.x, l.y);
                                        a.places.push(Place { sim, plan: plan.clone(), pass, focus, dist, tries: 0 });
                                        quiet = 0;
                                    }
                                    Some(n) => {
                                        let p = &mut a.places[n];
                                        (p.sim, p.plan, p.pass, p.focus) = (sim, plan.clone(), pass, focus);
                                        p.tries /= 2;
                                        quiet = 0;
                                    }
                                }
                            }
                        }
                        if quiet >= 1000 {
                            break;
                        }
                    }
                }
            });
        }
    });
    let a = archive.into_inner().unwrap();
    let best = a.places.iter().map(|p| p.dist).min().unwrap_or(0);
    eprintln!("  {} steder, {} forsoeg, naermest {best}, {} loesninger", a.places.len(), a.tries, a.found.len());
    a.found
}

/// Efter en loesning: goer dens egne steder mindre fristende, saa den naeste bliver en anden.
fn return_to_start(a: &mut Archive, plan: &Plan) {
    for p in a.places.iter_mut().filter(|p| p.plan.len() > 1 && plan.starts_with(&p.plan)) {
        p.tries += 30;
    }
}

/// Vaek med overfloedige tildelinger, og saa smaa aendringer, der redder flere og
/// taaler forskydninger.
fn polish(full: &Sim, plan: Plan, until: Instant, random: &mut Random) -> ((usize, usize, usize), Plan) {
    let score = |p: &Plan| {
        let (saved, given, ..) = play(full, p, 6000, true);
        if saved == 0 || given != p.len() {
            return (0, 0, 0);
        }
        let (mean, worst) = robust(full, p, 8);
        (worst.min(1), mean, saved)
    };
    let mut best = (score(&plan), plan);
    let mut i = 0;
    while i < best.1.len() {
        let mut p = best.1.clone();
        p.remove(i);
        let s = score(&p);
        if s >= best.0 && s.2 > 0 {
            best = (s, p);
        } else {
            i += 1;
        }
    }
    let skills: Vec<u16> = full.level.skills.iter().copied().filter(|&k| k != 0 && !MOUSE.contains(&k)).collect();
    while Instant::now() < until && best.0.1 < full.total * 9 / 10 {
        let mut p = best.1.clone();
        if p.is_empty() {
            break;
        }
        match random.n(4) {
            0 => {
                let i = random.n(p.len());
                p[i].0 = (p[i].0 + random.n(9)).saturating_sub(4);
            }
            1 => {
                let i = random.n(p.len());
                let d = random.n(21) as isize - 10;
                for e in &mut p[i..] {
                    e.0 = e.0.saturating_add_signed(d);
                }
            }
            _ => {
                let last = p.last().unwrap().0;
                let k = skills[random.n(skills.len())];
                p.push((60 + random.n(last + 400), random.n(20), k));
            }
        }
        p.sort();
        let s = score(&p);
        if s > best.0 {
            best = (s, p);
        }
    }
    best
}

pub fn load(prog: &Arc<Program>, src: &impl l2_data::source::Source, n: usize, total: usize) -> Sim {
    let level = Arc::new(Level::load(prog, n - 1).unwrap());
    Sim::new(Arc::new(Assets::load(src, prog.clone(), level.style).unwrap()), level, total)
}

pub fn parse(text: &str) -> Plan {
    l2_sim::plan::Plan::parse(text).unwrap().steps.iter().map(|s| (s.pass, s.lemming, s.skill)).collect()
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let src = find_folder().expect("set L2_DATA to the game directory");
    let prog = Arc::new(Program::load(&src).unwrap());
    if args[0] == "--tjek" {
        let n: usize = args[1].parse().unwrap();
        let total = args.get(3).map_or(60, |a| a.parse().unwrap());
        let plan = parse(&std::fs::read_to_string(&args[2]).unwrap());
        let start = load(&prog, &src, n, total);
        // reddet, tildelinger der lykkedes, medalje, trinnet for den sidste redning, slut
        let (saved, given, last, end) = play_seen(&start, &plan, 9000, false, args.get(4).map(|a| a.parse().unwrap()));
        println!("{saved} {given} {:?} {last} {end}", medal(total, saved, start.level.gold_loss));
        return;
    }
    let mut total = 60;
    if let Some(i) = args.iter().position(|a| a == "--i-alt") {
        total = args[i + 1].parse().unwrap();
        args.drain(i..i + 2);
    }
    let out = std::path::PathBuf::from(&args[0]);
    std::fs::create_dir_all(&out).unwrap();
    let seconds: u64 = args[1].parse().unwrap();
    let threads: usize = std::env::var("TRAADE").map_or(4, |v| v.parse().unwrap());
    for n in args[2..].iter().map(|a| a.parse::<usize>().unwrap()) {
        let full = load(&prog, &src, n, total);
        let few = load(&prog, &src, n, total.min(4));
        let goals = exits(&full);
        eprintln!("bane {n}: {}x{}, evner {:x?} {:?}, udgange {:?}", full.cols, full.rows, full.skills, full.counts, goals.iter().map(|i| (i % full.cols * 16, i / full.cols * 8)).collect::<Vec<_>>());
        let dist = distances(&full, &goals);
        let begun = Instant::now();
        let found = search(&few, &dist, begun + Duration::from_secs(seconds), threads, 40);
        let file = out.join(format!("{n}.plan"));
        let mut found = found;
        found.sort_by_key(|(_, plan)| {
            let (saved, given, ..) = play(&full, plan, 6000, true);
            (std::cmp::Reverse(if given == plan.len() { saved.min(1) + robust(&full, plan, 4).0 } else { 0 }), plan.len())
        });
        if let Ok(text) = std::fs::read_to_string(&file) {
            found.insert(0, (0, parse(&text)));
        }
        if found.is_empty() {
            println!("bane {n}: ingen loesning");
            continue;
        }
        let next = Mutex::new((0usize, ((0, 0, 0), Plan::new())));
        let until = Instant::now() + Duration::from_secs(seconds / 2 + 5);
        std::thread::scope(|scope| {
            for t in 0..threads {
                let (found, next, full) = (&found, &next, &full);
                scope.spawn(move || {
                    let mut random = Random(77 + t as u64 * 1_000_003);
                    let share = Duration::from_secs((seconds / 2 + 5) * threads as u64 / found.len().min(12) as u64);
                    while Instant::now() < until {
                        let i = {
                            let mut x = next.lock().unwrap();
                            x.0 += 1;
                            x.0 - 1
                        };
                        let Some((_, plan)) = found.get(i) else { break };
                        let done = polish(full, plan.clone(), until.min(Instant::now() + share), &mut random);
                        let mut x = next.lock().unwrap();
                        if done.0 > x.1.0 {
                            x.1 = done;
                        }
                    }
                });
            }
        });
        let ((worst, mean, saved), plan) = next.into_inner().unwrap().1;
        let mut text = format!(
            "# bane {n}: {saved}/{total} reddet, {:?}; forskudt {mean} i snit, {}\n",
            medal(total, saved, full.level.gold_loss),
            if worst > 0 { "altid vundet" } else { "ikke altid vundet" }
        );
        for (pass, id, skill) in &plan {
            writeln!(text, "{pass} {skill:02x} {id}").unwrap();
        }
        if saved > 0 {
            std::fs::write(&file, &text).unwrap();
        }
        println!("{}  {} tildelinger, {:.0} s", text.lines().next().unwrap(), plan.len(), begun.elapsed().as_secs_f32());
    }
}
