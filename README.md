# Lemmings 2 (Amiga) in Rust and Bevy

A new engine that plays the levels of the Amiga version. The rules are translated from the
original 68000 program (`../MECHANICS.md`) and compared with recordings of that program.

The game's own files are **not** part of this folder and never end up in a binary. They are read
at start from your copy of the game.

## Run

```
cargo run --release -p l2-app
```

Your copy is searched in `L2_DATA`, then `local-data/game`, then the folder this project uses on
the development machine. Options: `--data FOLDER`, `--level N` (0-119, ten per tribe, and 120-123
for practice), `--mute`, `--no-intro` (starts with the main menu), `--shot FILE` (saves a picture of the
window after three seconds and quits).

The original's scenes are there: the intro, the award of a piece of the talisman, and the ending. A
click or any key of the table but M skips the intro; the ending can be left with Esc (*not in the
original*). A scene whose files are missing is left out.

Needs Rust 1.97 or newer; Bevy is 0.20.1.

| Key | |
|---|---|
| left button | choose, give a skill, blow the fan, throw |
| right button | centre the view |
| F1-F8, Z, X | skill |
| P | pause |
| Space | fan |
| Enter | fast |
| M, S | music, lock vertical scrolling |
| Esc | start the level again; in menus, back to the main menu |
| F10 or Backspace | give up (*not in the original, which has no key for this*) |
| arrows | scroll (*not in the original*) |
| F11 | full screen (*not in the original*) |

Progress is saved in `%APPDATA%\lemmings2-bevy`, on Linux `~/.local/share/lemmings2-bevy` (`L2_SAVES`
changes that).

## Web

```
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130     # the version in Cargo.lock
sh crates/l2-app/web/build.sh                        # makes target/web
L2_DATA=<folder of the game> python3 crates/l2-app/web/serve.py
```

Then open the address it prints. `serve.py` answers this machine only and reads the game's files
from their own folder; they are not copied. A page without them (`assets/game/` beside it) asks for
the folder of your copy and reads it in the browser; nothing is sent anywhere.

The options are in the address: `?no-intro`, `?level=3`, `?mute`. The sound starts with the click on
"Play", which browsers ask for. Progress and the saved game are kept in the browser (`localStorage`).
The program is 28 MB, 6.6 MB when the server compresses it (`serve.py` does not). The browser needs
WebGL 2; the page says so if it is missing.

`node crates/l2-app/web/test.mjs` plays the page in Chromium without a window or sound (needs
Playwright): loading, intro, sound only after the click, mouse and keys, saves at the next visit, and
the choice of a folder. `BROWSER=firefox` uses Firefox, whose sound needs a sound device.

## Crates

* `l2-data`: reads the files: levels, styles, sprites, fonts, music, effects.
* `l2-sim`: the rules. No Bevy, no clock, no randomness from outside: the same input gives the same
  game. One call of `Sim::pass` is one pass of the original's main loop, 12.5 per second.
* `l2-amiga`: a small Amiga for the intro: 68000 (crate `m68k`), copper, blitter, sound and the few calls
  of the system that `l2intro` makes. The intro is the original program, run from your copy.
* `l2-app`: screens, drawing and sound mixing as plain Rust that works without a window, and
  `main.rs`, which connects them to Bevy.

## Tests

```
cargo test --release
```

Most tests that need the game's files say "skipped" without them. `original.rs` and `pictures` fail
instead; `L2_ALLOW_MISSING=1` skips the recordings, which are not part of the repository.

* `l2-sim/tests/stages.rs`: one or more small scenes per stage of the plan.
* `l2-sim/tests/original.rs`: replays recordings of the original from `../out/bevy-work` and compares
  every lemming, the terrain, sounds, clock and count after every pass. All agree:

| Recordings | Same | Passes |
|---|---|---|
| maps at the start | 124 of 124 levels | - |
| levels without input | 124 of 124 | 86,800 |
| scenes of `oracle_compare.mjs` | 16 of 16 | 916 |
| 51 skills x 6 terrains x 2 directions | 612 of 612 | 159,120 |
| random skills | 109 of 109 and 124 of 124 | 43,600 and 110,701 |
| random mouse | 124 of 124 | 173,263 |
| lemmings dropped on objects | 124 of 124 | 111,600 |

  All 51 skills occur. Kayaker and Surfer need water, so only the random sets cover them.

* `l2-app/tests/screens.rs`: a campaign from menu to second level, saving, practice, keys, all 124
  levels drawn, all music playing, and the way through the intro, the award and the ending.
* `l2-app/tests/scenes.rs`: the award and the ending against the original's own code, run in `l2-amiga`:
  every picture and every sound of three awards and of the ending, and the small map of all 124 levels.
