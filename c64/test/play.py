#!/usr/bin/env python3
"""Spiller en bane i VICE med en tabel af joystickstillinger og gemmer et
skaermbillede. Kraever ./build.sh script og en reu<N>.reu med grafik.
  python3 test/play.py <skud.png> <billeder> [--bane N] [--antal N] [--menu] [tid:stilling ...]
Et tryk paa fire (efter ca. billede 300, naar menuen er hentet) starter banen.
tid er i skaermbilleder (50 pr. sekund); stilling er bogstaver af
u d l r f (fire), eller - for slip. tid:gP.L giver lemming L evnen paa plads P
(0-7) uden at sigte; tid:mX.Y saetter sigtekornet (og bruger to linjer)."""
import os, subprocess, sys, tempfile

args = sys.argv[1:]
def opt(name, default):
    if name in args:
        i = args.index(name)
        value = int(args[i + 1])
        del args[i:i + 2]
        return value
    return default
level, total = opt("--bane", 0), opt("--antal", 0)
menu = "--menu" in args                        # begynd i hovedmenuen
if menu:
    args.remove("--menu")
shot, frames, steps = args[0], int(args[1]), args[2:]
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, root)
import image as reu_image
# banen alene: tabellen ligger i dens billede, og en kopi af banen ville overskrive den
image = reu_image.image(level, chosen=False)
image[0x7f052] = total
if not menu:
    image[0x7f053:0x7f055] = bytes([0xB5, level])   # menuen aabner banens forhaandsvisning
# stammens overlay til netop script-udgaven (./build.sh script skriver det ikke selv)
with tempfile.TemporaryDirectory() as tmp:
    one = os.path.join(tmp, "level.reu")
    with open(one, "wb") as f:
        f.write(image[:0x80000])
    subprocess.run([sys.executable, f"{root}/ovl.py", f"{root}/build/l2c64-script.prg", one], check=True, stdout=subprocess.DEVNULL)
    with open(one, "rb") as f:
        image[:0x80000] = f.read()
table = bytearray()
before = 0
for step in steps:
    at, what = step.split(":")
    # tabellen har tiden siden forrige linje; et mindre tal er en ny bane
    delta = int(at) - before if int(at) >= before else int(at)
    before = int(at)
    arg = 0
    if what.startswith("m"):
        x, y = (int(v) for v in what[1:].split("."))
        table += delta.to_bytes(2, "little") + bytes([0x40 | x >> 8, x & 255])
        delta, bits, arg = 0, 0x20, y
    elif what.startswith("g"):
        slot, lemming = (int(x) for x in what[1:].split("."))
        bits, arg = 0x80, lemming << 3 | slot
    else:
        bits = sum({"u": 1, "d": 2, "l": 4, "r": 8, "f": 16}.get(c, 0) for c in what)
    table += delta.to_bytes(2, "little") + bytes([bits, arg])
table += b"\xff\xff\x00\x00"
image[0x5b0000:0x5b0000 + len(table)] = table
with tempfile.NamedTemporaryFile(suffix=".reu", delete=False) as f:
    f.write(image)
# opstarten tager omkring tre sekunder, foer billedtaelleren gaar i gang
cycles = 3_000_000 + frames * 19656
env = dict(os.environ, VICE_EXTRA=f"-reuimage {f.name} -reuimagerw")
if "VICE_ROMS" not in env:
    sys.exit("set VICE_ROMS to the folder with the C64 ROMs (kernal-901227-03.bin, basic-901226-01.bin, chargen-901225-01.bin)")
subprocess.run(["sh", f"{root}/test/run.sh", f"{root}/build/l2c64-script.prg", shot, str(cycles), "16384"], env=env)
with open(f.name, "rb") as g:
    g.seek(0x7e100)
    sb = g.read(9)
    g.seek(0x7e110)
    at = g.read(12)
print("sigtekorn", at[0] | at[1] << 8, at[2], "aktive", at[3])
print("valgt", ("evne", "pause", "atombombe", "vifte", "fart")[at[4]] if at[4] < 5 else at[4], "plads", at[5], "melodi", at[6],
      "trin", at[7], f"ur {at[8]}:{at[9]:02}", "melodien om", at[10], "lukket ud", at[11])
print("i alt", sb[2], "slut", sb[4], "reddet", sb[5], "evne", hex(sb[6]), "givet", sb[7])
os.unlink(f.name)
