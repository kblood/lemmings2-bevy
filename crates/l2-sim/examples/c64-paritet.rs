//! Pc-siden af c64/test/paritet.py: skriver banebilledet, en liste af
//! tildelinger og pc'ens spor pr. trin.
//! `c64-paritet BANE TRIN MAPPE [LISTE]` (bane 0-119, oevebanerne 120-123). LISTE: linjer med
//! `trin evne [lemming]` (evne i hex); uden den gives banens evner paa skift,
//! eller kun dem i PARITET_SKILLS ("08,0f") af dem.
//! Musen styres med linjer `trin mus x y [taster]`: stedet i banens punkter og
//! 1 = venstre knap holdes, 2 = viften er valgt; det gaelder til naeste linje.
//! `trin nuke` dobbeltklikker paa panelets atombombe; andet klik falder i trinnet.
//! Med PARITET_MUS flytter en mus sig selv rundt ved figurerne.
//! Med PARITET_SEED=tal er baade tildelinger og mus tilfaeldige (samme tal,
//! samme forloeb): musen ved figurer, objekter, der kan klikkes, og steder i
//! banen, med og uden vifte, med korte og lange tryk.
//! PARITET_ANTAL: antal lemminger (60).
//! BILLEDER skriver pc'ens billeder (common/billede.rs, c64/test/billede.py).
#[path = "common/image.rs"]
mod image;
#[allow(dead_code)]
#[path = "../../l2-app/src/art.rs"]
mod art;
#[path = "common/billede.rs"]
mod billede;
#[allow(dead_code)]
#[path = "../../l2-app/src/canvas.rs"]
mod canvas;
#[allow(dead_code)]
#[path = "../../l2-app/src/level_view.rs"]
mod level_view;
#[allow(dead_code)]
#[path = "../../l2-app/src/text.rs"]
mod text;

use l2_data::{level::Level, program::Program, source::find_folder};
use l2_sim::{Assets, Button, Input, Mode, Sim, terrain::PLANE};
use std::{fmt::Write, sync::Arc};

/// Tabellen paa $b104: kan figuren i tilstanden faa evnen?
fn takes(s: &Sim, k: usize, skill: u16) -> bool {
    let l = &s.lems[k];
    let bit = match skill {
        0x12 => Some(3),
        0x16 => Some(2),
        0x02 => Some(0),
        0x0c => Some(1),
        0x29 => Some(4),
        0x2a => Some(5),
        0x28 => Some(6),
        0x0a => Some(7),
        _ => None,
    };
    if l.gone() || bit.is_some_and(|b| l.can(b)) || skill == 0x18 && l.fuse != 0 || l.state as u16 == skill {
        return false;
    }
    let words = 0xb104 + l.state as i32 as u32 * 8 + if skill < 32 { 4 } else { 0 };
    s.m.l(words) >> (skill & 31) & 1 != 0
}

/// Tilfaeldige tal (xorshift), saa et forloeb kan gentages.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % n.max(1)
    }

    fn between(&mut self, lo: i16, hi: i16) -> i16 {
        lo + self.roll((hi - lo) as usize + 1) as i16
    }
}

/// Den tilfaeldige mus: stedet i nogle trin, evt. fulgt af en figur, og knappen.
#[derive(Default)]
struct Wild {
    left: usize,
    follow: Option<usize>,
    at: (i16, i16),
    fan: bool,
    /// 0 ingen tryk, ellers trykkes i `press` trin af hver `press + pause`.
    press: usize,
    pause: usize,
    phase: usize,
}

