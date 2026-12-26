//! Comparisons with the original: the map builder against decoded levels, and whole games against
//! recordings of the program running in a 68000 emulator (`tools/record`). After every pass all that
//! `l2_sim::state` lists must be the same: lemmings, counters, flags, map, picture, objects, sounds.
//!
//! The files come from copyrighted data and are not part of the repository. Without them these tests
//! FAIL; `L2_ALLOW_MISSING=1` skips them instead. `tools/record/README.md` says how to make them.
//!
//! Variables: `L2_OUT` the project's `out` folder, `L2_RECORDINGS` the folder with the sets,
//! `L2_SURVEY=1` goes on after a difference and lists the first one of every kind, `L2_ONLY=text` only
//! files whose path contains it.

use flate2::read::MultiGzDecoder;
use l2_data::{level::Level, program::Program, source::find_folder};
use l2_sim::{Assets, Button, Input, Sim, state::{LEMMING, REGIONS, is_address}};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, atomic::{AtomicUsize, Ordering}},
};

fn env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from)
}

/// `out/` of the project.
fn out() -> PathBuf {
    env("L2_OUT").unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../../out").into())
}

/// Something these tests need is not there: a failure, unless it was asked for.
fn missing(what: &str) {
    assert!(env("L2_ALLOW_MISSING").is_some(), "missing: {what} (L2_ALLOW_MISSING=1 skips the tests that need it)");
    eprintln!("SKIPPED, missing: {what}");
}

struct Game {
    prog: Arc<Program>,
    assets: BTreeMap<usize, Arc<Assets>>,
}

impl Game {
    fn new() -> Option<Game> {
        let Some(src) = find_folder() else {
            missing("the game's files; set L2_DATA");
            return None;
        };
        let prog = Arc::new(Program::load(&src).unwrap());
        let assets = (0..12).map(|i| (i, Arc::new(Assets::load(&src, prog.clone(), i).unwrap()))).collect();
        Some(Game { prog, assets })
    }

    fn level(&self, level: usize) -> (Arc<Assets>, Arc<Level>) {
        let l = Arc::new(Level::load(&self.prog, level).unwrap());
        (self.assets[&l.style].clone(), l)
    }
}

/// Every cell of all 124 levels after the objects are built in.
#[test]
fn maps_are_built_like_the_original() {
    let Some(game) = Game::new() else { return };
    for i in 0..124 {
        let path = out().join(format!("level_decode/grids/{i:03}.json"));
        let Ok(text) = fs::read(&path) else {
            missing(&format!("{}; run tools/level_decode.py", path.display()));
            return;
        };
        let grid: Value = serde_json::from_slice(&text).unwrap();
        let (a, l) = game.level(i);
        let sim = Sim::build(a, l, 60);
        let want: Vec<u32> = grid["built"].as_array().unwrap().iter().map(|v| v.as_i64().unwrap() as u32).collect();
        assert!(want.len() >= sim.cols * sim.rows, "level {i}");
        let bad: Vec<_> = want.iter().enumerate().filter(|(i, a)| (**a ^ sim.cells.get(*i).unwrap_or(0)) << 1 != 0).take(5).collect();
        assert!(bad.is_empty(), "level {i}: {bad:x?}");
    }
    eprintln!("124 levels checked");
}

fn int(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("not a number in a recording: {v}"))
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn point(v: &Value) -> (i16, i16) {
    (int(&v[0]) as i16, int(&v[1]) as i16)
}

fn input(i: &Value) -> Input {
    let given = |k: &str| i.get(k).filter(|v| !v.is_null());
    Input {
        mouse: point(&i["m"]),
        left: given("b").is_some(),
        centre: given("c").is_some(),
        scroll: given("e").map_or((0, 0), point),
        view: given("v").map(point),
        key: given("k").map(|k| match k.as_str().unwrap() {
            "fan" => Button::Fan,
            "fast" => Button::Fast,
            "pause" => Button::Pause,
            "previous" => Button::Turn(-1),
            "next" => Button::Turn(1),
            f => Button::Skill(f[1..].parse::<usize>().unwrap() - 1),
        }),
        give: given("g").map(|g| (int(&g[0]) as usize, int(&g[1]) as u16)),
        put: given("p").map(|p| (int(&p[0]) as usize, int(&p[1]) as i16, int(&p[2]) as i16)),
    }
}

/// One scene of a recording as it is replayed.
struct Replay {
    sim: Sim,
    name: String,
    globals: Vec<String>,
    /// Passes compared.
    passes: usize,
    /// The first difference of every kind.
    wrong: BTreeMap<String, String>,
    before: Vec<l2_sim::Lem>,
    regions: Vec<Option<u32>>,
}

