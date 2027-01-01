//! Start spillet i VICE: introen, hovedmenuen eller en valgt bane. Ved siden af
//! programmet ligger `l2c64.prg`, datamappen `l2data/` (pack.py), som VICE får
//! som drev 8, og eventuelt `vice/` og `roms/C64/`. Ellers bruges `x64sc` fra
//! PATH eller `L2_VICE`. `--intro`, `--menu` og `--start N` (bane 1-120, øvebanerne
//! 121-124) starter uden vindue; `--demo` spiller alle baner med en løsning, og
//! `--demo N` kun bane N. Derefter kan stå `--ntsc`, og resten gives videre
//! til VICE.
#![windows_subsystem = "windows"]

use eframe::egui;
use std::ffi::OsString;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant, SystemTime};

const REU_BYTES: usize = 16 * 1024 * 1024;
/// Grupperne med introens hoved og lyd og med dens faste farver (load.h).
const INTRO_GROUPS: [u16; 2] = [0x300, 0x301];
const TRIBES: [&str; 12] = ["Classic", "Beach", "Cavelem", "Circus", "Egyptian", "Highland",
    "Medieval", "Outdoor", "Polar", "Shadow", "Space", "Sports"];
/// Øvebanerne kommer efter stammerne; de vises kun, når datamappen har dem.
const PRACTICE: usize = 4;
const LEVELS: usize = TRIBES.len() * 10 + PRACTICE;
const SAVE: &str = "lemmings2.sav";

#[derive(Clone, Copy)]
enum Start {
    Intro,
    Menu,
    Level(usize),
    /// Spillet spiller selv: en bane, eller alle med en løsning efter hinanden.
    Demo(Option<usize>),
}

fn here() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)).unwrap_or_default()
}

/// VICE ved siden af programmet (Windows-udgaven med GTK har den i `bin`), ellers fra PATH.
fn vice() -> PathBuf {
    if let Some(p) = std::env::var_os("L2_VICE").filter(|p| !p.is_empty()) {
        return p.into();
    }
    let name = if cfg!(windows) { "x64sc.exe" } else { "x64sc" };
    let own = here().join("vice");
    [own.join(name), own.join("bin").join(name)].into_iter().find(|p| p.is_file()).unwrap_or(name.into())
}

/// Kan stå på VICE's kommandolinje, som den er: Windows-udgaven kan ikke læse alle
/// bogstaver og deler mappelister ved semikolon.
fn plain(path: &Path) -> bool {
    path.to_str().is_some_and(|p| p.is_ascii() && !p.contains(';'))
}

/// REU-billedet i den midlertidige mappe, eller ved siden af programmet, hvis dens
/// navn ikke kan gives til VICE.
fn reu_file() -> PathBuf {
    let name = format!("l2c64-{}.reu", std::process::id());
    let temp = std::env::temp_dir();
    if plain(&temp) { temp.join(name) } else { here().join(name) }
}

/// Billeder fra tidligere, hvis programmet blev lukket hårdt.
fn remove_old_files() {
    for dir in [std::env::temp_dir(), here()] {
        for f in fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            let old = f.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t.as_secs() > 3600);
            if name.starts_with("l2c64-") && name.ends_with(".reu") && old {
                let _ = fs::remove_file(f.path());
            }
        }
    }
}

/// Brugerens egen kopi af fremgangen, så den overlever, at datamappen skiftes ud.
fn save_copy() -> Option<PathBuf> {
    let var = |name| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) { var("APPDATA") } else { var("XDG_DATA_HOME").or_else(|| Some(var("HOME")?.join(".local/share"))) };
    Some(base?.join("lemmings2-c64").join(SAVE))
}

fn changed(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok().filter(|m| m.len() > 0)?.modified().ok()
}

/// Kopierer den nyeste af de to over den anden.
fn sync_save(data: &Path) {
    let Some(copy) = save_copy() else { return };
    let used = data.join(SAVE);
    let (from, to) = match (changed(&used), changed(&copy)) {
        (Some(a), Some(b)) if a == b => return,
        (Some(a), b) if b.is_none_or(|b| a > b) => (&used, &copy),
        (_, Some(_)) => (&copy, &used),
        _ => return,
    };
    copy_save(from, to);
}

