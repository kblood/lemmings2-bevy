//! Bevy's part: the window, the picture as a texture, keys, mouse and sound output.

use bevy::{
    app::{AppExit, RunFixedMainLoop, RunFixedMainLoopSystems},
    asset::{AssetLoader, AssetMetaCheck, LoadContext, RenderAssetUsages, io::Reader},
    audio::{AddAudioSource, ChannelCount, Decodable, SampleRate, Source as AudioStream},
    image::ImageSampler,
    input::{keyboard::KeyboardInput, mouse::MouseButtonInput},
    prelude::*,
    render::{
        render_resource::{Extent3d, TextureDimension, TextureFormat},
        view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk},
    },
    window::{CursorOptions, MonitorSelection, PrimaryWindow, WindowMode, WindowPlugin, WindowResolution},
};
use l2_app::{
    audio::{Mixer, RATE, Sounds, Stream, lock},
    canvas::{H, W},
    front::{Front, Key, Pad, Place, TICKS},
    save::Store,
};
use l2_data::{program::Program, source::{Memory, Source, file_list, scene_list}};
use l2_sim::Button;
use std::{collections::VecDeque, sync::{Arc, Mutex}, time::Duration};

const HELP: &str = "Lemmings 2 (Amiga) in Bevy

  --data FOLDER   the game's folder (default: the variable L2_DATA, then known places)
  --level N       start at level 0-119 (ten per tribe) or 120-123 (practice)
  --demo[=N]      show how all levels with a solution are done, or only level N (1-120)
  --shot FILE     save the window's picture as PNG after three seconds and leave
  --mute          without sound
  --no-intro      begin with the main menu; a click or a key ends the intro too";

#[derive(Resource, Default, Clone)]
struct Options {
    data: Option<String>,
    level: Option<usize>,
    /// All levels, or one of 0-119.
    demo: Option<Option<usize>>,
    shot: Option<String>,
    mute: bool,
    no_intro: bool,
}

/// The words of the command line; for a page those of its address, `?level=3&no-intro` or `?demo=3`. An address may
/// carry words that are not for us, and a page has nowhere to say what is wrong: those are left out.
fn words() -> Vec<String> {
    #[cfg(not(target_arch = "wasm32"))]
    return std::env::args().skip(1).collect();
    #[cfg(target_arch = "wasm32")]
    {
        let search = web_sys::window().and_then(|w| w.location().search().ok()).unwrap_or_default();
        let mut out = Vec::new();
        for part in search.trim_start_matches('?').split('&').filter(|p| !p.is_empty()) {
            let (name, value) = part.split_once('=').unwrap_or((part, ""));
            match name {
                "no-intro" | "mute" => out.push(format!("--{name}")),
                "demo" if value.is_empty() => out.push("--demo".into()),
                "demo" if demo_level(value).is_some() => out.push(format!("--demo={value}")),
                "level" if value.parse().is_ok_and(|n: usize| n < 124) => out.extend(["--level".into(), value.into()]),
                _ => {}
            }
        }
        out
    }
}

/// Counted from 1, as the files in `demo/`.
fn demo_level(number: &str) -> Option<usize> {
    number.parse().ok().filter(|n| (1..=120).contains(n)).map(|n: usize| n - 1)
}

fn options() -> Result<Options, String> {
    let mut o = Options::default();
    let mut args = words().into_iter();
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--data" => o.data = Some(value()?),
            "--level" => o.level = Some(value()?.parse().ok().filter(|n| *n < 124).ok_or("--level needs a number, 0-123")?),
            "--demo" => o.demo = Some(None),
            "--shot" => o.shot = Some(value()?),
            "--mute" => o.mute = true,
            "--no-intro" => o.no_intro = true,
            a => match a.strip_prefix("--demo=") {
                Some(n) => o.demo = Some(Some(demo_level(n).ok_or("--demo needs a number, 1-120, or none")?)),
                None => return Err(HELP.into()),
            },
        }
    }
    Ok(o)
}

/// Files of the game that a web page is still fetching from `assets/game/`.
#[derive(Resource)]
struct Fetching(Vec<(String, Handle<Blob>)>);

#[derive(Asset, TypePath)]
struct Blob(Vec<u8>);

