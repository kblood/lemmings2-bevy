#!/usr/bin/env python3
"""Det samlede REU-billede (samlet/) i VICE, sat op som en MiSTer: 16 MB REU med
billedet, ingen datamappe, ingen virtuelle drev, og en 1541-II (fuld efterligning)
med disketten til fremgangen. Uden vindue og lyd.

  python3 test/samlet.py UD.png SEKUNDER [--bane N ...] [--disk FIL.d64] [--tom] [--ntsc]
                         [--drev 1541|1581|ingen] [--uden-diskette] [--laas] [--tjek] [tid:stilling ...]

Uden tid:stilling og --bane koeres build/mister, som det er (byg det foerst). Ellers
koeres ./build.sh script-udgaven, som i data.py: tidsplanen staar der, og --bane er
de baner (0-119), der spilles; den foerste aabnes. --disk bruger og aendrer disketten FIL (uden: en ny).
--uden-diskette: drevet er tomt. --laas: disketten er skrivebeskyttet.
--tjek: bagefter pakkes alle grupper ud af REU'en, som spillet efterlod den: har det
skrevet i det samlede billede, fejler proeven.
--tom: uden REU-billedet. Hentningernes varighed og fremgangen paa disketten udskrives."""
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

root = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(root))
import pack  # noqa: E402

args = sys.argv[1:]


def opts(name):
    found = []
    while name in args:
        i = args.index(name)
        found.append(args[i + 1])
        del args[i:i + 2]
    return found


levels = [int(n) for n in opts("--bane")]
disks = opts("--disk")
drive = (opts("--drev") or ["1541"])[0]
empty = "--tom" in args
if empty:
    args.remove("--tom")
no_disk = "--uden-diskette" in args
if no_disk:
    args.remove("--uden-diskette")
locked = "--laas" in args
if locked:
    args.remove("--laas")
check = "--tjek" in args
if check:
    args.remove("--tjek")
ntsc = "--ntsc" in args
if ntsc:
    args.remove("--ntsc")
shot, seconds, steps = pathlib.Path(args[0]).resolve(), float(args[1]), args[2:]
script = bool(steps or levels)
prg = root / ("build/l2c64-script.prg" if script else "build/l2c64.prg")
roms = pathlib.Path(os.environ.get("VICE_ROMS") or sys.exit("set VICE_ROMS to the folder with the C64 ROMs (kernal-901227-03.bin, basic-901226-01.bin, chargen-901225-01.bin)"))
MOS = pathlib.Path(os.environ.get("MOS", pathlib.Path.home() / "tools/llvm-mos")) / "bin"


def table():
    out = bytearray()
    before = 0
    for step in steps:
        at, what = step.split(":")
        delta = int(at) - before if int(at) >= before else int(at)
        before = int(at)
        arg = 0
        if what.startswith("g"):
            slot, lemming = (int(x) for x in what[1:].split("."))
            bits, arg = 0x80, lemming << 3 | slot
        elif what[0] in "xy":
            n = int(what[1:])
            bits = 0x40 | n >> 8 if what[0] == "x" else 0x20
            arg = n & 0xFF
        else:
            bits = sum({"u": 1, "d": 2, "l": 4, "r": 8, "f": 16}.get(c, 0) for c in what)
        out += delta.to_bytes(2, "little") + bytes([bits, arg])
    return out + b"\xff\xff\x00\x00"