* `l2-app/tests/pictures`: what is drawn against what the original draws, pixel by pixel: every frame
  of 123 states facing both ways, all 51 skills on built terrain both ways, and 24 real levels. It
  **fails** without the game's files. `scenes.json` holds only hashes; `node ../tools/oracle_pictures.mjs
  hashes crates/l2-app/tests/pictures/scenes.json` writes it again. To see a difference, write the
  original's pictures with its `raw` mode and use `--example anim_proof`.

Tools: `cargo run --release -p l2-app --example shots -- shots` saves pictures of every screen;
`-p l2-sim --example trace` prints what one lemming does; `--example solve` searches for a solution.

## Not done, or not checked

* The original's disk screens: there is one saved game plus automatic progress.
* The PAL/NTSC switch.
* The intro takes its time from an estimate of the 68000's and the blitter's speed, so its length can differ
  a little from a real Amiga. Its sound was measured, not listened to.
* The window was tried with mouse and keys on a virtual screen with software drawing. The page passes
  its test in Chromium. In Firefox picture, input and saves do; its sound could not be tested,
  without a sound device. Safari was not tried.
* The view of the map was compared with what the program draws in a 68000 emulator, without the pointer
  and the panel. Those, the menus and the sound were compared with its code and data only, and nothing
  with a real Amiga.

## C64-udgaven

C64-delen ligger i `c64/` og følger opskriften fra `mosefolket/c64`: delt rules-kerne, egen
C64-skærm (320×200, 16 farver, multicolour) og egen SID-syntetiserer. Plan og log fører i
`PLAN-C64.md`.

Byg (kræver llvm-mos; hukommelsesplanen står i [c64/STAMMER.md](c64/STAMMER.md)):

    cd c64 && ./build.sh          ->  c64/build/l2c64.prg

Spilskærmen (bane, panel, lemminger) laves af `crates/l2-sim/examples/c64-gfx.rs`, se
[c64/LAGRING.md](c64/LAGRING.md).

Tegninger laves af `crates/l2-data/examples/c64-art.rs` (skriver farvenumre pr. pixel plus
klassens palet) og pakkes af `c64/gen.py`, som også reducerer paletten til C64's multicolour-
farver med OKLab (se `bevy-retro/c64/picture/src/colours.rs`).

Kørsel i VICE uden vindue, med REU-emulering (512 KB):

    VICE_ROMS=<rom-mappe> c64/test/run.sh c64/build/l2c64.prg c64/build/shot.png 30000000

Fjerde argument `0` giver en kørsel uden REU; programmet siger så selv fra. På C64 Ultimate
kopieres PRG'en til SD-kortet eller lægges ind via Ultimate's HTTP-API; filen har et BASIC-stub
og starter ved `RUN`.

Krav: REU (Magic Desk) mindst 512 KB — programmet fortæller tydeligt hvis den mangler.

Ikke prøvet eller ikke klar endnu (se også loggen i `PLAN-C64.md`):

- rules-kernen (håndskrevet 6502 i `c64/asm/`) er parity-verificeret i VICE mod golden-hashes
  (1000/1001 pr. evne); live-verifikation på en ægte 6502 afventer C64 Ultimate (kriterie 62)
- grafikken kører char-kanal (40×25 celler, scrolling i cellesteg) med VIC-II sprite-overlay
  for de otte nærmeste gående lemminger; VIC-II multicolour-bitmap-mode (kriterie 63) er
  ikke verificeret — $d011-writes sad ikke i standalone-PRGs under VICE, forensik parkeret
- lyd: SID-musik og spillets egne lydeffekter, målt i VICE (`c64/test/musik.py` og `lyd.sh`,
  se `c64/MUSIK.md`), men ikke hørt af nogen i spillet
- tastatur og joystick port 2 læses via CIA1-matricen; evne-valg (QWERTZ) og giv (mellemrum)
  er verificeret headless via AUTOTEST-injektion; levende tast/joystick-test afventer
  brugerens maskine (C64U `machine input`), fordi SDL/VICE ignorerer syntetiske
  X-events og VICE ikke har headless joystick-injection
- banedata-transport via 1541-d64 er parkeret: kanal 15 og LOAD giver ingen data i denne
  VICE 3.9-konfiguration uanset drive-ROMs; alternativet er at læse chunks på C64 Ultimate
- `build.sh test`-autoplay spiller alle ti baner med indlejret handlingsplan og melder sejre
  (7 af 10 ved 250M cyklus pr. bane); baner 4, 7 og 9 vindes ikke inden for budgettet
- kriterie 62/63/66 venter på fysisk test på C64 Ultimate (matrix-injektion og ægte 6502)
