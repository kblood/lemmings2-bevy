//! Finder loesninger til stammernes baner: `spil-loes [--i-alt N] MAPPE SEKUNDER BANE...`
//! (bane 1-120) forbedrer planerne i MAPPE, normalt demo/ (formen staar i demo/README.md).
//! TRAADE baner regnes ad gangen (4), hver med een traad; FROE giver en anden soegning og FLOK
//! et andet antal figurer i `explore` (12).
//! `spil-loes --tjek BANE FIL [I_ALT [FIGUR]]` spiller en plan og skriver resultatet; med
//! FIGUR foelger billedet den figur (som C64'ens demo; animeret jord tegnes kun i billedet).
//! `spil-loes --tjek-alle MAPPE` proever hver plan og dens form strengt.
//! `spil-loes --klik MAPPE SEKUNDER BANE...`: planer, c64/test/spil.py kan spille med rigtige
//! klik: kun evner, et klik kan give, og helst en plan, der taaler at blive forskudt lidt.
//!
//! Soegningen har tre trin. `search` gemmer steder, som een figur er naaet til (celle, retning,
//! tilstand), og proever nye evner derfra; `explore` goer det samme med steder, som en, fire
//! eller otte af 12 figurer kan naa. `improve` aendrer planerne i det smaa med alle 60:
//! flytter, fjerner og tilfoejer evner, lader andre goere det samme paa samme sted og blander
//! to planer. Maalet er de reddede, og derefter hvor taet paa udgangen hver figur kom.
//! En ny plan skrives kun, naar den redder flere, eller lige saa mange med faerre evner eller
//! hurtigere. Planens linjer er `trin evne lemming`, som til paritet.py.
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
/// meget dyrt, og opad koster mere end nedad. `worn`: her har reddede figurer gaaet, saa der er billigt.
fn distances(s: &Sim, exits: &[usize], worn: Option<&[bool]>) -> Vec<u32> {
    let (cols, rows) = (s.cols, s.rows);
    let cost: Vec<u32> = (0..cols * rows)
        .map(|i| {
            if worn.is_some_and(|w| w[i]) {
                return 1;
            }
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
            let n = d + cost[j] + if cost[j] == 1 { 0 } else { extra };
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

fn search(few: &Sim, dist: &[u32], until: Instant, threads: usize, want: usize, seed: u64, click: bool) -> Vec<(usize, Plan)> {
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
        let sim = first.clone();
        archive.lock().unwrap().places.push(Place { sim: Arc::new(sim), plan: Plan::new(), pass, focus, dist: u32::MAX - 1, tries: 0 });
    }
    std::thread::scope(|scope| {
        for t in 0..threads {
            let (archive, skills, near) = (&archive, &skills, &near);
            scope.spawn(move || {
                let mut random = Random(0x9e37_79b9_7f4a_7c15u64.wrapping_mul(t as u64 + 1 + seed * 64));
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
                            let ok = step(&mut s, give, click);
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
                                let sim = Arc::new(s.clone());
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
    if threads > 1 {
        eprintln!("  {} steder, {} forsoeg, naermest {best}, {} loesninger", a.places.len(), a.tries, a.found.len());
    }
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

/* ---- Forbedring med hele flokken ---- */

/// Hvornaar en evne gives: tidligst i trin `from`, og er `place` sat, foerst naar figuren er
/// netop dér (x, y, retning). Saa kan en anden figur gaa den foerstes vej.
#[derive(Clone, Copy, PartialEq)]
struct Event {
    from: usize,
    id: usize,
    skill: u16,
    place: Option<(i16, i16, i16)>,
}

/// Hvad een figur gjorde, hvert fjerde trin.
#[derive(Clone, Copy)]
struct Spot {
    id: u8,
    state: u8,
    abil: u8,
    dir: i8,
    x: i16,
    y: i16,
}

/// Banen undervejs, til at begynde en aendret plan fra.
#[derive(Clone)]
struct Check {
    sim: Arc<Sim>,
    pass: usize,
    near: Vec<u32>,
    last: usize,
}

/// En afproevet plan med sporet fra den.
struct Run {
    score: f64,
    saved: usize,
    last: usize,
    /// De tildelinger, der lykkedes, i deres rigtige trin, og hvor figuren stod.
    plan: Vec<Event>,
    checks: Vec<Check>,
    /// Alle figurer hvert fjerde trin; `tracks[i]` hoerer til trin `4 * i`.
    tracks: Vec<Arc<Vec<Spot>>>,
    /// Trinnet, hver figur kom ind, og trinnet, den forsvandt i uden at vaere reddet.
    died: Vec<Option<usize>>,
    /// Figurens mindste afstand til udgangen, og hvornaar den var naaet.
    near: Vec<u32>,
    when: Vec<usize>,
    out: Vec<usize>,
}

const QUIET: usize = 420;
const EVERY: usize = 200;

struct Crowd<'a> {
    start: &'a Sim,
    skills: Vec<u16>,
    dist: Vec<u32>,
    far: u32,
    click: bool,
}

impl Crowd<'_> {
    fn near(&self, x: i16, y: i16) -> u32 {
        self.dist.get((y / 8) as usize * self.start.cols + (x / 16) as usize).copied().unwrap_or(u32::MAX).min(self.far * 3)
    }

    /// Spiller `events` fra det seneste mellemtrin i `old` foer trin `from`.
    fn run(&self, old: Option<&Run>, from: usize, mut events: Vec<Event>) -> Run {
        events.sort_by_key(|e| e.from);
        let n = old.map_or(0, |o| o.checks.iter().take_while(|c| c.pass <= from).count());
        let (mut s, mut pass, mut near, mut last, checks) = match old {
            Some(o) if n > 0 => {
                let c = &o.checks[n - 1];
                (Sim::clone(&c.sim), c.pass, c.near.clone(), c.last, o.checks[..n].to_vec())
            }
            _ => (self.start.clone(), 0, Vec::new(), 0, Vec::new()),
        };
        let mut r = Run {
            score: 0.0,
            saved: 0,
            last: 0,
            plan: Vec::new(),
            checks,
            tracks: old.map_or(Vec::new(), |o| o.tracks[..o.tracks.len().min(pass.div_ceil(4))].to_vec()),
            died: vec![None; self.start.total],
            near: Vec::new(),
            when: old.map_or(Vec::new(), |o| o.when.iter().map(|&w| w.min(pass)).collect()),
            out: vec![usize::MAX; self.start.total],
        };
        r.when.resize(self.start.total, 0);
        if let Some(o) = old {
            for i in 0..self.start.total {
                r.died[i] = o.died[i].filter(|&p| p <= pass);
                r.out[i] = if o.out[i] <= pass { o.out[i] } else { usize::MAX };
            }
        }
        near.resize(self.start.total, u32::MAX);
        r.plan = events.iter().filter(|e| e.from < pass).map(|e| {
            let place = old.and_then(|o| o.plan.iter().find(|f| f.from == e.from)).and_then(|f| f.place);
            Event { place, ..*e }
        }).collect();
        let mut wait: Vec<Event> = events.into_iter().filter(|e| e.from >= pass).collect();
        let mut news = pass;
        let mut alive = s.lems.iter().filter(|l| !l.gone()).count();
        while !s.over && pass < 9000 {
            if pass % EVERY == 0 && r.checks.last().is_none_or(|c| c.pass < pass) {
                r.checks.push(Check { sim: Arc::new(s.clone()), pass, near: near.clone(), last });
            }
            let before = s.saved;
            s.pass(&Input::default());
            if !wait.is_empty() {
                let mut i = 0;
                while i < wait.len() && wait[i].from <= pass {
                    let e = wait[i];
                    let l = s.lems.get(e.id).copied();
                    if l.is_some_and(|l| l.gone()) || e.place.is_none() && pass > e.from + 24 {
                        wait.remove(i);
                        continue;
                    }
                    let here = l.is_some_and(|l| {
                        e.place.is_none_or(|(x, y, d)| l.x == x && (l.y - y).abs() <= 3 && l.dir == d)
                    });
                    if here && takes(&s, e.id, e.skill) && (!self.click || pickable(&s, e.id)) {
                        let slot = s.level.skills.iter().position(|&n| n == e.skill).unwrap();
                        if s.counts[slot] <= 0 || r.plan.len() >= 60 {
                            wait.remove(i);
                            continue;
                        }
                        if s.assign(e.id, slot) {
                            let l = l.unwrap();
                            r.plan.push(Event { from: pass, id: e.id, skill: e.skill, place: Some((l.x, l.y, l.dir)) });
                            news = pass;
                            wait.remove(i);
                            break;
                        }
                    }
                    i += 1;
                }
            }
            pass += 1;
            if s.saved != before {
                (last, news) = (pass, pass);
            }
            if pass % 4 == 1 {
                let mut spots = Vec::with_capacity(s.lems.len());
                let mut now = 0;
                for l in &s.lems {
                    let i = l.id;
                    if l.gone() {
                        if r.died[i].is_none() && near[i] > 14 {
                            r.died[i] = Some(pass);
                        }
                        continue;
                    }
                    now += 1;
                    if r.out[i] == usize::MAX {
                        r.out[i] = pass;
                    }
                    let d = self.near(l.x, l.y);
                    if d < near[i] {
                        if d + 6 < near[i] {
                            news = pass;
                        }
                        (near[i], r.when[i]) = (d, pass);
                    }
                    spots.push(Spot { id: i as u8, state: l.state as u8, abil: l.abil, dir: l.dir as i8, x: l.x, y: l.y });
                }
                if now != alive {
                    alive = now;
                    news = pass;
                }
                if s.lems.len() < s.total {
                    news = pass;
                }
                r.tracks.truncate((pass - 1) / 4);
                r.tracks.push(Arc::new(spots));
            }
            if pass > news + QUIET && wait.iter().all(|e| e.place.is_some() || e.from + 24 < pass) {
                break;
            }
        }
        // De reddede er vaek som de doede; de var ved udgangen.
        let goal = 14;
        let mut sum = 0.0;
        for i in 0..s.total {
            let gone = s.lems.get(i).is_none_or(|l| l.gone());
            let d = near[i].min(self.far) as f64 / self.far as f64;
            sum += (1.0 - d) * if gone && near[i] > goal { 0.24 } else { 0.4 };
        }
        (r.saved, r.last) = (s.saved, last);
        r.score = s.saved as f64 + sum - 0.02 * r.plan.len() as f64 - 0.0002 * last as f64;
        if s.saved == 0 {
            // Foerst gaelder det om at finde en vej: den forreste taeller mest.
            let lead = near.iter().copied().min().unwrap_or(self.far).min(self.far);
            r.score += 4.0 * (1.0 - lead as f64 / self.far as f64);
        }
        r.near = near;
        r
    }

    /// En tilfaeldig figur og et trin, hvor den kan faa evnen; helst kort foer noget gik galt.
    fn chance(&self, r: &Run, skill: u16, random: &mut Random) -> Option<Event> {
        let known: Vec<usize> = r.plan.iter().map(|e| e.id).collect();
        for _ in 0..40 {
            let (id, at);
            match random.n(8) {
                0 => {
                    // hvor den foerste uden redning kom laengst
                    id = random.n(self.start.total);
                    at = r.when[id] as isize - 60 + random.n(90) as isize;
                }
                1 | 2 => {
                    id = random.n(self.start.total);
                    let Some(d) = r.died[id] else { continue };
                    at = d as isize - 1 - (random.n(12) * random.n(12)) as isize;
                }
                3 | 4 if !known.is_empty() => {
                    id = known[random.n(known.len())];
                    let e = r.plan.iter().rfind(|e| e.id == id).unwrap();
                    at = (e.from + 1 + random.n(20) * random.n(20)) as isize;
                }
                5 => {
                    id = random.n(4);
                    at = (r.out[id].min(9000) + random.n(1200)) as isize;
                }
                _ => {
                    id = random.n(self.start.total);
                    at = (r.out[id].min(9000) + random.n(800)) as isize;
                }
            }
            let at = at.max(0) as usize;
            let Some(spots) = r.tracks.get(at / 4) else { continue };
            let Some(p) = spots.iter().find(|p| p.id as usize == id) else { continue };
            if self.may(p, skill) {
                return Some(Event { from: at, id, skill, place: None });
            }
        }
        None
    }

    /// Som `takes`, men ud fra sporet.
    fn may(&self, p: &Spot, skill: u16) -> bool {
        let gives = [0x02, 0x0c, 0x16, 0x12, 0x29, 0x2a, 0x28, 0x0a];
        if p.state as u16 == skill || gives.iter().position(|&k| k == skill).is_some_and(|b| p.abil >> b & 1 != 0) {
            return false;
        }
        let words = 0xb104 + p.state as i8 as i32 as u32 * 8 + if skill < 32 { 4 } else { 0 };
        self.start.m.l(words) >> (skill & 31) & 1 != 0
    }

    /// Figur `to` skal goere som `from` fra og med tildeling `first`.
    fn follow(&self, r: &Run, from: usize, to: usize, first: usize) -> Vec<Event> {
        let mut at = if r.out[to] == usize::MAX { 0 } else { r.out[to] };
        let mut all = Vec::new();
        for e in r.plan.iter().filter(|e| e.id == from && e.from >= first) {
            // Gaar den alligevel forbi, begynder det lidt foer; ellers fra den kom ind.
            if let Some((x, y, d)) = e.place {
                if all.is_empty() {
                    let passed = (at / 4..r.tracks.len()).find(|&t| {
                        r.tracks[t].iter().any(|p| p.id as usize == to && (p.x - x).abs() <= 8 && (p.y - y).abs() <= 8 && p.dir as i16 == d)
                    });
                    at = passed.map_or(at, |t| (t * 4).saturating_sub(10));
                }
            }
            all.push(Event { from: at, id: to, ..*e });
        }
        all
    }

    /// En aendret plan og det foerste trin, der er aendret.
    fn change(&self, r: &Run, other: &Run, random: &mut Random) -> Option<Vec<Event>> {
        let mut p = r.plan.clone();
        for e in &mut p {
            e.place = None;
        }
        let total = self.start.total;
        for _ in 0..1 + random.n(3) * random.n(2) {
            let n = p.len();
            if n == 0 {
                p.push(self.chance(r, self.skills[random.n(self.skills.len())], random)?);
                continue;
            }
            let i = random.n(n);
            match random.n(20) {
                0 | 1 => p[i].from = (p[i].from + random.n(9)).saturating_sub(4),
                2 => p[i].from = (p[i].from + random.n(81)).saturating_sub(40),
                3 => {
                    let d = random.n(41) as isize - 20;
                    let (id, t) = (p[i].id, p[i].from);
                    let all = random.n(2) == 0;
                    for e in p.iter_mut().filter(|e| e.from >= t && (all || e.id == id)) {
                        e.from = e.from.saturating_add_signed(d);
                    }
                }
                4 | 5 => {
                    p.remove(i);
                }
                6 => {
                    // alt, hvad den figur faar fra da af
                    let e = p[i];
                    p.retain(|f| f.id != e.id || f.from < e.from);
                }
                7 => p[i].skill = self.skills[random.n(self.skills.len())],
                8 => {
                    // en anden figur paa samme sted
                    let e = r.plan.iter().copied().find(|e| e.id == p[i].id && e.from == p[i].from)?;
                    let to = if random.n(2) == 0 { random.n(total) } else { (e.id + 1 + random.n(4)) % total };
                    let new = self.follow(r, e.id, to, e.from);
                    if random.n(2) == 0 {
                        p.retain(|f| f.id != e.id || f.from < e.from);
                        p.extend(new);
                    } else {
                        p.remove(i);
                        p.extend(new.into_iter().take(1));
                    }
                }
                9..=11 => {
                    // flere figurer goer det samme
                    let e = r.plan.iter().copied().find(|e| e.id == p[i].id && e.from == p[i].from)?;
                    let many = [1, 2, 4, 10, 30, 60][random.n(6)];
                    let one = random.n(2) == 0;
                    let first = if random.n(2) == 0 { e.id + 1 } else { random.n(total) };
                    let used = p.iter().filter(|f| f.skill == e.skill).count() as i16;
                    let slot = self.start.level.skills.iter().position(|&k| k == e.skill)?;
                    let left = (self.start.counts[slot] - used).max(1) as usize;
                    for to in (first..first + many.min(left)).map(|k| k % total).filter(|&k| k != e.id) {
                        if p.iter().any(|f| f.id == to && f.skill == e.skill) {
                            continue;
                        }
                        let new = self.follow(r, e.id, to, if one { e.from } else { 0 });
                        p.extend(new.into_iter().take(if one { 1 } else { 99 }));
                    }
                }
                12 => {
                    // resten fra en anden loesning
                    let t = if other.plan.is_empty() { p[i].from } else { other.plan[random.n(other.plan.len())].from };
                    p.retain(|e| e.from < t);
                    p.extend(other.plan.iter().filter(|e| e.from >= t).map(|e| Event { place: None, ..*e }));
                }
                13 => {
                    let t = p[i].from;
                    p.retain(|e| e.from <= t);
                }
                _ => {
                    let skill = self.skills[random.n(self.skills.len())];
                    p.push(self.chance(r, skill, random)?);
                }
            }
        }
        Some(p)
    }

    /// Hvilke evner planen bruger, 0, 1, 2 eller flere gange: to planer af samme slags er een
    /// vej, og kun den bedste af dem beholdes.
    fn kind(&self, r: &Run) -> u32 {
        self.start.level.skills.iter().fold(0, |k, &skill| k << 2 | r.plan.iter().filter(|e| e.skill == skill).count().min(3) as u32)
    }

    fn go(&self, r: &Run, events: Vec<Event>) -> Option<Run> {
        let same = |e: &Event| r.plan.iter().any(|f| f.from == e.from && f.id == e.id && f.skill == e.skill);
        let gone = r.plan.iter().filter(|f| !events.iter().any(|e| f.from == e.from && f.id == e.id && f.skill == e.skill));
        let from = events.iter().filter(|e| !same(e)).map(|e| e.from).chain(gone.map(|e| e.from)).min()?;
        // Er alt foer det foerste nye ens, er mellemtrinnene de samme.
        Some(self.run(Some(r), from, events))
    }
}

/// Goer udgangens afstande kortere ad de veje, reddede figurer har gaaet.
fn worn(crowd: &Crowd, runs: &[Arc<Run>]) -> Vec<bool> {
    let mut seen = vec![false; crowd.start.cols * crowd.start.rows];
    for r in runs {
        for spots in &r.tracks {
            for p in spots.iter().filter(|p| r.died[p.id as usize].is_none() && r.near[p.id as usize] <= 14) {
                if let Some(c) = seen.get_mut((p.y / 8) as usize * crowd.start.cols + (p.x / 16) as usize) {
                    *c = true;
                }
            }
        }
    }
    seen
}

const POOL: usize = 24;

/// Lokal soegning fra de kendte planer. Kalder `better` for hver plan, der redder flere.
fn improve(crowd: &mut Crowd, first: Vec<Plan>, until: Instant, random: &mut Random, mut better: impl FnMut(&Run)) -> (usize, Vec<Plan>) {
    let events = |p: &Plan| p.iter().map(|&(from, id, skill)| Event { from, id, skill, place: None }).collect::<Vec<_>>();
    let mut pool: Vec<Arc<Run>> = first.iter().map(|p| Arc::new(crowd.run(None, 0, events(p)))).collect();
    pool.push(Arc::new(crowd.run(None, 0, Vec::new())));
    let (mut tries, mut gain) = (0, Instant::now());
    let mut best = (0, usize::MAX, usize::MAX);
    let mut best_score = f64::MIN;
    let mut ways = 0;
    while Instant::now() < until {
        pool.sort_by(|a, b| b.score.total_cmp(&a.score));
        pool.dedup_by(|a, b| (a.score - b.score).abs() < 0.004);
        pool.truncate(POOL);
        let top = &pool[0];
        for r in &pool {
            let now = (r.saved, r.plan.len(), r.last);
            if r.saved > 0 && (now.0 > best.0 || now.0 == best.0 && (now.1, now.2) < (best.1, best.2)) {
                best = now;
                better(r);
            }
        }
        if top.score > best_score + 0.05 {
            best_score = top.score;
            gain = Instant::now();
        }
        // Foerste redning: nu er der en vej at foelge.
        if ways == 0 && top.saved > 0 {
            ways = 1;
            let seen = worn(crowd, &pool[..1]);
            crowd.dist = distances(crowd.start, &exits(crowd.start), Some(&seen));
            crowd.far = far(crowd.start, &crowd.dist);
            pool = pool.iter().map(|r| Arc::new(crowd.run(None, 0, r.plan.iter().map(|e| Event { place: None, ..*e }).collect()))).collect();
            best_score = f64::MIN;
            continue;
        }
        // Gaaet i staa: behold den bedste og nogle faa tilfaeldige.
        if gain.elapsed() > Duration::from_secs(25) && pool.len() > 4 {
            gain = Instant::now();
            // Nye afstande: helt uden spor, ad den bedstes vej eller ad en tilfaeldig redders.
            let keep = pool.iter().max_by_key(|r| r.saved).unwrap().clone();
            let some: Vec<_> = (0..3).map(|_| pool[random.n(pool.len())].clone()).collect();
            let keep = if keep.saved == 0 && random.n(2) == 0 { Arc::new(crowd.run(None, 0, Vec::new())) } else { keep };
            let guide = [&keep, &some[0], &some[1]][random.n(3)];
            let seen = (random.n(4) != 0 && guide.saved > 0).then(|| worn(crowd, std::slice::from_ref(guide)));
            crowd.dist = distances(crowd.start, &exits(crowd.start), seen.as_deref());
            crowd.far = far(crowd.start, &crowd.dist);
            best_score = f64::MIN;
            let again = |r: &Arc<Run>| r.plan.iter().map(|e| Event { place: None, ..*e }).collect::<Vec<_>>();
            let mut plans: Vec<_> = std::iter::once(&keep).chain(&some).map(again).collect();
            plans.extend(first.iter().filter(|_| random.n(3) == 0).map(events));
            pool = plans.into_iter().map(|p| Arc::new(crowd.run(None, 0, p))).collect();
            continue;
        }
        for _ in 0..12 {
            let i = random.n(pool.len()).min(random.n(pool.len()));
            let r = pool[i].clone();
            let other = pool[random.n(pool.len())].clone();
            let Some(p) = crowd.change(&r, &other, random) else { continue };
            let Some(new) = crowd.go(&r, p) else { continue };
            tries += 1;
            // Er der en af samme slags i puljen, skal den slaas; ellers den daarligste.
            if pool.len() < POOL || new.score > pool[pool.len() - 1].score {
                let kind = crowd.kind(&new);
                let alike = pool.iter().position(|o| crowd.kind(o) == kind);
                match alike {
                    Some(k) if pool[k].score <= new.score => pool[k] = Arc::new(new),
                    Some(_) => {}
                    None => pool.push(Arc::new(new)),
                }
            }
        }
    }
    pool.sort_by(|a, b| b.score.total_cmp(&a.score));
    (tries, pool.iter().map(|r| r.plan.iter().map(|e| (e.from, e.id, e.skill)).collect()).collect())
}

/// Saa mange figurer skal have vaeret et sted, foer det er naaet.
const CROWDS: [usize; 3] = [1, 4, 8];

struct Reached {
    run: Arc<Run>,
    /// Den billigste plan: evner og doede.
    cost: usize,
    tries: u64,
    dist: u64,
}

/// Steder i banen (celle og retning), hvor een, fire eller otte figurer kan naa hen, hver med den
/// billigste plan; nye evner proeves derfra. Saa findes ogsaa veje, hvor flokken foerst skal
/// laenger vaek. Giver planer, der redder nogen, de bedste foerst, og dem, der naaede naermest.
fn explore(crowd: &Crowd, first: &[Plan], until: Instant, random: &mut Random) -> (usize, Vec<Plan>) {
    let cols = crowd.start.cols;
    let mut at: HashMap<(usize, i8, usize), usize> = HashMap::new();
    let mut places: Vec<(usize, i8, Reached)> = Vec::new();
    let mut good: Vec<Arc<Run>> = Vec::new();
    let events = |p: &Plan| p.iter().map(|&(from, id, skill)| Event { from, id, skill, place: None }).collect::<Vec<_>>();
    let mut queue: Vec<Run> = first.iter().map(events).chain([Vec::new()]).map(|p| crowd.run(None, 0, p)).collect();
    // Kendes der en vej for een, er stederne for flere vigtigst.
    let weight = if first.is_empty() { [3, 2, 2] } else { [5, 2, 1] };
    let (mut best, mut since, mut tries) = (f64::MIN, Instant::now(), 0);
    let whole = until.saturating_duration_since(Instant::now());
    // Har halvdelen fundet vej, og er der laenge ikke sket mere, er det nok.
    while Instant::now() < until && (best < crowd.start.total as f64 / 2.0 || since.elapsed() < whole / 6) {
        for run in std::mem::take(&mut queue) {
            tries += 1;
            let run = Arc::new(run);
            if run.saved > 0 {
                if run.score > best + 0.5 {
                    (best, since) = (run.score, Instant::now());
                }
                let kind = crowd.kind(&run);
                match good.iter().position(|g| crowd.kind(g) == kind) {
                    Some(k) if good[k].score < run.score => good[k] = run.clone(),
                    Some(_) => {}
                    None => good.push(run.clone()),
                }
            }
            let mut seen: HashMap<(usize, i8), u64> = HashMap::new();
            for p in run.tracks.iter().flat_map(|t| t.iter()) {
                *seen.entry(((p.y / 8) as usize * cols + (p.x / 16) as usize, p.dir.signum())).or_default() |= 1 << p.id;
            }
            let cost = run.plan.len() * 2 + run.died.iter().flatten().count();
            for ((cell, dir), who) in seen {
                for (k, _) in CROWDS.iter().enumerate().filter(|(_, n)| who.count_ones() as usize >= **n) {
                    match at.get(&(cell, dir, k)) {
                        Some(&i) => {
                            let r = &mut places[i].2;
                            if cost < r.cost {
                                (r.run, r.cost, r.tries) = (run.clone(), cost, r.tries / 2);
                            }
                        }
                        None => {
                            at.insert((cell, dir, k), places.len());
                            let dist = crowd.dist.get(cell).copied().unwrap_or(u32::MAX).min(1 << 20) as u64;
                            places.push((cell, dir, Reached { run: run.clone(), cost, tries: 0, dist: dist * weight[k] }));
                        }
                    }
                }
            }
        }
        let greedy = random.n(3) != 0;
        let i = (0..if greedy { 14 } else { 4 })
            .map(|_| random.n(places.len()))
            .min_by_key(|&i| {
                let r = &places[i].2;
                (if greedy { r.dist + 8 } else { 1 }) * (r.tries + 1) * (r.cost as u64 + 8)
            })
            .unwrap();
        places[i].2.tries += 1;
        let (cell, dir, run) = (places[i].0, places[i].1, places[i].2.run.clone());
        // En af dem, der har vaeret der, faar en evne dér eller lidt efter.
        let there: Vec<(usize, Spot)> = run
            .tracks
            .iter()
            .enumerate()
            .flat_map(|(t, spots)| spots.iter().map(move |p| (t * 4, *p)))
            .filter(|(_, p)| (p.y / 8) as usize * cols + (p.x / 16) as usize == cell && p.dir.signum() == dir)
            .collect();
        let mut plan: Vec<Event> = run.plan.iter().map(|e| Event { place: None, ..*e }).collect();
        if let Some(&(t, p)) = there.get(random.n(there.len())) {
            let mut from = t + if random.n(2) == 0 { 0 } else { random.n(60) };
            for _ in 0..1 + random.n(3) {
                from += random.n(4);
                let skill = crowd.skills[random.n(crowd.skills.len())];
                let Some(spots) = run.tracks.get(from / 4) else { break };
                let Some(p) = spots.iter().find(|q| q.id == p.id) else { break };
                if crowd.may(p, skill) || random.n(4) == 0 {
                    plan.push(Event { from, id: p.id as usize, skill, place: None });
                    if random.n(6) == 0 {
                        // og de andre det samme, naar de kommer hertil
                        let n = 1 + random.n(crowd.start.total);
                        let place = Some((p.x, p.y, p.dir as i16));
                        plan.extend((0..n).filter(|&id| id != p.id as usize).map(|id| Event { from: run.out[id].min(9000), id, skill, place }));
                    }
                }
                from += random.n(80);
            }
        }
        if random.n(4) == 0 {
            if let Some(p) = crowd.change(&run, &run, random) {
                plan = p;
            }
        }
        queue.extend(crowd.go(&run, plan));
    }
    good.sort_by(|a, b| b.score.total_cmp(&a.score));
    good.truncate(16);
    places.sort_by_key(|p| p.2.dist);
    good.extend(places.iter().take(4).map(|p| p.2.run.clone()));
    (tries, good.iter().map(|r| r.plan.iter().map(|e| (e.from, e.id, e.skill)).collect()).collect())
}

fn far(s: &Sim, dist: &[u32]) -> u32 {
    let mut s = s.clone();
    for _ in 0..400 {
        if let Some(l) = s.lems.first() {
            return dist.get((l.y / 8) as usize * s.cols + (l.x / 16) as usize).copied().unwrap_or(1000).clamp(40, 1 << 20) * 5 / 4;
        }
        s.pass(&Input::default());
    }
    1000
}

pub fn load(prog: &Arc<Program>, src: &impl l2_data::source::Source, n: usize, total: usize) -> Sim {
    let level = Arc::new(Level::load(prog, n - 1).unwrap());
    let mut s = Sim::new(Arc::new(Assets::load(src, prog.clone(), level.style).unwrap()), level, total);
    // billedet paa skaermen bruges ikke her
    s.shown = Vec::new();
    s
}

/// Planen i den form, demoen laeser (demo/README.md), og hvad den redder; None, hvis ikke alt
/// i den lykkes netop, hvor det staar.
fn finished(n: usize, full: &Sim, plan: &Plan) -> Option<(usize, usize, String)> {
    let (saved, given, last, end) = play(full, plan, 9000, false);
    let strict = {
        let mut s = full.clone();
        let (mut at, mut pass) = (0, 0);
        while !s.over && at < plan.len() {
            let give = plan.get(at).filter(|p| p.0 == pass).map(|p| (p.1, p.2));
            if give.is_some() {
                at += 1;
            }
            if !step(&mut s, give, false) {
                break;
            }
            pass += 1;
        }
        at == plan.len() && !s.over
    };
    if saved == 0 || given != plan.len() || plan.len() > 60 || !strict {
        return None;
    }
    let mut text = format!("# bane {n}: {saved}/{} reddet, {:?}\n#slut {}\n", full.total, medal(full.total, saved, full.level.gold_loss), (last + 50).min(end));
    for (pass, id, skill) in plan {
        writeln!(text, "{pass} {skill:02x} {id}").unwrap();
    }
    Some((saved, last, text))
}

/// Som demoen paa skaermen: billedet og markoeren foelger figuren, der faar den naeste evne.
/// Kun celler i billedet tegnes om (`redraw`), saa det kan goere en forskel. Giver de reddede.
fn watched(start: &Sim, plan: &Plan) -> usize {
    let mut s = start.clone();
    let (mut at, mut pass) = (0, 0);
    while !s.over && pass < 9000 {
        let who = plan.get(at).or(plan.last()).map_or(0, |p| p.1);
        let l = s.lems.get(who).filter(|l| !l.gone()).or(s.lems.iter().find(|l| !l.gone()));
        let view = l.map(|l| (l.x - 176, l.y - 96));
        s.pass(&Input { mouse: (160, 80), view, ..Input::default() });
        if let Some(&(_, id, skill)) = plan.get(at).filter(|p| p.0 == pass) {
            if let Some(slot) = s.level.skills.iter().position(|&n| n == skill) {
                s.assign(id, slot);
            }
            at += 1;
        }
        pass += 1;
    }
    s.saved
}

/// `--tjek-alle MAPPE`: hver fil skal have demoens form og redde, hvad dens foerste linje siger.
fn check_all(folder: &std::path::Path, load: impl Fn(usize) -> Sim + Sync) {
    let results = Mutex::new(Vec::new());
    let next = std::sync::atomic::AtomicUsize::new(1);
    std::thread::scope(|scope| {
        for _ in 0..std::env::var("TRAADE").map_or(4, |v| v.parse().unwrap()) {
            scope.spawn(|| loop {
                let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if n > 120 {
                    break;
                }
                let Ok(text) = std::fs::read_to_string(folder.join(format!("{n}.plan"))) else { continue };
                let (full, plan) = (load(n), parse(&text));
                let mut wrong = Vec::new();
                let saved = match finished(n, &full, &plan) {
                    Some((saved, _, right)) => {
                        if right != text {
                            wrong.push("linjerne er ikke, som de skal vaere");
                        }
                        saved
                    }
                    None => {
                        wrong.push("planen lykkes ikke");
                        0
                    }
                };
                if plan.windows(2).any(|w| w[0].0 >= w[1].0) {
                    wrong.push("trinnene stiger ikke");
                }
                if plan.iter().any(|p| p.1 >= full.total || MOUSE.contains(&p.2)) {
                    wrong.push("forkert lemming eller evne");
                }
                for (slot, &skill) in full.level.skills.iter().enumerate() {
                    if skill != 0 && plan.iter().filter(|p| p.2 == skill).count() as i32 > full.counts[slot] as i32 {
                        wrong.push("for mange af en evne");
                    }
                }
                let seen = watched(&full, &plan);
                let medal = medal(full.total, saved, full.level.gold_loss);
                results.lock().unwrap().push((n, saved, seen, plan.len(), medal, wrong));
            });
        }
    });
    let mut all = results.into_inner().unwrap();
    all.sort_by_key(|r| r.0);
    for (n, saved, seen, gives, medal, wrong) in &all {
        let seen = if seen == saved { String::new() } else { format!("  ({seen}, naar billedet foelger med)") };
        println!("{n} {saved} {medal:?} {gives}{seen}{}", wrong.iter().map(|w| format!("  FEJL: {w}")).collect::<String>());
    }
    println!("{} planer, {} reddet, {} med fejl", all.len(), all.iter().map(|r| r.1).sum::<usize>(), all.iter().filter(|r| !r.5.is_empty()).count());
}

/// En bane med een traad: ruter for den foerste, hvis der mangler gode, og saa hele flokken.
fn level(n: usize, full: &Sim, file: &std::path::Path, seconds: u64, seed: u64) -> String {
    let begun = Instant::now();
    let dist = distances(full, &exits(full), None);
    let mut random = Random(0x9e37_79b9_7f4a_7c15u64.wrapping_mul(seed * 131 + n as u64));
    let mut first = Vec::new();
    let mut old = (0, usize::MAX, usize::MAX);
    if let Ok(text) = std::fs::read_to_string(file) {
        let plan = parse(&text);
        let (saved, _, last, _) = play(full, &plan, 9000, false);
        old = (saved, plan.len(), last);
        first.push(plan);
    }
    if old.0 < 10 {
        let mut few = full.clone();
        few.total = full.total.min(4);
        few.alive = few.total as i16;
        let until = Instant::now() + Duration::from_secs(if old.0 > 0 { seconds / 10 } else { seconds / 5 });
        let mut found = search(&few, &dist, until, 1, 30, seed, false);
        found.sort_by_key(|f| f.1.len());
        // en af hver slags evner foerst
        let mut kinds = Vec::new();
        found.retain(|(_, p)| {
            let mut k: Vec<u16> = p.iter().map(|e| e.2).collect();
            k.sort();
            let new = !kinds.contains(&k);
            kinds.push(k);
            new
        });
        first.extend(found.into_iter().map(|f| f.1));
    }
    let ways = first.len();
    let far = far(full, &dist);
    let skills = full.level.skills.iter().copied().filter(|&k| k != 0 && !MOUSE.contains(&k)).collect();
    let mut crowd = Crowd { start: full, skills, dist, far, click: false };
    let mut now = old;
    // Foerst med faa figurer (FLOK, 12): de goer det samme som de foerste af alle, og det gaar langt
    // hurtigere. Kun tilfaeldet (`random`, den, der tiltraekker) bliver et andet med flere.
    if old.0 < 45 {
        let mut few = full.clone();
        few.total = full.total.min(std::env::var("FLOK").map_or(12, |v| v.parse().unwrap()));
        few.alive = few.total as i16;
        let mut crowd = Crowd { start: &few, skills: crowd.skills.clone(), dist: crowd.dist.clone(), far: crowd.far, click: false };
        let left = Duration::from_secs(seconds).saturating_sub(begun.elapsed());
        let crowd = &mut crowd;
        let (tries, plans) = explore(crowd, &first, Instant::now() + if old.0 > 0 { left / 2 } else { left * 4 / 5 }, &mut random);
        let most = plans.first().map_or(0, |p| play(&few, p, 9000, false).0);
        println!("  {n}: {} planer fra faa figurer, bedst {most} af {}, {tries} forsoeg, {:.0} s", plans.len(), few.total, begun.elapsed().as_secs_f32());
        first.extend(plans);
    }
    let (tries, _) = improve(&mut crowd, first, begun + Duration::from_secs(seconds), &mut random, |r| {
        let mut plan: Plan = r.plan.iter().map(|e| (e.from, e.id, e.skill)).collect();
        let Some(mut best) = finished(n, full, &plan) else { return };
        let mut i = 0;
        while i < plan.len() && plan.len() > 1 {
            let mut p = plan.clone();
            p.remove(i);
            match finished(n, full, &p) {
                Some(new) if new.0 >= best.0 => (best, plan) = (new, p),
                _ => i += 1,
            }
        }
        let (saved, last, text) = best;
        if saved > now.0 || saved == now.0 && (plan.len(), last) < (now.1, now.2) {
            now = (saved, plan.len(), last);
            let temp = file.with_extension("ny");
            std::fs::write(&temp, &text).unwrap();
            std::fs::rename(&temp, file).unwrap();
        }
    });
    let plan = if now.0 > 0 { format!("{} evner, sidste {}", now.1, now.2) } else { "ingen plan".into() };
    format!("bane {n}: {} -> {} ({plan}), {ways} ruter, {tries} forsoeg, {:.0} s", old.0, now.0, begun.elapsed().as_secs_f32())
}

pub fn parse(text: &str) -> Plan {
    text.lines()
        .map(|l| l.split('#').next().unwrap().split_whitespace().collect::<Vec<_>>())
        .filter(|w| w.len() == 3)
        .map(|w| (w[0].parse().unwrap(), w[2].parse().unwrap(), u16::from_str_radix(w[1], 16).unwrap()))
        .collect()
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
    if args[0] == "--tjek-alle" {
        return check_all(args[1].as_ref(), |n| load(&prog, &src, n, 60));
    }
    let mut total = 60;
    if let Some(i) = args.iter().position(|a| a == "--i-alt") {
        total = args[i + 1].parse().unwrap();
        args.drain(i..i + 2);
    }
    let click = args[0] == "--klik";
    if click {
        args.remove(0);
    }
    let out = std::path::PathBuf::from(&args[0]);
    std::fs::create_dir_all(&out).unwrap();
    let seconds: u64 = args[1].parse().unwrap();
    let threads: usize = std::env::var("TRAADE").map_or(4, |v| v.parse().unwrap());
    let levels: Vec<usize> = args[2..].iter().map(|a| a.parse().unwrap()).collect();
    if !click {
        let seed = std::env::var("FROE").map_or(1, |v| v.parse().unwrap());
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(|| {
                    while let Some(&n) = levels.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        let full = load(&prog, &src, n, total);
                        println!("{}", level(n, &full, &out.join(format!("{n}.plan")), seconds, seed));
                    }
                });
            }
        });
        return;
    }
    for n in levels {
        let full = load(&prog, &src, n, total);
        let few = load(&prog, &src, n, total.min(4));
        let goals = exits(&full);
        eprintln!("bane {n}: {}x{}, evner {:x?} {:?}, udgange {:?}", full.cols, full.rows, full.skills, full.counts, goals.iter().map(|i| (i % full.cols * 16, i / full.cols * 8)).collect::<Vec<_>>());
        let dist = distances(&full, &goals, None);
        let begun = Instant::now();
        let found = search(&few, &dist, begun + Duration::from_secs(seconds), threads, 40, 0, true);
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
