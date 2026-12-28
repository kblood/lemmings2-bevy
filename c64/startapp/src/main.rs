//! Vælg en bane, og den startes i VICE. Ved siden af programmet ligger
//! `l2c64.prg`, `l2levels.pak` (120 banebilleder a 512 KB) og eventuelt
//! `vice/` og `roms/`. Ellers bruges `x64sc` fra PATH eller `L2_VICE`.
//! `--start N` starter bane N (1-120) uden vindue; resten gives videre til VICE.
#![windows_subsystem = "windows"]

use eframe::egui;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::process::{Child, Command};

const LEVEL_BYTES: usize = 512 * 1024;
const REU_BYTES: usize = 16 * 1024 * 1024;
const MUSIC: usize = 0x80000;
const MUSIC_BYTES: usize = 0x40000;
/// Stammernes melodier: pladsen i pakken og i REU'en (main.c, image.py).
const TUNES_PAK: usize = 0x484_0000;
const TUNE_SLOT: usize = 0x18000;
const FRONT: usize = 0x100000;
const CLASSIC: usize = 0x600000;
const TRIBES: [&str; 12] = ["Classic", "Beach", "Cavelem", "Circus", "Egyptian", "Highland",
    "Medieval", "Outdoor", "Polar", "Shadow", "Space", "Sports"];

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

/// Banens billede skrives til en midlertidig REU-fil, og VICE startes med den.
fn start(level: usize, hundred: bool, full: bool, mouse: bool, extra: &[String]) -> Result<Child, String> {
    let dir = here();
    let prg = dir.join("l2c64.prg");
    let pak = dir.join("l2levels.pak");
    if !prg.is_file() {
        return Err(format!("Mangler {}", prg.display()));
    }
    // Som image.py: banen paa 0, musikken paa $80000, skaermbillederne paa $100000 og de ti
    // Classic-baner paa $600000, saa spillets menu selv kan skifte bane. I pakken ligger
    // musikken efter de 120 baner og skaermbillederne efter musikken.
    let mut image = vec![0; REU_BYTES];
    File::open(&pak)
        .and_then(|mut f| {
            let mut read = |from: usize, to: &mut [u8]| {
                f.seek(SeekFrom::Start(from as u64))?;
                f.read_exact(to)
            };
            read(level * LEVEL_BYTES, &mut image[..LEVEL_BYTES])?;
            read(120 * LEVEL_BYTES, &mut image[MUSIC..MUSIC + MUSIC_BYTES])?;
            for n in 0..10 {
                read(n * LEVEL_BYTES, &mut image[CLASSIC + n * LEVEL_BYTES..][..LEVEL_BYTES])?;
            }
            let at = 120 * LEVEL_BYTES + MUSIC_BYTES;
            let mut head = [0; 8];
            read(at, &mut head)?;
            let size = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
            if &head[..4] != b"L2FE" || size > CLASSIC - FRONT {
                return Err(std::io::Error::other("pakken har ingen skærmbilleder (kør pack.py igen)"));
            }
            read(at, &mut image[FRONT..FRONT + size])?;
            for n in 0..12 {
                let to = match n {
                    0..5 => 0xB0_0000 + n * TUNE_SLOT,
                    5..10 => 0xB8_0000 + (n - 5) * TUNE_SLOT,
                    _ => 0x50_0000 + (n - 10) * TUNE_SLOT,
                };
                read(TUNES_PAK + n * TUNE_SLOT, &mut image[to..to + TUNE_SLOT])?;
            }
            Ok(())
        })
        .map_err(|e| format!("Kan ikke læse bane {} i {}: {e}", level + 1, pak.display()))?;
    if hundred {
        image[0x7f052] = 100; // antal lemminger; 0 = stammens eget
    }
    // banens nummer, saa spillets menu viser den rigtige
    image[0x7f053] = 0xB5;
    image[0x7f054] = level as u8;
    let reu = reu_file();
    std::fs::write(&reu, image).map_err(|e| format!("Kan ikke skrive {}: {e}", reu.display()))?;

    let program = vice();
    let mut cmd = Command::new(&program);
    cmd.arg("-default");
    for (option, file) in [("-kernal", "kernal-901227-03.bin"), ("-basic", "basic-901226-01.bin"), ("-chargen", "chargen-901225-01.bin")] {
        let rom = dir.join("roms").join(file);
        if rom.is_file() {
            cmd.arg(option).arg(rom);
        }
    }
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
    fn play(&mut self, level: usize) {
        // en bane ad gangen: den forrige lukkes
        if let Some(mut old) = self.running.take() {
            let _ = old.kill();
            let _ = old.wait();
        }
        match start(level, self.hundred, self.full, !self.no_mouse, &[]) {
            Ok(child) => {
                self.running = Some(child);
                self.message = format!("{} bane {} starter. Tryk RETURN på forhåndsvisningen.", TRIBES[level / 10], level % 10 + 1);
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
            egui::ComboBox::from_label("Stamme")
                .selected_text(TRIBES[self.tribe])
                .show_ui(ui, |ui| {
                    for (i, name) in TRIBES.iter().enumerate() {
                        ui.selectable_value(&mut self.tribe, i, *name);
                    }
                });
            if self.tribe != 0 {
                ui.colored_label(ui.visuals().warn_fg_color, "Kun Classic kan spilles endnu. De andre baner kan kun ses.");
            }
            ui.add_space(8.0);
            egui::Grid::new("levels").spacing([8.0, 8.0]).show(ui, |ui| {
                for lev in 0..10 {
                    if ui.add_sized([86.0, 34.0], egui::Button::new(format!("Bane {}", lev + 1))).clicked() {
                        self.play(self.tribe * 10 + lev);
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
    if args.first().is_some_and(|a| a == "--start") {
        let level = args.get(1).and_then(|a| a.parse::<usize>().ok()).filter(|n| (1..=120).contains(n)).unwrap_or(1);
        match start(level - 1, false, false, true, args.get(2..).unwrap_or(&[])) {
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
        viewport: egui::ViewportBuilder::default().with_inner_size([500.0, 540.0]).with_title("Lemmings 2 på C64"),
        ..Default::default()
    };
    if let Err(e) = eframe::run_native("l2-c64-start", options, Box::new(|_| Ok(Box::<App>::default()))) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
