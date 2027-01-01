#!/usr/bin/env python3
"""Hvilke melodier og lydeffekter spiller spillet? Koerer VICE uden vindue og lyd, logger hver
skrivning til SID'en (-sounddev dump) og sammenligner med billederne i
build/music.bin og build/tunes.bin. Foelger melodien billede for billede og melder,
naar den springer tilbage (vaelg --sekunder, saa den naar rundt). Kraever ./build.sh script og image.py's filer.
  python3 test/musik.py [--bane 0-119] [--guld] [--mappe] [--ntsc] [--sekunder N] [tid:stilling ...]
tid og stilling som i play.py (tid i billeder, 50 pr. sekund). --guld laegger en
fremgang ind med guld paa alle baner undtagen den sidste Classic-bane. --mappe:
spillet henter selv banen og melodierne fra build/l2data som drev 8."""
import os, pathlib, shutil, subprocess, sys, tempfile

args = sys.argv[1:]
def opt(name, default):
    if name in args:
        i = args.index(name)
        value = args[i + 1]
        del args[i:i + 2]
        return value
    return default
level, seconds = opt("--bane", None), int(opt("--sekunder", 30))
prg = opt("--prg", None)
ntsc = "--ntsc" in args
if ntsc:
    args.remove("--ntsc")
CLOCK = 1022730 if ntsc else 985248
gold = "--guld" in args
if gold:
    args.remove("--guld")
folder = "--mappe" in args
if folder:
    args.remove("--mappe")
root = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(root))
import image as reu_image
prg = prg or str(root / "build/l2c64-script.prg")

n = int(level) if level is not None else 0
image = reu_image.image(n, chosen=False)
full = bytes(image[:0x80000])
if folder:
    image = reu_image.start_image(n)
if level is not None:
    image[0x7f053:0x7f055] = bytes([0xB5, n])
if gold:
    # struct savefile (front.c): "L2S1", all_open, has_kept, saam 120 reddede og 120 medaljer
    save = bytearray(486)
    save[:4] = b"L2S1"
    save[6:126] = bytes([60]) * 120
    save[126:246] = bytes([3]) * 120
    image[0x5F0000:0x5F0000 + len(save)] = save
table = bytearray()
before = 0
for step in args:
    at, what = step.split(":")
    delta = int(at) - before if int(at) >= before else int(at)     # som play.py
    before = int(at)
    bits = sum({"u": 1, "d": 2, "l": 4, "r": 8, "f": 16}.get(c, 0) for c in what)
    table += delta.to_bytes(2, "little") + bytes([bits, 0])
image[0x5b0000:0x5b0004 + len(table)] = table + b"\xff\xff\x00\x00"

# melodierne: et billede som de seks frekvenser og bredde/kontrol, der skrives
def frames(data, start, count):
    out = []
    for f in range(count):
        r = data[start + f * 16:start + f * 16 + 15]
        out.append((r[0] | r[1] << 8, r[3], r[5] | r[6] << 8, r[8]))
    return out

def song(data, at):
    """(billederne, billedet den fortsaetter fra efter det sidste)"""
    assert data[at:at + 4] == b"L2TU", "gamle musikfiler: se MUSIK.md"
    n, back = (int.from_bytes(data[at + i:at + i + 2], "little") for i in (4, 6))
    return frames(data, at + 16, n), back

music = (root / "build/music.bin").read_bytes()
tunes = (root / "build/tunes.bin").read_bytes()
names = "classic beach cavelem circus egyptian highland medieval outdoor polar shadow space sports".split()
songs = {"titel": song(music, 0), "slut": song(music, 0x20000)}
for name, (at, _) in zip(names, reu_image.pack.TUNES):
    songs[name] = song(tunes, at - reu_image.pack.TUNES_AT)
WINDOW = 100                                    # to sekunder
where = {}
for name, (all_of_it, _) in songs.items():
    for i in range(len(all_of_it) - WINDOW):
        key = tuple(all_of_it[i:i + WINDOW])
        if len(set(key)) > 4:                   # stilhed og holdte toner skelner ikke
            where.setdefault(key, []).append((name, i))