/// Spillet har gemt, siden `before`: brugerens egen kopi følger med. Kun den vej, så et
/// ur, der er stillet, eller et filsystem med grove tider ikke skriver over et spil i gang.
fn follow_save(data: &Path, before: &mut Option<SystemTime>) {
    let now = changed(&data.join(SAVE));
    if now.is_some() && now != *before && save_copy().is_some_and(|copy| copy_save(&data.join(SAVE), &copy)) {
        *before = now;
    }
}

fn copy_save(from: &Path, to: &Path) -> bool {
    // først under et andet navn, så en afbrudt kopiering ikke ødelægger noget
    let part = to.with_extension("ny");
    let done = to.parent().map_or(Ok(()), fs::create_dir_all).and_then(|_| fs::copy(from, &part)).and_then(|_| {
        if let Some(time) = changed(from) {
            File::options().write(true).open(&part)?.set_modified(time)?;
        }
        fs::rename(&part, to)
    });
    if done.is_err() {
        let _ = fs::remove_file(&part);
    }
    done.is_ok()
}

/// Banens første fil findes i datamappen (pack.py: mappen er nummeret / 8).
fn has_level(data: &Path, level: usize) -> bool {
    data.join(format!("{:02x}/{level:03x}000", level >> 3)).is_file()
}

/// Pakker en datafil ud i REU-billedet, som unpack.s gør (formatet: pack.py).
fn unpack(file: &[u8], reu: &mut [u8]) -> Option<()> {
    let mut at = u32::from_le_bytes([*file.get(3)?, *file.get(4)?, *file.get(5)?, 0]) as usize;
    let mut i = 6;
    loop {
        let t = *file.get(i)? as usize;
        i += 1;
        if t == 0 {
            return Some(());
        }
        if t < 0x80 {
            reu.get_mut(at..at + t)?.copy_from_slice(file.get(i..i + t)?);
            i += t;
            at += t;
        } else if t >= 0xe0 {
            let n = ((t & 31) << 8 | *file.get(i)? as usize) + 1;
            reu.get_mut(at..at + n)?.fill(*file.get(i + 1)?);
            i += 2;
            at += n;
        } else {
            let mut n = (t & 63) + 4;
            if t >= 0xc0 {
                n = ((t & 31) << 8 | *file.get(i)? as usize) + 4;
                i += 1;
            }
            let off = u16::from_le_bytes([*file.get(i)?, *file.get(i + 1)?]) as usize;
            i += 2;
            if off == 0 || off > at || at + n > reu.len() {
                return None;
            }
            // byte for byte: kilden må gerne overlappe målet
            for k in at..at + n {
                reu[k] = reu[k - off];
            }
            at += n;
        }
    }
}

/// Introen i REU'en på forhånd: hentet gennem drevet tager den knap to
/// minutter. Mangler filerne, henter spillet den selv (eller springer den over).
fn preload_intro(data: &Path, reu: &mut [u8]) -> Option<()> {
    for group in INTRO_GROUPS {
        let folder = data.join(format!("{:02x}", group >> 3));
        for part in 0.. {
            let file = std::fs::read(folder.join(format!("{group:03x}{part:03x}"))).ok()?;
            unpack(&file, reu)?;
            if file[2] & 1 != 0 {
                break;
            }
        }
    }
    reu[0x7f055] = 0x49; // load.h: INTRO_READY
    Some(())
}

#[derive(Clone, Copy, Default)]
struct Options {
    hundred: bool,
    full: bool,
    no_mouse: bool,
    ntsc: bool,
}

/// Et spil, der kører. Låsen hindrer, at to spil skriver i den samme fremgang.
struct Game {
    child: Child,
    started: Instant,
    /// Fremgangens tid i datamappen, da den sidst var ens med brugerens kopi.
    saved: Option<SystemTime>,
    _lock: Option<File>,
}

