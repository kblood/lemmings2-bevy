//! Plays the scenes of `scenes.json` (written by `tools/oracle_pictures.mjs`) and hands out the
//! pictures this engine draws. Shared by the test and by the example that writes PNG files.

use l2_app::{art::Art, level_view};
use l2_data::{gfx::Image, level::Level, program::Program, source::find_folder};
use l2_sim::{Assets, Input, Sim};
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};

pub fn int(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("a number, not {v}"))
}

pub fn list(v: &Value) -> &[Value] {
    v.as_array().unwrap_or_else(|| panic!("a list, not {v}"))
}

pub struct Studio {
    pub art: Art,
    prog: Arc<Program>,
    styles: BTreeMap<usize, Arc<Assets>>,
    pub plan: Value,
}

impl Studio {
    /// Panics without the game's files: a picture test that is skipped would look like a passed one.
    pub fn new() -> Studio {
        let src = find_folder().expect("the pictures can only be tested with the game's files: set L2_DATA to their folder");
        let prog = Arc::new(Program::load(&src).unwrap());
        Studio {
            art: Art::load(&src, prog.clone()).unwrap(),
            styles: (0..12).map(|i| (i, Arc::new(Assets::load(&src, prog.clone(), i).unwrap()))).collect(),
            prog,
            plan: serde_json::from_str(include_str!("scenes.json")).unwrap(),
        }
    }

    fn sim(&self, level: usize) -> Sim {
        let l = Arc::new(Level::load(&self.prog, level).unwrap());
        let mut sim = Sim::new(self.styles[&l.style].clone(), l, 60);
        sim.clear_map();
        sim
    }

    /// The colours of a level, for PNG files.
    #[allow(dead_code)]
    pub fn colours(&self, level: usize) -> [u16; 16] {
        self.styles[&(level / 10)].style.colours
    }

    /// One picture per pass of a real level, in which skills are given to walking lemmings.
    fn level(&self, s: &Value, mut each: impl FnMut(usize, &Sim, Image)) {
        let l = Arc::new(Level::load(&self.prog, int(&s["level"]) as usize).unwrap());
        let mut sim = Sim::new(self.styles[&l.style].clone(), l, 60);
        let at = |list: &'_ [Value], pass: i64| list.iter().find(|v| int(&v[0]) == pass).map(|v| (int(&v[1]), int(&v[2])));
        let mut view = None;
        for pass in 1..=int(&self.plan["level_passes"]) {
            view = at(list(&s["view"]), pass).map(|(x, y)| (x as i16, y as i16)).or(view);
            sim.pass(&Input {
                mouse: ((160 + pass * 5 % 150) as i16, (20 + pass * 3 % 130) as i16),
                left: pass % 9 == 0,
                give: at(list(&s["give"]), pass).map(|(skill, id)| (id as usize, skill as u16)),
                view,
                ..Default::default()
            });
            each(pass as usize, &sim, level_view::view(&self.art, &sim));
            if sim.over {
                break;
            }
        }
    }

    /// One picture per pass, after it.
    pub fn scene(&self, s: &Value, mut each: impl FnMut(usize, &Sim, Image)) {
        if s["ground"].is_null() {
            return self.level(s, each);
        }
        let mut sim = self.sim(int(&s["level"]) as usize);
        let ground = s["ground"].as_str().unwrap();
        for r in list(&self.plan["ground"][ground]) {
            let [x, y, w, h] = std::array::from_fn(|i| int(&r[i]) as usize);
            sim.fill(x, y, w, h);
        }
        for r in self.plan["liquid"].get(ground).map_or(&[][..], list) {
            let [c, r, w, h, kind] = std::array::from_fn(|i| int(&r[i]) as usize);
            for (j, i) in (r..r + h).flat_map(|j| (c..c + w).map(move |i| (j, i))) {
                let at = j * sim.cols + i;
                sim.cells.set(at, (kind as u32) << 22 | 0x1000);
            }
        }
        for p in list(&s["place"]) {
            let [x, y, dir, state] = std::array::from_fn(|i| int(&p[i]) as i16);
            sim.put_lemming(x, y, dir, state);
        }
        let mut inputs = list(&self.plan["inputs"][s["input"].as_str().unwrap()]).iter().peekable();
        let (mut mouse, mut left) = ((0, 0), false);
        for pass in 1..=int(&self.plan["passes"]) {
            if let Some(i) = inputs.next_if(|i| int(&i[0]) == pass) {
                (mouse, left) = ((int(&i[1]) as i16, int(&i[2]) as i16), int(&i[3]) != 0);
            }
            let give = list(&s["give"]).iter().find(|g| int(&g[0]) == pass).map(|g| (0, int(&g[1]) as u16));
            sim.pass(&Input { mouse, left, give, view: Some((0, 0)), ..Default::default() });
            each(pass as usize, &sim, level_view::view(&self.art, &sim));
            if sim.over {
                break;
            }
        }
    }

    /// One picture per frame of a state, first without and then with a permanent skill. Returns the
    /// state the lemming really got, or `None` when it is gone.
    pub fn pose(&self, s: &Value, mut each: impl FnMut(usize, Image)) -> Option<i16> {
        let mut sim = self.sim(int(&s["level"]) as usize);
        let (x, y) = (120, 100);
        let at = (y >> 3) * sim.cols + (x >> 4);
        sim.cells.set(at, 1 << 22 | 0x1000);
        let id = sim.put_lemming(x as i16, y as i16, int(&s["dir"]) as i16, 0);
        let floor = s["floor"].is_array().then(|| std::array::from_fn(|i| int(&s["floor"][i]) as usize));
        if let Some([x, y, w, h]) = floor {
            sim.fill(x, y, w, h);
        }
        for state in [&s["from"], &s["state"]].into_iter().filter(|v| v.is_i64()) {
            sim.pose(id, int(state) as i16);
        }
        // The original draws the lemming alone, on an empty screen.
        sim.shown.fill(0);
        if sim.lems[id].gone() {
            return None;
        }
        sim.scroll = (0, 0);
        (sim.sprites.clear(), sim.bobs.clear(), sim.dots.clear(), sim.paths.clear(), sim.drops.clear());
        let frames = int(&s["frames"]) as i16;
        for abil in [0, 8] {
            sim.lems[id].abil = abil;
            for f in 0..frames {
                sim.lems[id].frame = f;
                each((f + if abil != 0 { frames } else { 0 }) as usize, level_view::view(&self.art, &sim));
            }
        }
        Some(sim.lems[id].state)
    }
}

/// FNV-1a, as in the tool.
#[allow(dead_code)]
pub struct Hash(u32);

#[allow(dead_code)]
impl Hash {
    pub const START: Hash = Hash(0x811c_9dc5);

    pub fn add(&mut self, px: &[u8]) {
        self.0 = px.iter().fold(self.0, |h, &v| (h ^ v as u32).wrapping_mul(0x0100_0193));
    }

    pub fn text(&self) -> String {
        format!("{:04x}", (self.0 >> 16 ^ self.0) & 0xffff)
    }
}