with tempfile.TemporaryDirectory() as tmp:
    tmp = pathlib.Path(tmp)
    made = root / "build/mister"
    if script:                          # banernes overlay hoerer til netop denne prg
        data = tmp / "data"
        shutil.copytree(root / "build/l2data", data / "l2data")
        shutil.copy(root / "build/expand.bin", data)
        shutil.copy(prg, data / "l2c64.prg")
        for n in levels:
            one = tmp / f"reu{n}.reu"
            shutil.copy(root / f"build/reu{n}.reu", one)
            subprocess.run([sys.executable, root / "ovl.py", prg, one], check=True, stdout=subprocess.DEVNULL)
            image = bytearray(one.read_bytes())
            image[0x7F040] = 0
            image[0x7F100:0x7F164] = bytes(100)
            sub = data / "l2data" / f"{n >> 3:02x}"
            for old in sub.glob(f"{n:03x}*"):
                old.unlink()
            for name, content in pack.group((n, 0, bytes(image))):
                (sub / name).write_bytes(content)
        made = tmp / "mister"
        subprocess.run(["cargo", "run", "-q", "--release", "--", "--data", data, made],
                       cwd=root / "samlet", check=True, stdout=subprocess.DEVNULL)
    files = made / "games/C64/Lemmings2"
    image = bytearray(16 << 20 if empty else (files / "lemmings2.reu").read_bytes())
    if script:
        t = table()
        image[0x5B0000:0x5B0000 + len(t)] = t
        # ingen intro; den foerste banes forhaandsvisning eller hovedmenuen
        image[0x7F053:0x7F055] = bytes([0xB5, levels[0] if levels else 255])
    (tmp / "start.reu").write_bytes(image)
    disk = pathlib.Path(disks[0]).resolve() if disks else tmp / ("save.d81" if drive == "1581" else "save.d64")
    if not disk.exists():
        if drive == "1581":
            subprocess.run(["c1541", "-format", "lemmings 2,l2", "d81", disk], check=True, stdout=subprocess.DEVNULL)
        else:
            shutil.copy(files / "lemmings2.d64", disk)
    (tmp / "roms/C64").mkdir(parents=True)
    for rom in ("kernal-901227-03.bin", "basic-901226-01.bin", "chargen-901225-01.bin"):
        shutil.copy(roms / rom, tmp / "roms/C64" / rom)
    shutil.copytree(roms.parent / "DRIVES", tmp / "roms/DRIVES")
    symbols = subprocess.run([MOS / "llvm-nm", f"{prg}.elf"], capture_output=True, text=True, check=True).stdout
    where = {name: int(addr, 16) for addr, _, name in (line.split() for line in symbols.splitlines() if len(line.split()) == 3)}
    watch = [name for name in ("load_group", "give_back", "load_save", "save_file") if name in where]
    (tmp / "mon").write_text("".join(f"trace exec {where[name]:04x}\n" for name in watch) + "x\n")
    shot.unlink(missing_ok=True)
    env = dict(os.environ, GDK_BACKEND="x11")
    env.pop("WAYLAND_DISPLAY", None)
    unit = {"1541": ["-drive8type", "1542", "+virtualdev8", "-drive8truedrive", "-8", disk],
            "1581": ["-drive8type", "1581", "+virtualdev8", "-drive8truedrive", "-8", disk],
            "ingen": ["-drive8type", "0", "+virtualdev8", "+drive8truedrive"]}[drive]
    if no_disk:
        unit = unit[:-2]
    if locked:
        unit = ["-attach8ro", *unit]
    run = subprocess.run(
        ["xvfb-run", "-a", "x64sc", "-default", "-warp", "+sound", "-directory", f"{tmp / 'roms'}:$$",
         "-ntsc" if ntsc else "-pal", *unit, "-reu", "-reusize", "16384", "-reuimage", tmp / "start.reu",
         *(["-reuimagerw"] if check else []), "-autostartprgmode", "1",
         "-moncommands", tmp / "mon", "-monlog", "-monlogname", tmp / "monlog",
         "-limitcycles", str(int(seconds * 985248)), "-exitscreenshot", shot, "-autostart", prg],
        capture_output=True, text=True, env=env, timeout=1200)
    log = (tmp / "monlog").read_text() if (tmp / "monlog").exists() else ""
    names = {where[name]: name for name in watch}
    start = None
    for m in re.finditer(r"\.C:([0-9a-f]{4}).*?A:([0-9A-F]{2}) X:([0-9A-F]{2}).*?\s(\d+)\s*$", log, re.M):
        name, cycle = names.get(int(m[1], 16)), int(m[4])
        if name == "load_group":
            start = (f"gruppe {int(m[2], 16) | int(m[3], 16) << 8:03x}", cycle)
        elif name == "give_back" and start:
            print(f"{start[0]} ved {start[1] / 985248:6.1f} s: {(cycle - start[1]) / 985248:5.2f} s")
            start = None
        elif name in ("load_save", "save_file"):
            print(f"{name} ved {cycle / 985248:6.1f} s")
    if drive != "ingen":
        print(subprocess.run(["c1541", "-attach", disk, "-dir"], capture_output=True, text=True).stdout.strip())
        sav = shot.with_suffix(".sav")
        sav.unlink(missing_ok=True)
        subprocess.run(["c1541", "-attach", disk, "-read", "lemmings2.sav", sav], capture_output=True)
        if sav.exists():
            print(f"{sav}: {sav.stat().st_size} byte, {sum(1 for b in sav.read_bytes()[6:] if b)} forskellige fra 0")
    if not shot.exists():
        print(run.stdout[-3000:], run.stderr[-3000:])
        sys.exit("intet skaermbillede")
    if check:
        used = tmp / "brugt"
        (used / "games/C64/Lemmings2").mkdir(parents=True)
        after = bytearray((tmp / "start.reu").read_bytes())
        if after == image:
            sys.exit("REU'en er ikke skrevet tilbage: intet at tjekke")
        (used / "games/C64/Lemmings2/lemmings2.reu").write_bytes(after)
        subprocess.run(["cargo", "run", "-q", "--release", "--", "--tjek", "--data", data if script else root / "build", used],
                       cwd=root / "samlet", check=True)