/// REU'en skrives til en midlertidig fil, og VICE startes med den og datamappen.
fn start(what: Start, o: Options, extra: &[String]) -> Result<Game, String> {
    let dir = here();
    let data = dir.join("l2data");
    if cfg!(unix) && dir.to_string_lossy().contains(':') {
        return Err(format!("Mappen {} har et kolon i navnet, og det kan VICE ikke bruge. Omdøb den.", dir.display()));
    }
    if !dir.join("l2c64.prg").is_file() {
        return Err(format!("Mangler {}.", dir.join("l2c64.prg").display()));
    }
    if !data.is_dir() || !has_level(&data, 0) {
        return Err(format!("Mangler datafilerne i {}.", data.display()));
    }
    if let Start::Level(level) | Start::Demo(Some(level)) = what && !has_level(&data, level) {
        return Err(format!("Bane {} findes ikke i {}.", level + 1, data.display()));
    }
    // Kan låsen ikke laves (mappen er skrivebeskyttet), spilles der uden, men så kan
    // fremgangen heller ikke gemmes.
    let lock = File::options().create(true).truncate(false).write(true).open(data.join("l2c64.lock")).ok();
    if let Some(f) = &lock && matches!(f.try_lock(), Err(fs::TryLockError::WouldBlock)) {
        return Err("Spillet kører allerede. Luk det først.".into());
    }
    sync_save(&data);
    let saved = changed(&data.join(SAVE));

    let mut image = vec![0; REU_BYTES];
    match what {
        Start::Intro => {
            preload_intro(&data, &mut image);
        }
        // $B5 = ingen intro; banens nummer, eller 255 for hovedmenuen; 128 + banen er dens
        // demo og 254 dem alle
        Start::Menu => image[0x7f053..0x7f055].copy_from_slice(&[0xb5, 255]),
        Start::Level(level) => image[0x7f053..0x7f055].copy_from_slice(&[0xb5, level as u8]),
        Start::Demo(level) => image[0x7f053..0x7f055].copy_from_slice(&[0xb5, level.map_or(254, |n| n as u8 | 128)]),
    }
    if o.hundred {
        // antal lemminger; 0 = stammens eget. Spillet læser det kun sammen med $B5.
        image[0x7f052] = 100;
        if matches!(what, Start::Intro) {
            image[0x7f053..0x7f055].copy_from_slice(&[0xb5, 255]);
        }
    }
    let reu = reu_file();
    fs::write(&reu, image).map_err(|e| format!("Kan ikke skrive {}: {e}", reu.display()))?;

    // VICE kører i programmets mappe og får dens filer uden mappens navn, hvis det
    // ikke kan stå på kommandolinjen
    let file = |name: &str| -> OsString { if plain(&dir) { dir.join(name).into() } else { name.into() } };
    let program = vice();
    let mut cmd = Command::new(&program);
    cmd.current_dir(&dir).arg("-default");
    // Med -kernal og lignende slår VICE de virtuelle drev fra, så ROM'erne
    // findes gennem -directory (roms/C64/...). "$$" er VICE's egne mapper.
    if dir.join("roms/C64").is_dir() {
        let mut list = file("roms");
        list.push(if cfg!(windows) { ";$$" } else { ":$$" });
        cmd.arg("-directory").arg(list);
    }
    cmd.arg(if o.ntsc { "-ntsc" } else { "-pal" });
    cmd.args(["-device8", "1", "-fs8"]).arg(file("l2data")).args(["+drive8truedrive", "-virtualdev8"]);
    let image = if reu.parent() == Some(&dir) { file(&reu.file_name().unwrap_or_default().to_string_lossy()) } else { reu.clone().into() };
    cmd.args(["-reu", "-reusize", "16384", "-reuimage"]).arg(image).args(["-autostartprgmode", "1"]);
    if !o.no_mouse {
        cmd.args(["-controlport1device", "3", "-mouse"]);
    }
    if o.full {
        cmd.arg("-VICIIfull");
    }
    cmd.args(extra).arg("-autostart").arg(file("l2c64.prg"));
    let child = cmd.spawn().map_err(|e| {
        let _ = fs::remove_file(&reu);
        if e.kind() == std::io::ErrorKind::NotFound {
            format!("Fandt ikke VICE ({}). Læg VICE i mappen {}, eller installer det, så x64sc kan startes.",
                program.display(), dir.join("vice").display())
        } else {
            format!("Kan ikke starte VICE ({}): {e}", program.display())
        }
    })?;
    Ok(Game { child, started: Instant::now(), saved, _lock: lock })
}

