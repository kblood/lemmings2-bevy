//! Bevy's part: the window, the picture as a texture, keys, mouse and sound output.

use bevy::{
    app::{AppExit, RunFixedMainLoop, RunFixedMainLoopSystems},
    asset::{AssetLoader, AssetMetaCheck, LoadContext, RenderAssetUsages, io::Reader},
    audio::{AddAudioSource, ChannelCount, Decodable, SampleRate, Source as AudioStream},
    image::ImageSampler,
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
use l2_data::{program::Program, source::{Memory, Source, file_list}};
use l2_sim::Button;
use std::{sync::{Arc, Mutex}, time::Duration};

const HELP: &str = "Lemmings 2 (Amiga) in Bevy

  --data FOLDER   the game's folder (default: the variable L2_DATA, then known places)
  --level N       start at level 0-119 (ten per tribe) or 120-123 (practice)
  --shot FILE     save the window's picture as PNG after three seconds and leave
  --mute          without sound
  --no-intro      begin with the main menu; a click or a key ends the intro too";

#[derive(Resource, Default, Clone)]
struct Options {
    data: Option<String>,
    level: Option<usize>,
    shot: Option<String>,
    mute: bool,
    no_intro: bool,
}

fn options() -> Result<Options, String> {
    let mut o = Options::default();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--data" => o.data = Some(value()?),
            "--level" => o.level = Some(value()?.parse().ok().filter(|n| *n < 124).ok_or("--level needs a number, 0-123")?),
            "--shot" => o.shot = Some(value()?),
            "--mute" => o.mute = true,
            "--no-intro" => o.no_intro = true,
            _ => return Err(HELP.into()),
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
struct Waiting(Pad);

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
        .add_systems(RunFixedMainLoop, collect_input.in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop))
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
            commands.insert_resource(Fetching(file_list().into_iter().map(load).collect()));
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
    Box::new(l2_app::save::Forgetful::default())
}

fn begin(commands: &mut Commands, options: &Options, src: Arc<dyn Source>) {
    let load = || -> l2_data::Result<Game> {
        let prog = Arc::new(Program::load(&*src)?);
        let sounds = if options.mute { None } else { Some(Sounds::load(src.clone(), &prog)?) };
        let mut front = Front::new(src.clone(), prog, store())?;
        if let Some(n) = options.level {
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
    if let Some((f, _)) = fetching.0.iter().find(|(_, h)| server.load_state(h).is_failed()) {
        commands.remove_resource::<Fetching>();
        complain(&mut commands, &format!("Could not fetch assets/game/{f}"));
        return;
    }
    let files: Option<_> = fetching.0.iter().map(|(f, h)| Some((f.clone(), blobs.get(h)?.0.clone()))).collect();
    if let Some(files) = files {
        commands.remove_resource::<Fetching>();
        begin(&mut commands, &options, Arc::new(Memory(files)));
    }
}

const KEYS: [(KeyCode, Key); 18] = {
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
        (Escape, Key::Escape),
        (F10, Key::Leave),
        (Backspace, Key::Leave),
    ]
};

fn collect_input(
    mut waiting: ResMut<Waiting>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
) {
    let pad = &mut waiting.0;
    pad.keys.extend(KEYS.iter().filter(|(k, _)| keys.just_pressed(*k)).map(|(_, k)| *k));
    // Kept until a tick has seen it, however short the click.
    pad.left |= buttons.pressed(MouseButton::Left) || buttons.just_pressed(MouseButton::Left);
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
    game.front.tick(&waiting.0);
    let pad = &mut waiting.0;
    pad.keys.clear();
    pad.right = false;
    pad.left = buttons.pressed(MouseButton::Left);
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