impl Wild {
    fn step(&mut self, s: &Sim, d: &mut Dice) -> (i16, i16, u8) {
        if self.left == 0 {
            self.left = 4 + d.roll(60);
            self.follow = None;
            self.at = match d.roll(8) {
                0 => (d.between(0, s.cols as i16 * 16 - 1), d.between(0, s.rows as i16 * 8 - 1)),
                1 | 2 => {
                    let hot: Vec<usize> = (0..s.cols * s.rows).filter(|&i| s.cells.get(i).unwrap_or(0) & 0x1800 == 0x1800).collect();
                    match hot.get(d.roll(hot.len())) {
                        Some(&i) => ((i % s.cols) as i16 * 16 + d.between(0, 15), (i / s.cols) as i16 * 8 + d.between(0, 7)),
                        None => (d.between(0, 300), d.between(0, 160)),
                    }
                }
                _ => {
                    self.follow = (!s.lems.is_empty()).then(|| d.roll(s.lems.len()));
                    (d.between(-90, 90), d.between(-90, 50))
                }
            };
            self.fan = d.roll(3) == 0;
            self.press = [0, 1, 1, 2, 6, 30][d.roll(6)];
            self.pause = 1 + d.roll(12);
            self.phase = d.roll(8);
        }
        self.left -= 1;
        self.phase += 1;
        let mut at = self.at;
        if let Some(l) = self.follow.map(|k| &s.lems[k]) {
            at = (l.x + at.0, l.y + at.1);
        }
        let held = self.press != 0 && self.phase % (self.press + self.pause) < self.press;
        (at.0.max(0), at.1.max(0), held as u8 | (self.fan as u8) << 1)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let n: usize = args[0].parse().unwrap();
    let passes: usize = args[1].parse().unwrap();
    let out = std::path::Path::new(&args[2]);
    let src = find_folder().expect("set L2_DATA to the game directory");
    let prog = Arc::new(Program::load(&src).unwrap());
    let mut level = Level::load(&prog, n).unwrap();
    // En oevebane (120-123): evnerne er de hoejst otte i PARITET_SKILLS, og tiden staar stille.
    let practice = n >= 120;
    if practice {
        let wanted = std::env::var("PARITET_SKILLS").unwrap_or_else(|_| "01,02,03,04,05,06,07,08".into());
        let mut ids = wanted.split(',').map(|s| u16::from_str_radix(s.trim(), 16).unwrap());
        level.skills = std::array::from_fn(|_| ids.next().unwrap_or(0));
        level.counts = level.skills.map(|s| if s == 0 { 0 } else { 99 });
    }
    let level = Arc::new(level);
    let assets = Arc::new(Assets::load(&src, prog.clone(), level.style).unwrap());
    let total: u8 = std::env::var("PARITET_ANTAL").ok().filter(|v| !v.is_empty()).map_or(60, |v| v.parse().unwrap());
    let mut s = Sim::new(assets, level.clone(), total.into());
    s.no_clock = practice;
    let mut reu = image::build(&prog, &s);
    reu[0x7f052] = total;
    std::fs::write(out.join("level.reu"), reu).unwrap();

    let lines: Option<Vec<Vec<String>>> = args.get(3).map(|f| {
        std::fs::read_to_string(f)
            .unwrap()
            .lines()
            .map(|l| l.split('#').next().unwrap().split_whitespace().map(String::from).collect::<Vec<_>>())
            .filter(|w| !w.is_empty())
            .collect()
    });
    // (trin, x, y, taster)
    let moves: Vec<(usize, i16, i16, u8)> = lines
        .iter()
        .flatten()
        .filter(|w| w[1] == "mus")
        .map(|w| (w[0].parse().unwrap(), w[2].parse().unwrap(), w[3].parse().unwrap(), w.get(4).map_or(0, |v| v.parse().unwrap())))
        .collect();
    let nuke: Option<usize> = lines.iter().flatten().find(|w| w[1] == "nuke").map(|w| w[0].parse().unwrap());
    let skill_line = |w: &Vec<String>| w[1] != "mus" && w[1] != "nuke";
    let auto_mouse = std::env::var_os("PARITET_MUS").is_some();
    let list: Option<Vec<(usize, u16, Option<usize>)>> = lines.as_ref().filter(|l| l.iter().any(skill_line)).map(|l| {
        l.iter()
            .filter(|w| skill_line(w))
            .map(|w| {
                let skill = u16::from_str_radix(w[1].trim_start_matches("0x"), 16).unwrap();
                (w[0].parse().unwrap(), skill, w.get(2).map(|v| v.parse().unwrap()))
            })
            .collect()
    });
    let skills: Vec<u16> = level.skills.iter().zip(level.counts).filter(|(s, c)| **s != 0 && *c != 0).map(|(s, _)| *s).collect();
    let skills: Vec<u16> = match std::env::var("PARITET_SKILLS") {
        Ok(v) if !v.is_empty() => v.split(',').map(|s| u16::from_str_radix(s.trim(), 16).unwrap()).filter(|s| skills.contains(s)).collect(),
        _ => skills,
    };

    let (mut trace, mut lems, mut script) = (String::new(), Vec::new(), Vec::new());
    let (mut mouse, mut mice, mut fans) = (None::<(i16, i16, u8)>, Vec::new(), Vec::new());
    let mut given = 0;
    let mut pictures = billede::Pictures::new(&src, &prog, out);
    let mut last_given = None;
    let mut heard = String::new();
    let mut was_left = false;
    let seed: Option<u64> = std::env::var("PARITET_SEED").ok().filter(|v| !v.is_empty()).map(|v| v.parse().unwrap());
    let mut dice = Dice(seed.unwrap_or(0).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (n as u64 + 1) << 32 ^ 0x2545_f491);
    let (mut wild, mut next_give) = (Wild::default(), 20);
    for i in 0..passes {
        // Evnen gives efter trinnene: se paa en kopi, hvem der kan faa den der.
        let wanted = match &list {
            Some(list) => list.iter().find(|a| a.0 == i).map(|a| (a.1, a.2)),
            None if seed.is_some() => (i >= next_give && !skills.is_empty()).then(|| {
                next_give = i + 1 + dice.roll(40);
                (skills[dice.roll(skills.len())], None)
            }),
            None => (i >= 60 && i % 25 == 10 && !skills.is_empty()).then(|| (skills[given % skills.len()], None)),
        };
        if let Some(&(_, x, y, keys)) = moves.iter().rfind(|m| m.0 == i) {
            mouse = Some((x, y, keys));
        }
        if auto_mouse {
            // ved en figur, skiftevis til hoejre og venstre; viften hver anden periode
            let here: Vec<_> = s.lems.iter().filter(|l| !l.gone()).collect();
            if let Some(l) = here.get(i / 50 % here.len().max(1)) {
                let fan = i % 200 >= 100;
                let held = if fan { i % 25 < 12 } else { (18..21).contains(&(i % 25)) };
                let dx = if i / 25 % 2 == 0 { 48 } else { -48 };
                mouse = Some(((l.x + dx).max(0), (l.y - 24).max(0), held as u8 | (fan as u8) << 1));
            }
        }
        if seed.is_some() {
            mouse = Some(wild.step(&s, &mut dice));
        }
        // Musen kan ikke staa under det nederste billede (dér er panelet).
        if let Some(m) = &mut mouse {
            m.1 = m.1.min((level.max_scroll.1 & !15) + 175);
        }
        let mut input = Input::default();
        if let Some((x, y, keys)) = mouse {
            // Billedet flyttes, saa punktet ligger over panelet; musen gives paa skaermen.
            let (lo, hi) = (level.min_scroll, level.max_scroll);
            let to = |v: i16, lo: i16, hi: i16| v.min(hi).max(lo) & !15;
            let view = (to(x - 176, lo.0, hi.0), to(y - 96, lo.1, hi.1));
            input.view = Some(view);
            input.mouse = (x - view.0 - 16, y - view.1 - 16);
            input.left = keys & 1 != 0;
            input.key = ((keys & 2 != 0) != (s.mode == Mode::Fan)).then_some(Button::Fan);
            // et klik paa en figur maa ikke give den en evne: det goer spillet selv
            s.counts = [0; 8];
        } else if let Some(p) = &mut pictures {
            input.view = Some(p.view(&s, last_given));
        }
        if let Some(clicks) = nuke.map(|n| n.wrapping_sub(i)).filter(|d| *d <= 2) {
            // to klik med et trin imellem
            (input.mouse, input.left, input.key) = ((296, 165), clicks != 1, None);
        }
        // Pr. trin 16 byte til C64'en: musens sted i banen, taster og billedets sted.
        // Uden en mus staar pc'ens paa billedets oeverste venstre hjoerne.
        let view = input.view.unwrap_or(s.scroll);
        // Klik paa panelet naar ikke kernen; den faar atombomben foer naeste trin.
        let on_panel = input.mouse.1 >= 160;
        let (x, y) = (view.0 + input.mouse.0 + 16, view.1 + input.mouse.1 + 16);
        let keys = if on_panel { 0 } else { mouse.map_or(0, |m| m.2) };
        let (nuked, photo) = (s.nuke as i16, pictures.as_ref().is_some_and(|p| p.wanted(i)));
        // Et tryk i samme trin ville paa pc'en give evnen til den, musen er ved.
        let pressed = input.left && !was_left && !on_panel;
        was_left = input.left;
        let wanted = if pressed && list.is_none() { None } else { wanted };
        if let Some((skill, lemming)) = wanted {
            let lemming = lemming.or_else(|| {
                let mut after = s.clone();
                after.pass(&input);
                let can: Vec<usize> = (0..after.lems.len()).filter(|&k| takes(&after, k, skill)).collect();
                (!can.is_empty()).then(|| can[if seed.is_some() { dice.roll(can.len()) } else { given * 7 % can.len() }])
            });
            if let Some(k) = lemming {
                if k < s.lems.len() {
                    input.give = Some((k, skill));
                    last_given = Some(k);
                    script.extend_from_slice(&(i as u16).to_le_bytes());
                    script.extend_from_slice(&[k as u8, skill as u8]);
                }
            }
            given += 1;
        }
        let fan_on = s.mode == Mode::Fan;
        s.pass(&input);
        if let Some(p) = &mut pictures {
            p.take(i, &s);
        }
        // lydene, uden panelets klik (5), som ikke er kernens
        writeln!(heard, "{}", s.sounds.iter().filter(|n| **n != 5).map(|n| format!("{n:x}")).collect::<Vec<_>>().join(" ")).unwrap();
        // Rammer et nyt tryk en figur, naar det ikke objekterne (game.rs click); det
        // afgoer spillet paa C64'en selv og siger det til kernen med tast 4.
        let globals = s.globals();
        let on = |name: &str| globals.iter().find(|g| g.0 == name).unwrap_or_else(|| panic!("{name}")).1;
        let taken = pressed && !fan_on && s.over_lemming() && on("ok") != 0;
        for v in [x, y, keys as i16 | (taken as i16) << 2, nuked, view.0, view.1, photo as i16, 0] {
            mice.extend_from_slice(&v.to_le_bytes());
        }
        fans.push(s.globals().iter().find(|g| g.0 == "fan strength").map_or(0, |g| g.1) as u8);
        let active = s.lems.iter().filter(|l| !l.gone()).count();
        writeln!(trace, "{i:4} {:08x} {active:2} {:2} {}", l2_sim::state_hash(&s), s.saved, s.over as u8).unwrap();
        lems.push(s.lems.len() as u8);
        for l in &s.lems {
            for v in [l.x, l.y, l.dir, l.state, l.frame, l.fall] {
                lems.extend_from_slice(&v.to_le_bytes());
            }
            lems.extend_from_slice(&[l.turned, l.gone() as u8, l.abil, 0]);
        }
    }
    let terrain: Vec<u8> = (0..5 * PLANE as u32).flat_map(|i| s.planes.read(i).to_le_bytes()).collect();
    std::fs::write(out.join("pc.terrain"), terrain).unwrap();
    let objects: Vec<u8> = (l2_sim::mem::OBJECTS..l2_sim::mem::LINKS).step_by(2).flat_map(|a| s.m.w(a).to_le_bytes()).collect();
    std::fs::write(out.join("pc.objects"), objects).unwrap();
    std::fs::write(out.join("pc.txt"), trace).unwrap();
    std::fs::write(out.join("pc.lems"), lems).unwrap();
    std::fs::write(out.join("script.bin"), script).unwrap();
    std::fs::write(out.join("mouse.bin"), mice).unwrap();
    std::fs::write(out.join("pc.fan"), fans).unwrap();
    std::fs::write(out.join("pc.snd"), heard).unwrap();
}