/// Hvorfor VICE stoppede lige efter starten, eller intet, hvis det blev lukket af spilleren.
fn early_end(game: &Game, status: std::process::ExitStatus) -> Option<String> {
    if status.success() || game.started.elapsed() > Duration::from_secs(10) {
        return None;
    }
    let roms = if here().join("roms/C64").is_dir() { "" } else {
        " Mangler C64'ens ROM-filer? Læg kernal, basic og chargen i mappen roms/C64 ved siden af programmet."
    };
    Some(format!("VICE stoppede med det samme ({status}).{roms}"))
}

#[derive(Default)]
struct App {
    tribe: usize,
    options: Options,
    running: Option<Game>,
    copied: Option<Instant>,
    message: String,
}

impl App {
    fn play(&mut self, what: Start) {
        // et spil ad gangen: den forrige lukkes
        if let Some(mut old) = self.running.take() {
            let _ = old.child.kill();
            let _ = old.child.wait();
            follow_save(&here().join("l2data"), &mut old.saved);
        }
        match start(what, self.options, &[]) {
            Ok(game) => {
                self.running = Some(game);
                self.message = match what {
                    Start::Intro => "Introen starter. RETURN springer den over.".into(),
                    Start::Menu => "Hovedmenuen starter.".into(),
                    Start::Level(n) => format!("{} bane {} starter. Tryk RETURN på forhåndsvisningen.",
                        TRIBES.get(n / 10).unwrap_or(&"Øvelse,"), n % 10 + 1),
                    Start::Demo(_) => "Demoen starter: banerne med en løsning spilles en efter en. RETURN eller et klik stopper den.".into(),
                };
            }
            Err(e) => self.message = e,
        }
    }

    /// Holder øje med spillet og kopierer fremgangen, mens det kører.
    fn watch(&mut self) {
        let Some(game) = &mut self.running else { return };
        let ended = game.child.try_wait().ok().flatten();
        if ended.is_some() || self.copied.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) {
            self.copied = Some(Instant::now());
            follow_save(&here().join("l2data"), &mut game.saved);
        }
        if let Some(status) = ended {
            self.message = early_end(game, status).unwrap_or_default();
            self.running = None;
            let _ = fs::remove_file(reu_file());
        }
    }
}

