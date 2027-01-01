# Lemmings 2: The Tribes on the Commodore 64

All 120 levels of the twelve tribes and the four practice levels, all 51 skills, the menus, the map,
the medals and the talisman, the intro and the ending, the music and the sound effects. The rules are
those of the engine in this repository and are compared with it pass by pass.

The game's own files are not here. You make the C64 files yourself from your own copy of the
Amiga version of Lemmings 2.

**Has it been tried on a real machine?** An earlier build has run on a C64 Ultimate (firmware 1.2.1).
This one has only run in the VICE emulator. See [what is untested](#what-is-untested).

## What you need

* A C64, or something that acts as one, with a **16 MB REU** (memory expansion) that can be filled from
  a file: C64 Ultimate, Ultimate 64, Ultimate-II+ (or II+L) in a real C64, a MiSTer, or VICE. A plain
  C64, or one with a Commodore REU of 512 KB, cannot run it.
* Your own copy of the Amiga version of Lemmings 2, installed on a hard disk: the *folder* with the game's
  files, not disk images.
* A PC with Linux to build the files (see [Build it](#build-it)).
* Optional: a joystick, and a 1351 mouse or an adapter that acts as one. The keyboard is enough.

## Build it

You need [Rust](https://rustup.rs) 1.97 or newer, Python 3,
[llvm-mos](https://github.com/llvm-mos/llvm-mos-sdk/releases) unpacked in `~/tools/llvm-mos` (or set `MOS` to
its folder), and the repository `bevy-retro` beside this one: the music tool uses its `c64/sound`.

    L2_DATA=/path/to/Lemmings2 sh c64/alt.sh           # everything but the MiSTer files
    L2_DATA=/path/to/Lemmings2 sh c64/alt.sh mister    # those too

This takes a few minutes. Everything ends up in `c64/build/`:

| File | For |
|---|---|
| `l2c64.prg` | the program, the same for every machine |
| `l2levels.pak` (94 MB) | all data in one file: C64 Ultimate, Ultimate 64, Ultimate-II+ |
| `l2data/` (about 2000 small files, 23 MB) | the same data for VICE |
| `mister/` | the folders for the MiSTer |

The program and the data belong together. When you build again, copy **both** again. These files hold
the game's graphics, music and levels: they are for you, not for sharing.

## VICE

Any recent version of `x64sc` will do (3.9 was used). It needs the C64's three ROM files (kernal, basic, chargen). Set
`VICE_ROMS` to the folder that holds them; the scripts stop with a message if it is not set.

    sh c64/vice.sh              # the intro, then the main menu
    sh c64/vice.sh menu         # the main menu
    sh c64/vice.sh demo         # the demo of every level that has a solution
    sh c64/vice.sh 57           # the preview of level 57; 121-124 are the practice levels

To start it by hand, set the REU to 16 MB (16384 KB), give the folder `l2data` to drive 8 as a *virtual
device* (file system device, with "true drive emulation" off), and start `l2c64.prg`. Your progress is
`l2data/lemmings2.sav`. In [startapp](startapp/) there is a small program with buttons for the same.

VICE has no turbo, so busy levels run slower than they should; see [Troubleshooting](#troubleshooting).

## C64 Ultimate, Ultimate 64 and Ultimate-II+

1. Make a folder `lemmings2` in the root of an SD card or USB stick (`C64/lemmings2` works too).
2. Copy three files into it:

   | From | Name on the card |
   |---|---|
   | `c64/build/l2c64.prg` | `lemmings2.prg` |
   | `c64/build/l2levels.pak` | `l2levels.pak` |
   | `c64/lemmings2.cfg` | `lemmings2.cfg` |

3. Open `lemmings2.prg` in the machine's file browser and run it.

The `.cfg` file has the same name as the program, so newer firmware applies its settings by itself. If the
game says that the REU is too small or that there is no Command Interface, set them in the menu:

| Setting | Value |
|---|---|
| C64 and Cartridge Settings: RAM Expansion Unit | Enabled |
| C64 and Cartridge Settings: REU Size | 16 MB |
| C64 and Cartridge Settings: Command Interface | Enabled |
| U64 Specific Settings: Turbo Control (not on the Ultimate-II+) | "C64U Turbo Registers" or "U64 Turbo Registers" |

The game switches the turbo on and off by itself. Progress is saved as `lemmings2.sav` beside the pack. On
machines that can change the 16 colours (firmware 1.2.0 of the C64 Ultimate and newer), the menus and every
level use colours of their own; elsewhere the C64's normal ones are used.

An Ultimate-II+ sits in a real C64 and has no turbo: busy levels run slower.

## MiSTer

Build with `mister`, and copy what is **inside** `c64/build/mister/` to the root of the SD card:

| File | |
|---|---|
| `games/C64/Lemmings2/lemmings2.reu` | the whole game (16 MB) |
| `games/C64/Lemmings2/lemmings2.prg` | the program |
| `games/C64/Lemmings2/lemmings2.d64` | the disk your progress is saved on. **Do not overwrite yours with a new one** when you update |
| `_Computer/Lemmings 2.mgl` | starts it all |

Choose "Lemmings 2" under Computer. If the game says that its data was not found, set this once in the
core's menu (F12), choose "Save settings", and start again:

* Hardware: **REU: 16MB** (needed)
* **Turbo mode: C128** and **Turbo speed: 4x** (recommended)
* Hardware: Pot 1/2: Mouse, if you use a mouse

To start it by hand: load `lemmings2.reu`, mount `lemmings2.d64` as drive 8, and load `lemmings2.prg` last.

## Controls

Joystick and mouse may be in either port; the game finds out which is which. Without a mouse, a joystick
works in both ports.

| Do this | Joystick | Mouse | Keyboard |
|---|---|---|---|
| move the pointer; scroll at the edge | direction | move | cursor keys |
| choose, or give the skill to a lemming | fire | left button | RETURN |
| choose a skill | fire on the panel | left button | 1-8, Q W E A S D Z X, or F1-F8 |
| next / previous skill | | | + / - |
| pause | fire on the button | left button | SPACE or P |
| fast | fire on the button | left button | T |
| fan | fire on the button | left button | F; then hold fire over the level |
| nuke | fire twice on the button | left button twice | |
| centre the view on the pointer | | right button | C |
| lock vertical scrolling | | | L |
| start the level again | | | R; press it twice when some are already saved |
| end the level with those saved so far | | | M, RUN/STOP or DEL |
| music on/off | | | N |
| sound effects on/off | | | K |
| back to the main menu (in menus) | | right button | M, RUN/STOP or SPACE |
| demo (main menu, or the page of a level) | | | D |

As in the original, choosing a skill or clicking in the level ends the pause. Fire, RETURN or SPACE
skips the intro. In the main menu, clicking the four corners opens all levels.

**Demo.** D on the page of a level lets the game play that level. D in the main menu plays all levels that
have a solution in [demo/](../demo/) (91 of 120 at present), one after another, until you stop it; the next
time it goes on from the level it was stopped at. Fire, a click, M, RUN/STOP, DEL or R ends the demo and takes you
back to where you began. Pause, fast, music and sound effects work as usual; L lets go of the view, so that
you can scroll by yourself, and takes hold of it again. A demo always has 60 lemmings, and nothing of it
is saved: no medals, no opened levels. On a level without a solution, D does nothing.

A level counts as won when at least one lemming is saved, and the next level starts with those you
saved. Progress is written after every level won, and with SAVE in the main menu.

## Troubleshooting

| What you see | Do this |
|---|---|
| It says that the REU is missing or too small | Set the REU to 16 MB. On the MiSTer, load the `.reu` file after setting it |
| THE GAME DATA WAS NOT FOUND | Ultimate: switch on the Command Interface, and check that the folder is called `lemmings2` and holds `l2levels.pak`. VICE: `l2data` must be drive 8. MiSTer: load `lemmings2.reu` before the program |
| IS DAMAGED, NOT COMPLETE, OR FROM ANOTHER VERSION | Program and data are not from the same build, or the copy was cut short. Copy both again, and eject the card properly |
| YOUR PROGRESS IS NOT SAVED | The card or disk is full, write protected or gone. You can play on; it is tried again after the next level won |
| The game is slow | At 1 MHz (VICE, Ultimate-II+, MiSTer without turbo) the pace falls when more than about 40 lemmings are out: from 12.5 to 9-10 passes a second, and less when many skills are at work. The level's clock slows down with it, so nothing gets harder. Turn on the turbo where there is one |
| Loading takes about ten seconds per level | Normal in VICE and on the MiSTer without turbo, where the data is packed. With the pack on a C64 Ultimate it was measured at one second |
| After a reset, `RUN` does nothing useful | Load the program again |
| Everything plays 4 % higher on an NTSC machine | The tempo is kept, but the notes are higher because the chip's clock is faster |

## What is untested

This build has only run in VICE, where whole levels were played with mouse and keys, saved and loaded.
Not tried:

* **C64 Ultimate:** only an earlier build ran there: loading, saving, menu colours and full speed with 100
  lemmings. The colours of the levels are new and have not been seen on one, nor the mouse and the sound of
  this build.
* **Ultimate 64, Ultimate-II+ and MiSTer:** never tried. Settings and files follow their documentation and
  source code.
* **Listening:** the music and sound effects were measured against the originals, but nobody has listened
  to them in the game.
* **Windows and macOS** for building.

Known differences from the PC version are listed in [STAMMER.md](STAMMER.md) ("Kendte mangler", in Danish).

## For developers

The notes are in Danish: [STAMMER.md](STAMMER.md) (program, memory, skills, tests),
[LAGRING.md](LAGRING.md) (data, menus, controls), [PLATFORME.md](PLATFORME.md) (machines),
[MUSIK.md](MUSIK.md), [GRAFIK.md](GRAFIK.md) and [INTRO.md](INTRO.md).