impl Replay {
    fn new(game: &Game, head: &Value) -> Replay {
        let (a, l) = game.level(int(&head["level"]) as usize);
        let mut sim = Sim::new(a, l, int(&head["total"]) as usize);
        if head["setup"].is_object() {
            let nums = |v: &Value| list(v).iter().map(int).collect::<Vec<_>>();
            sim.clear_map();
            for r in list(&head["setup"]["ground"]) {
                let r = nums(r);
                sim.fill(r[0] as usize, r[1] as usize, r[2] as usize, r[3] as usize);
            }
            for p in list(&head["setup"]["place"]) {
                let p = nums(p);
                sim.put_lemming(p[0] as i16, p[1] as i16, p[2] as i16, p[3] as i16);
            }
        }
        let names = |k: &str| list(&head[k]).iter().map(|v| v.as_str().unwrap().to_owned()).collect::<Vec<_>>();
        // A recording of another version of the recorder must not pass by comparing less.
        assert_eq!(names("lemming"), LEMMING, "record again: other fields");
        assert_eq!(names("regions"), REGIONS.map(|r| r.0), "record again: other regions");
        let globals = names("globals");
        assert_eq!(globals, sim.globals().into_iter().map(|g| g.0).collect::<Vec<_>>(), "record again: other values");
        Replay { sim, name: head["scene"].as_str().unwrap().into(), globals, passes: 0, wrong: BTreeMap::new(), before: Vec::new(), regions: Vec::new() }
    }

    fn differs(&mut self, kind: String, what: impl FnOnce() -> String) {
        let pass = self.passes;
        self.wrong.entry(kind).or_insert_with(|| format!("pass {pass}: {}", what()));
    }

    /// Runs a pass, or for the start only compares.
    fn step(&mut self, line: &Value, file: &Path) {
        let start = line.get("i").is_none();
        if !start {
            self.before = self.sim.lems.clone();
            self.sim.pass(&input(&line["i"]));
            self.passes += 1;
        }
        let want = list(&line["l"]);
        if want.len() != self.sim.lems.len() {
            let n = self.sim.lems.len();
            self.differs("lemmings".into(), || format!("{n} lemmings, not {}", want.len()));
        }
        for (w, l) in want.iter().zip(self.sim.lems.clone()) {
            let from = self.before.get(l.id).map_or((-1, -1), |b| (b.state, b.frame));
            let who = format!("lemming {} (from state {:x} frame {}, now {:x})", l.id, from.0, from.1, l.state);
            if w.is_i64() != l.gone() {
                self.differs("lemming gone".into(), || format!("{who} gone {}, not {}", l.gone(), w.is_i64()));
            } else if !l.gone() {
                let (have, want) = (l.fields(), list(w));
                assert_eq!(have.len(), want.len());
                // The program ran $10000 higher, so the addresses in the last two longs are that much more.
                let moved = |i: usize| {
                    let long = |hi: i32, lo: i32| (hi as u32) << 16 | lo as u16 as u32;
                    let i = 19 + (i - 19) / 2 * 2;
                    let v = long(have[i], have[i + 1]);
                    is_address(v) && long(int(&want[i]) as i32, int(&want[i + 1]) as i32) == v + 0x10000
                };
                for (i, ((name, have), want)) in LEMMING.iter().zip(have).zip(want).enumerate() {
                    if have as i64 != int(want) && !(i >= 19 && moved(i)) {
                        self.differs(format!("lemming {name}"), || format!("{who} {name} {have:x}, not {:x}", int(want)));
                    }
                }
            }
        }
        let sounds: Vec<i64> = list(&line["s"]).iter().map(int).collect();
        if !start {
            let have: Vec<i64> = self.sim.sounds.iter().map(|&s| s as i64).collect();
            if have != sounds {
                self.differs("sounds".into(), || format!("sounds {have:x?}, not {sounds:x?}"));
            }
            // The clock already runs before the first pass, so these agree only after it.
            let globals = self.sim.globals();
            assert_eq!(globals.len(), list(&line["g"]).len());
            for ((name, have), want) in globals.into_iter().zip(list(&line["g"])) {
                if have as i64 != int(want) {
                    self.differs(name.clone(), || format!("{name} is {have}, not {want}"));
                }
            }
        }
        let crcs = list(&line["r"]);
        assert_eq!(crcs.len(), REGIONS.len());
        self.regions.resize(REGIONS.len(), None);
        for (i, (region, want)) in REGIONS.iter().zip(crcs).enumerate() {
            // What is drawn is noted from the first pass on.
            if start && region.1 == 0 {
                continue;
            }
            let have = self.sim.region(i);
            if crc32fast::hash(&have) as i64 != int(want) && !self.wrong.contains_key(region.0) {
                let dir = recordings().join("diff");
                let name = format!("{}_{}_{}.bin", self.name, self.passes, region.0).replace(' ', "_");
                fs::create_dir_all(&dir).unwrap();
                fs::write(dir.join(&name), &have).unwrap();
                let (scene, pass) = (self.name.clone(), self.passes);
                self.differs(region.0.into(), || {
                    format!("{} differ; node tools/record/inspect.mjs \"{}\" \"{scene}\" {pass} \"{}\" \"{}\"", region.0, file.display(), region.0, dir.join(&name).display())
                });
            }
        }
    }
}