impl eframe::App for App {
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        // VICE læser filen ved start; er det lige sket, ryddes der op næste gang
        if self.running.as_ref().is_none_or(|g| g.started.elapsed() > Duration::from_secs(10)) {
            let _ = fs::remove_file(reu_file());
        }
        if let Some(game) = &mut self.running {
            follow_save(&here().join("l2data"), &mut game.saved);
        }
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.watch();
        if self.running.is_some() {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Lemmings 2 på C64");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.add_sized([180.0, 34.0], egui::Button::new("Intro og hovedmenu")).clicked() {
                    self.play(Start::Intro);
                }
                if ui.add_sized([120.0, 34.0], egui::Button::new("Hovedmenu")).clicked() {
                    self.play(Start::Menu);
                }
                if ui.add_sized([100.0, 34.0], egui::Button::new("Demo")).clicked() {
                    self.play(Start::Demo(None));
                }
            });
            ui.add_space(8.0);
            let practice = has_level(&here().join("l2data"), TRIBES.len() * 10);
            egui::ComboBox::from_label("Stamme")
                .selected_text(*TRIBES.get(self.tribe).unwrap_or(&"Øvebaner"))
                .show_ui(ui, |ui| {
                    for (i, name) in TRIBES.iter().enumerate() {
                        ui.selectable_value(&mut self.tribe, i, *name);
                    }
                    if practice {
                        ui.selectable_value(&mut self.tribe, TRIBES.len(), "Øvebaner");
                    }
                });
            ui.add_space(8.0);
            egui::Grid::new("levels").spacing([8.0, 8.0]).show(ui, |ui| {
                for lev in 0..if self.tribe < TRIBES.len() { 10 } else { PRACTICE } {
                    if ui.add_sized([86.0, 34.0], egui::Button::new(format!("Bane {}", lev + 1))).clicked() {
                        self.play(Start::Level(self.tribe * 10 + lev));
                    }
                    if lev % 5 == 4 {
                        ui.end_row();
                    }
                }
            });
            ui.add_space(8.0);
            ui.checkbox(&mut self.options.hundred, "100 lemminger (spillet sakker bagud uden turbo)");
            ui.checkbox(&mut self.options.full, "Fuld skærm");
            ui.checkbox(&mut self.options.ntsc, "NTSC (60 billeder i sekundet, som en amerikansk C64)");
            let mut mouse = !self.options.no_mouse;
            ui.checkbox(&mut mouse, "Mus (VICE holder på markøren; Alt+M slipper den)");
            self.options.no_mouse = !mouse;
            ui.separator();
            egui::Grid::new("keys").striped(true).show(ui, |ui| {
                for (key, does) in [
                    ("Mus", "flyt sigtekornet; venstre knap er RETURN, højre er pause"),
                    ("RETURN", "vælg i menuerne / giv evnen / tryk på panelet"),
                    ("Piletaster", "flyt sigtekornet; mod kanten scroller banen"),
                    ("1-8", "vælg evne"),
                    ("Mellemrum", "pause"),
                    ("R / M", "forfra / hovedmenu"),
                    ("D i menuerne", "demo: på en banes side spilles den, i hovedmenuen dem alle"),
                ] {
                    ui.strong(key);
                    ui.label(does);
                    ui.end_row();
                }
            });
            if !self.message.is_empty() {
                ui.add_space(8.0);
                ui.label(&self.message);
            }
        });
    }
}

fn main() {
    remove_old_files();
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let chosen = match args.first().map(String::as_str) {
        Some("--intro") => Some((Ok(Start::Intro), 1)),
        Some("--menu") => Some((Ok(Start::Menu), 1)),
        Some("--start") => {
            let level = args.get(1).and_then(|a| a.parse::<usize>().ok()).filter(|n| (1..=LEVELS).contains(n));
            Some((level.map(|n| Start::Level(n - 1)).ok_or(format!("--start skal have et banenummer fra 1 til {LEVELS}.")), 2))
        }
        Some("--demo") => match args.get(1).filter(|a| !a.starts_with(['-', '+'])) {
            None => Some((Ok(Start::Demo(None)), 1)),
            Some(a) => {
                let level = a.parse::<usize>().ok().filter(|n| (1..=TRIBES.len() * 10).contains(n));
                Some((level.map(|n| Start::Demo(Some(n - 1))).ok_or("--demo skal have et banenummer fra 1 til 120 eller intet.".into()), 2))
            }
        },
        _ => None,
    };
    let mut app = App::default();
    if let Some((what, rest)) = chosen {
        let mut extra = args.get(rest..).unwrap_or(&[]).to_vec();
        let options = Options { ntsc: extra.iter().any(|a| a == "--ntsc"), ..Options::default() };
        extra.retain(|a| a != "--ntsc");
        let ended = what.and_then(|what| start(what, options, &extra)).and_then(|mut game| {
            let status = game.child.wait();
            follow_save(&here().join("l2data"), &mut game.saved);
            let _ = fs::remove_file(reu_file());
            match status {
                Ok(s) => early_end(&game, s).map_or(Ok(s.code().unwrap_or(1)), Err),
                Err(e) => Err(e.to_string()),
            }
        });
        match ended {
            Ok(code) => std::process::exit(code),
            Err(e) => {
                eprintln!("{e}");
                if !cfg!(windows) {
                    std::process::exit(2);
                }
                app.message = e; // på Windows er der ingen konsol: vis det i vinduet
            }
        }
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([500.0, 600.0]).with_title("Lemmings 2 på C64"),
        ..Default::default()
    };
    if let Err(e) = eframe::run_native("l2-c64-start", options, Box::new(|_| Ok(Box::new(app)))) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