#[derive(Default, TypePath)]
struct BlobLoader;

impl AssetLoader for BlobLoader {
    type Asset = Blob;
    type Settings = ();
    type Error = std::io::Error;
    async fn load(&self, reader: &mut dyn Reader, _: &(), _: &mut LoadContext<'_>) -> Result<Blob, std::io::Error> {
        let mut d = Vec::new();
        reader.read_to_end(&mut d).await?;
        Ok(Blob(d))
    }
}

#[derive(Resource)]
struct Game {
    front: Front,
    sounds: Option<Sounds>,
}

/// The texture the game is drawn into.
#[derive(Resource)]
struct Screen(Handle<Image>);

/// Input since the last tick.
#[derive(Resource, Default)]
struct Waiting(Pad, VecDeque<bool>);

#[derive(Asset, TypePath)]
struct Speaker(Arc<Mutex<Mixer>>);

struct SpeakerStream(Stream);

impl Iterator for SpeakerStream {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        self.0.next()
    }
}

impl AudioStream for SpeakerStream {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(2).unwrap()
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

impl Decodable for Speaker {
    type Decoder = SpeakerStream;
    fn decoder(&self) -> SpeakerStream {
        SpeakerStream(Stream::new(self.0.clone()))
    }
}

fn main() -> AppExit {
    let options = match options() {
        Ok(o) => o,
        Err(text) => {
            println!("{text}");
            return AppExit::error();
        }
    };
    let window = Window {
        title: "Lemmings 2".into(),
        resolution: WindowResolution::new(W as u32 * 3, H as u32 * 3),
        canvas: Some("#game".into()),
        fit_canvas_to_parent: true,
        ..default()
    };
    let window = WindowPlugin {
        primary_window: Some(window),
        primary_cursor_options: Some(CursorOptions { visible: false, ..default() }),
        ..default()
    };
    // The user's files have no `.meta` files beside them.
    let assets = AssetPlugin { meta_check: AssetMetaCheck::Never, ..default() };
    App::new()
        .add_plugins(DefaultPlugins.set(window).set(assets))
        .add_audio_source::<Speaker>()
        .init_asset::<Blob>()
        .init_asset_loader::<BlobLoader>()
        .insert_resource(ClearColor(Color::BLACK))
        .insert_resource(Time::<Fixed>::from_hz(TICKS as f64))
        .insert_resource(options)
        .init_resource::<Waiting>()
        .add_systems(Startup, setup)
        // Not before the game is there: a click while a page still loads would end the intro unseen.
        .add_systems(
            RunFixedMainLoop,
            collect_input.run_if(resource_exists::<Game>).in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
        )
        .add_systems(FixedUpdate, tick.run_if(resource_exists::<Game>))
        .add_systems(
            Update,
            (
                fetch.run_if(resource_exists::<Fetching>),
                show.run_if(resource_exists::<Game>),
                fit,
                full_screen,
                shoot,
            ),
        )
        .run()
}

fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>, options: Res<Options>, server: Res<AssetServer>) {
    commands.spawn((Camera2d, Msaa::Off));
    let mut image = Image::new_fill(
        Extent3d { width: W as u32, height: H as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        &[0, 0, 0, 255],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::nearest();
    let image = images.add(image);
    commands.spawn(Sprite::from_image(image.clone()));
    commands.insert_resource(Screen(image));

    match folder(&options) {
        Ok(Some(src)) => begin(&mut commands, &options, src),
        Ok(None) => {
            let load = |f: String| (f.to_ascii_lowercase(), server.load(format!("game/{f}")));
            commands.insert_resource(Fetching(file_list().into_iter().chain(scene_list()).map(load).collect()));
        }
        Err(e) => complain(&mut commands, &e),
    }
}

/// The game's folder; `None` where there are no folders.
#[cfg(not(target_arch = "wasm32"))]
fn folder(o: &Options) -> Result<Option<Arc<dyn Source>>, String> {
    use l2_data::source::{Folder, find_folder};
    let f = match &o.data {
        Some(p) => Some(Folder(p.into())),
        None => find_folder(),
    };
    f.map(|f| Some(Arc::new(f) as _)).ok_or("The game's files were not found.\nGive their folder with --data or L2_DATA.".into())
}
#[cfg(target_arch = "wasm32")]
fn folder(_: &Options) -> Result<Option<Arc<dyn Source>>, String> {
    Ok(None)
}

#[cfg(not(target_arch = "wasm32"))]
fn store() -> Box<dyn Store> {
    match l2_app::save::Files::find() {
        Some(f) => Box::new(f),
        None => Box::new(l2_app::save::Forgetful::default()),
    }
}
#[cfg(target_arch = "wasm32")]
fn store() -> Box<dyn Store> {
    Box::new(l2_app::save::Browser)
}

fn begin(commands: &mut Commands, options: &Options, src: Arc<dyn Source>) {
    let load = || -> l2_data::Result<Game> {
        let prog = Arc::new(Program::load(&*src)?);
        let sounds = if options.mute { None } else { Some(Sounds::load(src.clone(), &prog)?) };
        let mut front = Front::new(src.clone(), prog, store())?;
        if let Some(which) = options.demo {
            front.play_demo(which);
        } else if let Some(n) = options.level {
            front.jump(n)?;
        } else if !options.no_intro
            && let Err(e) = front.play_intro(RATE)
        {
            warn!("no intro: {e}");
        }
        Ok(Game { front, sounds })
    };
    match load() {
        Ok(game) => {
            if let Some(s) = &game.sounds {
                let mixer = s.mixer.clone();
                commands.queue(move |world: &mut World| {
                    let speaker = world.resource_mut::<Assets<Speaker>>().add(Speaker(mixer));
                    world.spawn(AudioPlayer(speaker));
                });
            }
            commands.insert_resource(game);
        }
        Err(e) => complain(commands, &format!("The game's files cannot be used:\n{e}")),
    }
}

fn complain(commands: &mut Commands, message: &str) {
    error!("{message}");
    commands.spawn((Text2d::new(message), TextFont::from_font_size(8.0), Transform::from_xyz(0.0, 0.0, 1.0)));
}

fn fetch(
    mut commands: Commands,
    fetching: Res<Fetching>,
    blobs: Res<Assets<Blob>>,
    server: Res<AssetServer>,
    options: Res<Options>,
) {
    // The scenes around the game can be left out.
    let spare: Vec<_> = scene_list().iter().map(|f| f.to_ascii_lowercase()).collect();
    let failed = |h: &Handle<Blob>| server.load_state(h).is_failed();
    if let Some((f, _)) = fetching.0.iter().find(|(f, h)| failed(h) && !spare.contains(f)) {
        commands.remove_resource::<Fetching>();
        complain(&mut commands, &format!("Could not fetch assets/game/{f}"));
        return;
    }
    let there = fetching.0.iter().filter(|(_, h)| !failed(h));
    let files: Option<_> = there.map(|(f, h)| Some((f.clone(), blobs.get(h)?.0.clone()))).collect();
    if let Some(files) = files {
        commands.remove_resource::<Fetching>();
        begin(&mut commands, &options, Arc::new(Memory(files)));
    }
}

const KEYS: [(KeyCode, Key); 19] = {
    use KeyCode::*;
    const fn b(b: Button) -> Key {
        Key::Level(b)
    }
    [
        (F1, b(Button::Skill(0))),
        (F2, b(Button::Skill(1))),
        (F3, b(Button::Skill(2))),
        (F4, b(Button::Skill(3))),
        (F5, b(Button::Skill(4))),
        (F6, b(Button::Skill(5))),
        (F7, b(Button::Skill(6))),
        (F8, b(Button::Skill(7))),
        (KeyP, b(Button::Pause)),
        (Space, b(Button::Fan)),
        (Enter, b(Button::Fast)),
        (KeyZ, b(Button::Turn(-1))),
        (KeyX, b(Button::Turn(1))),
        (KeyM, Key::Music),
        (KeyS, Key::LockScroll),
        (KeyD, Key::Demo),
        (Escape, Key::Escape),
        (F10, Key::Leave),
        (Backspace, Key::Leave),
    ]
};

fn collect_input(
    mut waiting: ResMut<Waiting>,
    mut pressed: MessageReader<KeyboardInput>,
    mut clicked: MessageReader<MouseButtonInput>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
) {
    let Waiting(pad, clicks) = &mut *waiting;
    // In the order they were pressed, which counts when several come between two pictures.
    for e in pressed.read().filter(|e| e.state.is_pressed() && !e.repeat) {
        pad.keys.extend(KEYS.iter().find(|(k, _)| *k == e.key_code).map(|(_, k)| *k));
    }
    // One change for every tick, however short the click, and also when both halves of a double click
    // come between two pictures.
    clicks.extend(clicked.read().filter(|e| e.button == MouseButton::Left).map(|e| e.state.is_pressed()));
    pad.right |= buttons.just_pressed(MouseButton::Right);
    let axis = |less, more| keys.pressed(more) as i16 - keys.pressed(less) as i16;
    pad.scroll = (axis(KeyCode::ArrowLeft, KeyCode::ArrowRight), axis(KeyCode::ArrowUp, KeyCode::ArrowDown));
    if let Some(window) = window {
        if let Some(p) = window.cursor_position() {
            let size = Vec2::new(window.width(), window.height());
            let at = (p - size / 2.0) / scale(size) + Vec2::new(W as f32, H as f32) / 2.0;
            pad.mouse = (at.x.floor() as i16, at.y.floor() as i16);
        } else {
            // Outside of the window the view does not keep scrolling.
            pad.mouse = (pad.mouse.0.clamp(1, 318), pad.mouse.1.clamp(1, 198));
        }
    }
}

fn tick(mut game: ResMut<Game>, mut waiting: ResMut<Waiting>, buttons: Res<ButtonInput<MouseButton>>) {
    let game = &mut *game;
    let Waiting(pad, clicks) = &mut *waiting;
    pad.left = clicks.pop_front().unwrap_or_else(|| buttons.pressed(MouseButton::Left));
    game.front.tick(pad);
    pad.keys.clear();
    pad.right = false;
    let film = std::mem::take(&mut game.front.film);
    if let Some(s) = &game.sounds {
        let mut mixer = lock(&s.mixer);
        match game.front.place() {
            Place::Intro => mixer.film(&film),
            _ => mixer.film_end(),
        }
    }
    for c in std::mem::take(&mut game.front.cues) {
        if let Some(Err(e)) = game.sounds.as_mut().map(|s| s.cue(c)) {
            warn!("{c:?}: {e}");
        }
    }
}

fn show(game: Res<Game>, screen: Res<Screen>, mut images: ResMut<Assets<Image>>) {
    if game.is_changed()
        && let Some(mut image) = images.get_mut(&screen.0)
    {
        image.data = Some(game.front.canvas.rgba());
    }
}

/// Window pixels per game pixel: whole numbers as long as the window is large enough.
fn scale(size: Vec2) -> f32 {
    let s = (size.x / W as f32).min(size.y / H as f32);
    if s >= 1.0 { s.floor() } else { s.max(0.01) }
}

fn fit(window: Option<Single<&Window, (With<PrimaryWindow>, Changed<Window>)>>, mut projection: Single<&mut Projection, With<Camera2d>>) {
    if let (Some(w), Projection::Orthographic(p)) = (window, &mut **projection) {
        p.scale = 1.0 / scale(Vec2::new(w.width(), w.height()));
    }
}

fn full_screen(keys: Res<ButtonInput<KeyCode>>, window: Option<Single<&mut Window, With<PrimaryWindow>>>) {
    if keys.just_pressed(KeyCode::F11)
        && let Some(mut w) = window
    {
        w.mode = match w.mode {
            WindowMode::Windowed => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
            _ => WindowMode::Windowed,
        };
    }
}

/// `--shot`.
fn shoot(mut commands: Commands, options: Res<Options>, time: Res<Time<Real>>, mut asked: Local<bool>) {
    let Some(file) = &options.shot else { return };
    if !*asked && time.elapsed_secs() > 3.0 {
        *asked = true;
        let mut save = save_to_disk(file.clone());
        commands.spawn(Screenshot::primary_window()).observe(
            move |shot: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
                save(shot);
                exit.write(AppExit::Success);
            },
        );
    }
}