fn recordings() -> PathBuf {
    env("L2_RECORDINGS").unwrap_or_else(|| out().join("recordings"))
}

#[derive(Default)]
struct Found {
    scenes: usize,
    same: usize,
    passes: usize,
    /// States lemmings were in, and passes to the end of a level.
    states: BTreeSet<i16>,
    ended: usize,
    wrong: Vec<String>,
}

fn replay_file(game: &Game, file: &Path, survey: bool) -> Found {
    let mut found = Found::default();
    let mut finish = |r: Replay| {
        found.scenes += 1;
        found.same += r.wrong.is_empty() as usize;
        found.passes += r.passes;
        found.ended += r.sim.over as usize;
        assert!(r.passes > 0 && r.passes < usize::MAX, "{}: empty scene {}", file.display(), r.name);
        assert!(r.globals.len() > 40);
        if !r.wrong.is_empty() {
            let mut all: Vec<_> = r.wrong.into_values().collect();
            all.sort_by_key(|w| w[5..].split(':').next().unwrap().parse::<usize>().unwrap());
            found.wrong.push(format!("@ {} ({})\n    {}", r.name, file.file_name().unwrap().to_string_lossy(), all.join("\n    ")));
        }
    };
    let mut states = BTreeSet::new();
    let mut now: Option<Replay> = None;
    for line in BufReader::with_capacity(1 << 16, MultiGzDecoder::new(fs::File::open(file).unwrap())).lines() {
        let line: Value = serde_json::from_str(&line.unwrap_or_else(|e| panic!("{}: {e}", file.display()))).unwrap();
        if line.get("regions").is_some() {
            now.replace(Replay::new(game, &line)).into_iter().for_each(&mut finish);
            continue;
        }
        let r = now.as_mut().expect("a scene starts with its head");
        if r.wrong.is_empty() || survey {
            r.step(&line, file);
            states.extend(r.sim.lems.iter().filter(|l| !l.gone()).map(|l| l.state));
        }
    }
    now.into_iter().for_each(&mut finish);
    found.states = states;
    found
}

/// Replays every file of a set. `files`: how many a complete set has at least.
fn replay_all(set: &str, files: usize) {
    // One set at a time: each already uses many threads.
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let Some(game) = Game::new() else { return };
    let only = env("L2_ONLY").map(|p| p.to_string_lossy().into_owned());
    let dir = recordings().join(set);
    let mut all: Vec<_> = fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "gz")).collect();
    all.sort();
    if all.len() < files {
        missing(&format!("{} of {files} recordings in {}; run node tools/record/record.mjs {set}", files - all.len(), dir.display()));
        if all.is_empty() {
            return;
        }
    }
    if let Some(only) = &only {
        all.retain(|p| p.to_string_lossy().contains(only.as_str()));
    }
    let survey = env("L2_SURVEY").is_some();
    let next = AtomicUsize::new(0);
    let found = Mutex::new(Found::default());
    let threads = std::thread::available_parallelism().map_or(4, |n| (n.get() / 2).max(1));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while let Some(f) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let one = replay_file(&game, f, survey);
                    let mut f = found.lock().unwrap();
                    f.scenes += one.scenes;
                    f.same += one.same;
                    f.passes += one.passes;
                    f.ended += one.ended;
                    f.states.extend(one.states);
                    f.wrong.extend(one.wrong);
                }
            });
        }
    });
    let mut f = found.into_inner().unwrap();
    f.wrong.sort();
    eprintln!("{set}: {} of {} recordings the same, {} passes, {} to the end of the level, {} states", f.same, f.scenes, f.passes, f.ended, f.states.len());
    assert!(f.wrong.is_empty(), "{} of {} differ\n{}", f.scenes - f.same, f.scenes, f.wrong.join("\n"));
    assert!(f.scenes > 0, "nothing was compared");
}

macro_rules! sets {
    ($($(#[$doc:meta])* $name:ident $set:literal $files:literal)*) => {$(
        $(#[$doc])*
        #[test]
        fn $name() {
            replay_all($set, $files);
        }
    )*};
}
sets! {
    /// Small scenes, and every skill on built terrain facing both ways.
    built_scenes "skills" 52
    /// All levels without input, to their end.
    levels_alone "levels" 124
    /// Random skills on random lemmings, to the end.
    random_skills "random" 124
    /// Only what a player can do: mouse, buttons and keys.
    random_player "play" 124
    /// Lemmings dropped onto the objects of the levels.
    random_drops "drop" 124
}
