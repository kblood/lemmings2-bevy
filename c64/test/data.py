#!/usr/bin/env python3
"""Hele vejen gennem spillet i VICE uden vindue og lyd, med datafilerne fra en
mappe som drev 8 (virtuelle drev), som spilleren faar dem.

  python3 test/data.py UD.png SEKUNDER [--bane N ...] [--mappe M] [--sav FIL] [--billede REU]
                       [tid:stilling ...]

tid:xN og tid:yN saetter markoeren (N i billedpunkter). Uden tid:stilling koeres build/l2c64.prg (introen, derefter hovedmenuen). Med
tid:stilling (som play.py) koeres ./build.sh script-udgaven; banernes overlay
hoerer til netop den prg, saa de banenumre (0-119), der spilles, gives med
--bane og pakkes til en kopi af mappen. --mappe: brug (og behold) mappen M.
--billede: REU-billedet ved start (image.py --start).
--sav: laeg FIL i mappen som lemmings2.sav foerst. Findes der en
lemmings2.sav bagefter, kopieres den til UD.sav. SEKUNDER er maskinens tid. Indlaesningerne udskrives med varighed."""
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
folder = opts("--mappe")
sav = opts("--sav")
start = opts("--billede")
shot, seconds, steps = pathlib.Path(args[0]).resolve(), float(args[1]), args[2:]
script = bool(steps) or bool(levels)
prg = root / ("build/l2c64-script.prg" if script else "build/l2c64.prg")
roms = pathlib.Path(os.environ.get("VICE_ROMS") or sys.exit("set VICE_ROMS to the folder with the C64 ROMs (kernal-901227-03.bin, basic-901226-01.bin, chargen-901225-01.bin)"))
MOS = pathlib.Path(os.environ.get("MOS", pathlib.Path.home() / "tools/llvm-mos")) / "bin"

with tempfile.TemporaryDirectory() as tmp:
    tmp = pathlib.Path(tmp)
    data = pathlib.Path(folder[0]).resolve() if folder else tmp / "data"
    if not data.exists():
        shutil.copytree(root / "build/l2data", data)
    for n in levels:                    # overlay til netop denne prg
        one = tmp / f"reu{n}.reu"
        shutil.copy(root / f"build/reu{n}.reu", one)
        subprocess.run([sys.executable, root / "ovl.py", prg, one], check=True, stdout=subprocess.DEVNULL)
        image = bytearray(one.read_bytes())
        image[0x7F040] = 0
        image[0x7F100:0x7F164] = bytes(100)
        sub = data / f"{n >> 3:02x}"
        for old in sub.glob(f"{n:03x}*"):
            old.unlink()
        for name, content in pack.group((n, 0, bytes(image))):
            (sub / name).write_bytes(content)
    if sav and pathlib.Path(sav[0]).exists():
        content = pathlib.Path(sav[0]).read_bytes()
        (data / "lemmings2.sav").write_bytes(content)
    # ROM'erne gennem -directory: med -kernal slaar VICE de virtuelle drev fra
    (tmp / "roms/C64").mkdir(parents=True)
    for rom in ("kernal-901227-03.bin", "basic-901226-01.bin", "chargen-901225-01.bin"):
        shutil.copy(roms / rom, tmp / "roms/C64" / rom)
    table = bytearray()
    before = 0
    for step in steps:
        at, what = step.split(":")
        delta = int(at) - before if int(at) >= before else int(at)
        before = int(at)
        arg = 0
        if what.startswith("g"):
            slot, lemming = (int(x) for x in what[1:].split("."))
            bits, arg = 0x80, lemming << 3 | slot
        elif what[0] in "xy":           # saet markoeren direkte
            n = int(what[1:])
            bits = 0x40 | n >> 8 if what[0] == "x" else 0x20
            arg = n & 0xFF
        else:
            bits = sum({"u": 1, "d": 2, "l": 4, "r": 8, "f": 16}.get(c, 0) for c in what)
        table += delta.to_bytes(2, "little") + bytes([bits, arg])
    table += b"\xff\xff\x00\x00"
    image = bytearray(pathlib.Path(start[0]).read_bytes() if start else 16 * 1024 * 1024)
    image[0x5B0000:0x5B0000 + len(table)] = table
    (tmp / "start.reu").write_bytes(image)
    # spor indlaeserens kald: borrow() henter en gruppe, give_back() er slut
    symbols = subprocess.run([MOS / "llvm-nm", f"{prg}.elf"], capture_output=True, text=True, check=True).stdout
    where = {name: int(addr, 16) for addr, _, name in (line.split() for line in symbols.splitlines() if len(line.split()) == 3)}
    watch = [name for name in ("load_group", "give_back") if name in where]
    (tmp / "mon").write_text("".join(f"trace exec {where[name]:04x}\n" for name in watch) + "x\n")
    shot.unlink(missing_ok=True)
    env = dict(os.environ, GDK_BACKEND="x11")
    env.pop("WAYLAND_DISPLAY", None)
    run = subprocess.run(
        ["xvfb-run", "-a", "x64sc", "-default", "-warp", "+sound", "-directory", f"{tmp / 'roms'}:$$",
         "-device8", "1", "-fs8", data, "+drive8truedrive", "-virtualdev8",
         "-reu", "-reusize", "16384", "-reuimage", tmp / "start.reu", "-autostartprgmode", "1",
         "-moncommands", tmp / "mon", "-monlog", "-monlogname", tmp / "monlog",
         "-limitcycles", str(int(seconds * 985248)), "-exitscreenshot", shot, "-autostart", prg],
        capture_output=True, text=True, env=env, timeout=900)
    log = (tmp / "monlog").read_text() if (tmp / "monlog").exists() else ""
    if (data / "lemmings2.sav").exists():
        shutil.copy(data / "lemmings2.sav", shot.with_suffix(".sav"))
    # "#1 (Trace  exec 9000)  ..." efterfulgt af linjen med registre og cyklusser
    start = None
    events = []
    for m in re.finditer(r"\.C:([0-9a-f]{4}).*?A:([0-9A-F]{2}) X:([0-9A-F]{2}).*?\s(\d+)\s*$", log, re.M):
        addr, a, x, cycle = int(m[1], 16), int(m[2], 16), int(m[3], 16), int(m[4])
        if addr == where.get("load_group"):
            start = (a | x << 8, cycle)
        elif addr == where.get("give_back") and start:
            events.append((start[0], start[1], cycle - start[1]))
            start = None
    for group, at, took in events:
        print(f"gruppe {group:03x} ved {at / 985248:6.1f} s: {took / 985248:5.2f} s")
    print(f"{len(events)} indlaesninger, {sum(e[2] for e in events) / 985248:.1f} s i alt")
    if not shot.exists():
        print(run.stdout[-3000:], run.stderr[-3000:])
        sys.exit("intet skaermbillede")
