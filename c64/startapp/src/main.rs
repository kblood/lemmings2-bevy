//! Start spillet i VICE: introen, hovedmenuen eller en valgt bane. Ved siden af
//! programmet ligger `l2c64.prg`, datamappen `l2data/` (pack.py), som VICE får
//! som drev 8, og eventuelt `vice/` og `roms/C64/`. Ellers bruges `x64sc` fra
//! PATH eller `L2_VICE`. `--intro`, `--menu` og `--start N` (bane 1-120) starter
//! uden vindue; resten gives videre til VICE.
#![windows_subsystem = "windows"]

use eframe::egui;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

const REU_BYTES: usize = 16 * 1024 * 1024;
/// Grupperne med introens hoved og lyd og med dens faste farver (load.h).
const INTRO_GROUPS: [u16; 2] = [0x300, 0x301];
const TRIBES: [&str; 12] = ["Classic", "Beach", "Cavelem", "Circus", "Egyptian", "Highland",
    "Medieval", "Outdoor", "Polar", "Shadow", "Space", "Sports"];

#[derive(Clone, Copy)]
enum Start {
    Intro,
    Menu,
    Level(usize),
}

fn here() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)).unwrap_or_default()
}

fn vice() -> PathBuf {
    if let Some(p) = std::env::var_os("L2_VICE") {
        return p.into();
    }
    let name = if cfg!(windows) { "x64sc.exe" } else { "x64sc" };
    let own = here().join("vice").join(name);
    if own.is_file() { own } else { name.into() }
}