with tempfile.TemporaryDirectory() as tmp:
    one, dump = os.path.join(tmp, "reu"), os.path.join(tmp, "sid")
    if level is not None:
        # stammens overlay til netop script-udgaven (som play.py)
        part = os.path.join(tmp, "level.reu")
        pathlib.Path(part).write_bytes(full)
        subprocess.run([sys.executable, str(root / "ovl.py"), prg, part], check=True, stdout=subprocess.DEVNULL)
        if not folder:
            image[:0x80000] = pathlib.Path(part).read_bytes()
            image[0x7f053:0x7f055] = bytes([0xB5, n])
    pathlib.Path(one).write_bytes(image)
    roms = os.environ.get("VICE_ROMS") or sys.exit("set VICE_ROMS to the folder with the C64 ROMs (kernal-901227-03.bin, basic-901226-01.bin, chargen-901225-01.bin)")
    machine = ["-kernal", f"{roms}/kernal-901227-03.bin", "-basic", f"{roms}/basic-901226-01.bin",
               "-chargen", f"{roms}/chargen-901225-01.bin",
               # uden drev 8: den efterlignede 1541 uden diskette faar en sjaelden gang KERNAL til
               # at vente evigt ($EEA9), naar spillet leder efter sine filer
               "-drive8type", "0"]
    if folder:                                  # som test/data.py
        data = os.path.join(tmp, "data")
        shutil.copytree(root / "build/l2data", data)
        sub = pathlib.Path(data) / f"{n >> 3:02x}"
        for old in sub.glob(f"{n:03x}*"):
            old.unlink()
        for name, content in reu_image.pack.group((n, 0, pathlib.Path(part).read_bytes())):
            (sub / name).write_bytes(content)
        shutil.copytree(roms, os.path.join(tmp, "roms/C64"))
        machine = ["-directory", os.path.join(tmp, "roms") + ":$$", "-device8", "1", "-fs8", data,
                   "+drive8truedrive", "-virtualdev8"]
    with open(os.path.join(tmp, "log"), "w") as log:
        subprocess.run(["xvfb-run", "-a", "x64sc", "-default", "-warp", "-sounddev", "dump", "-soundarg", dump,
                        *machine, "-reu", "-reusize", "16384",
                        "-reuimage", one, "-autostartprgmode", "1", *(["-ntsc"] if ntsc else []),
                        "-limitcycles", str(3_000_000 + seconds * CLOCK), "-autostart", prg],
                       stdout=log, stderr=log, env=dict(os.environ, GDK_BACKEND="x11"), timeout=3000)
    # "cyklusser-siden-sidst register vaerdi"; et billedes skrivninger kommer samlet
    clock, last, regs, pictures, touched = 0, 0, bytearray(25), [], False
    third, now = [], []                         # stemme 3: (tid, skrivningerne i billedet)
    for line in open(dump):
        part = line.split()
        if len(part) != 3 or not part[0].isdigit():
            continue
        delta, reg, value = map(int, part)
        clock += delta
        if delta > 5000 and touched:
            pictures.append((last, (regs[0] | regs[1] << 8, regs[4], regs[7] | regs[8] << 8, regs[11])))
            touched = False
        if delta > 5000 and now:
            third.append((clock - delta, now))
            now = []
        if 14 <= reg < 21:
            now.append((reg, value))
        if reg < 25:
            regs[reg] = value
        if reg == 8:                            # kun musikken og musik_select rører stemme 2
            touched, last = True, clock

# Find melodien, og foelg den saa billede for billede, ogsaa gennem springet.
states = [s for _, s in pictures]
seconds_at = lambda i: pictures[i][0] / CLOCK
i = ok = 0
while i < len(states) - WINDOW:
    hit = where.get(tuple(states[i:i + WINDOW]))
    if not hit or len(hit) > 1:                 # ukendt, eller et stykke, der findes flere steder
        i += 1
        continue
    name, at = hit[0]
    data, back = songs[name]
    print(f"{name}: genkendt ved {seconds_at(i):.1f} s (billede {at})")
    first = i
    while i < len(states) and states[i] == data[at]:
        i += 1
        at += 1
        if at == len(data):
            at = back
            if i < len(states):
                right = sum(a == b for a, b in zip(states[i:i + 200], data[back:back + 200]))
                gap = (pictures[i][0] - pictures[i - 1][0]) / (17095 if ntsc else 19656)
                print(f"  springet ved {seconds_at(i):.1f} s: fra billede {len(data) - 1} til {back},"
                      f" {gap:.2f} billeder efter det forrige; {right} af de naeste {min(200, len(states) - i)} er rigtige")
    print(f"  {i - first} billeder i traek passer praecist, til {seconds_at(i - 1):.1f} s")
    ok += 1
if not ok:
    print("ingen melodi genkendt")

# lydeffekterne: afspilleren (irq.s) toemmer stemmen og skriver saa billederne fra pladsen
effects = {}
for n in range(1, 64):
    slot = music[0x18000 + n * 512:0x18200 + n * 512]
    f = [slot[i:i + 4] for i in range(0, 512, 4)]
    f = f[:next(i for i, r in enumerate(f) if not r[2])]
    if f:
        effects[n] = [[(14, r[0]), (15, r[1]), (17, r[2]), (19, r[3] & 0xF0), (20, r[3] | 0xF0), (18, r[2] & 0xF1)] for r in f]
third = [t for t in third if t[1] != [(18, 0)]]     # music_start
i = 0
while i < len(third):
    if third[i][1] == [(18, 0), (19, 0), (20, 0)]:
        best = max(effects, key=lambda n: next((k for k, w in enumerate(effects[n]) if i + 1 + k >= len(third) or third[i + 1 + k][1] != w), len(effects[n])))
        length = next((k for k, w in enumerate(effects[best]) if i + 1 + k >= len(third) or third[i + 1 + k][1] != w), len(effects[best]))
        end = third[min(i + length, len(third) - 1)][0]
        if length:                              # 0: stemmen blev kun toemt
            print(f"effekt {best:#04x} ved {third[i][0] / CLOCK:.2f} s: {length} af {len(effects[best])} billeder paa {(end - third[i][0]) / CLOCK:.2f} s")
        i += length
    i += 1