fn reu_file() -> PathBuf {
    std::env::temp_dir().join(format!("l2c64-{}.reu", std::process::id()))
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

/// REU'en skrives til en midlertidig fil, og VICE startes med den og datamappen.
fn start(what: Start, hundred: bool, full: bool, mouse: bool, extra: &[String]) -> Result<Child, String> {
    let dir = here();
    let prg = dir.join("l2c64.prg");
    let data = dir.join("l2data");
    for (path, found) in [(&prg, prg.is_file()), (&data, data.is_dir())] {
        if !found {
            return Err(format!("Mangler {}", path.display()));
        }
    }
    let mut image = vec![0; REU_BYTES];
    match what {
        Start::Intro => {
            preload_intro(&data, &mut image);
        }
        // $B5 = ingen intro; banens nummer, eller 255 for hovedmenuen
        Start::Menu => image[0x7f053..0x7f055].copy_from_slice(&[0xb5, 255]),
        Start::Level(level) => image[0x7f053..0x7f055].copy_from_slice(&[0xb5, level as u8]),
    }
    if hundred {
        // antal lemminger; 0 = stammens eget. Spillet læser det kun sammen med $B5.
        image[0x7f052] = 100;
        if matches!(what, Start::Intro) {
            image[0x7f053..0x7f055].copy_from_slice(&[0xb5, 255]);
        }
    }
    let reu = reu_file();
    std::fs::write(&reu, image).map_err(|e| format!("Kan ikke skrive {}: {e}", reu.display()))?;

    let program = vice();
    let mut cmd = Command::new(&program);
    cmd.arg("-default");
    // Med -kernal og lignende slår VICE de virtuelle drev fra, så ROM'erne
    // findes gennem -directory (roms/C64/...). "$$" er VICE's egne mapper.
    let roms = dir.join("roms");
    if roms.join("C64").is_dir() {
        let mut list = roms.into_os_string();
        list.push(if cfg!(windows) { ";$$" } else { ":$$" });
        cmd.arg("-directory").arg(list);
    }
    cmd.args(["-device8", "1", "-fs8"]).arg(&data).args(["+drive8truedrive", "-virtualdev8"]);
    cmd.args(["-reu", "-reusize", "16384", "-reuimage"]).arg(&reu).args(["-autostartprgmode", "1"]);
    if mouse {
        cmd.args(["-controlport1device", "3", "-mouse"]);
    }
    if full {
        cmd.arg("-VICIIfull");
    }
    cmd.args(extra).arg("-autostart").arg(&prg);
    cmd.spawn().map_err(|e| format!("Kan ikke starte VICE ({}): {e}", program.display()))
}

#[derive(Default)]
struct App {
    tribe: usize,
    hundred: bool,
    full: bool,
    no_mouse: bool,
    running: Option<Child>,
    message: String,
}

impl App {
    fn play(&mut self, what: Start) {
        // et spil ad gangen: den forrige lukkes
        if let Some(mut old) = self.running.take() {
            let _ = old.kill();
            let _ = old.wait();
        }
        match start(what, self.hundred, self.full, !self.no_mouse, &[]) {
            Ok(child) => {
                self.running = Some(child);
                self.message = match what {
                    Start::Intro => "Introen starter. RETURN springer den over.".into(),
                    Start::Menu => "Hovedmenuen starter.".into(),
                    Start::Level(n) => format!("{} bane {} starter. Tryk RETURN på forhåndsvisningen.", TRIBES[n / 10], n % 10 + 1),
                };
            }
            Err(e) => self.message = e,
        }
    }
}

impl eframe::App for App {
    // VICE har laest filen ved start
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        let _ = std::fs::remove_file(reu_file());
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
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
            });
            ui.add_space(8.0);
            egui::ComboBox::from_label("Stamme")
                .selected_text(TRIBES[self.tribe])
                .show_ui(ui, |ui| {
                    for (i, name) in TRIBES.iter().enumerate() {
                        ui.selectable_value(&mut self.tribe, i, *name);
                    }
                });
            ui.add_space(8.0);
            egui::Grid::new("levels").spacing([8.0, 8.0]).show(ui, |ui| {
                for lev in 0..10 {
                    if ui.add_sized([86.0, 34.0], egui::Button::new(format!("Bane {}", lev + 1))).clicked() {
                        self.play(Start::Level(self.tribe * 10 + lev));
                    }
                    if lev % 5 == 4 {
                        ui.end_row();
                    }
                }
            });
            ui.add_space(8.0);
            ui.checkbox(&mut self.hundred, "100 lemminger (spillet sakker bagud uden turbo)");
            ui.checkbox(&mut self.full, "Fuld skærm");
            let mut mouse = !self.no_mouse;
            ui.checkbox(&mut mouse, "Mus (VICE holder på markøren; Alt+M slipper den)");
            self.no_mouse = !mouse;
            ui.separator();
            egui::Grid::new("keys").striped(true).show(ui, |ui| {
                for (key, does) in [
                    ("Mus", "flyt sigtekornet; venstre knap er RETURN, højre er pause"),
                    ("RETURN", "vælg i menuerne / giv evnen / tryk på panelet"),
                    ("Piletaster", "flyt sigtekornet; mod kanten scroller banen"),
                    ("1-8", "vælg evne"),
                    ("Mellemrum", "pause"),
                    ("R / M", "forfra / hovedmenu"),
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
    let args: Vec<String> = std::env::args().skip(1).collect();
    let chosen = match args.first().map(String::as_str) {
        Some("--intro") => Some((Start::Intro, 1)),
        Some("--menu") => Some((Start::Menu, 1)),
        Some("--start") => {
            let level = args.get(1).and_then(|a| a.parse::<usize>().ok()).filter(|n| (1..=120).contains(n)).unwrap_or(1);
            Some((Start::Level(level - 1), 2))
        }
        _ => None,
    };
    if let Some((what, rest)) = chosen {
        match start(what, false, false, true, args.get(rest..).unwrap_or(&[])) {
            Ok(mut child) => {
                let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(1);
                let _ = std::fs::remove_file(reu_file());
                std::process::exit(code)
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(2);
            }
        }
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([500.0, 590.0]).with_title("Lemmings 2 på C64"),
        ..Default::default()
    };
    if let Err(e) = eframe::run_native("l2-c64-start", options, Box::new(|_| Ok(Box::<App>::default()))) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
