#!/usr/bin/env python3
"""Maaler tegningen af spilskaermen i VICE og gemmer hvert N'te billede, saa to byg kan
sammenlignes punkt for punkt i samme trin.

    sh c64/build.sh tegn
    python3 c64/test/tegn.py MAPPE BANE [BANE ...] [--passes N] [--hvert N] [--kamera N]
                             [--antal N] [--script FIL] [--png N] [--mod MAPPE]

Resultatet laegges i MAPPE/bane<N>.reu. --mod sammenligner med en tidligere koersel: billederne
skal vaere ens i alle bits, og forskelle meldes med trin, raekke og soejle. --kamera flytter
udsnittet hoejst en celle mod den foerste figur hvert N'te trin (0 = staar stille), --antal er
antallet af lemminger (hoejst 100, ellers stammens 60), --png gemmer billedet efter trin N.
Cyklusserne er ved 1 MHz med skaerm, afbrydelser og DMA. FIL som i paritet.py.
Kraever L2_DATA, llvm-mos, VICE_ROMS og xvfb.
"""
import argparse
import os
import pathlib
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

C64 = pathlib.Path(__file__).resolve().parent.parent
ROOT = C64.parent
sys.path.insert(0, str(C64))
import image as reu_image

PRG = pathlib.Path(os.environ.get("TEGN_PRG", C64 / "build/l2c64-tegn.prg"))
FRAME = 19656
AT, TIMES, PICTURES, STEP = 0x5B0000, 0xB00000, 0xC00000, 0x2000
# maerkerne i view.c: (navn, fra, til)
PARTS = [("baggrund", 0, 1), ("objekter", 1, 2), ("effekter", 2, 3), ("figurer", 3, 4), ("vent", 4, 5),
         ("skift", 5, 6), ("i alt u. vent", None, None), ("udpeg", 6, 7), ("trinnet", 8, 9)]


def run(level, a, out):
    with tempfile.TemporaryDirectory() as tmp:
        tmp = pathlib.Path(tmp)
        args = [os.environ.get("PARITET_BIN", ROOT / "target/debug/examples/c64-paritet"), str(level), str(a.passes), tmp]
        if a.script:
            args.append(pathlib.Path(a.script).resolve())
        subprocess.run(args, check=True, stdout=subprocess.DEVNULL)
        script = (tmp / "script.bin").read_bytes()
        image = reu_image.image(level)
        image[0x7F052] = a.antal
        (tmp / "level.reu").write_bytes(image[:0x80000])
        for end in ("", ".elf"):
            (tmp / f"x.prg{end}").write_bytes(pathlib.Path(f"{PRG}{end}").read_bytes())
        subprocess.run([sys.executable, C64 / "ovl.py", tmp / "x.prg", tmp / "level.reu"], check=True)
        image[:0x80000] = (tmp / "level.reu").read_bytes()
        head = b"".join(n.to_bytes(2, "little") for n in (a.passes, len(script) // 4, a.hvert, a.kamera))
        image[AT:AT + 16] = head.ljust(16, b"\0")
        image[AT + 16:AT + 16 + len(script)] = script
        (tmp / "run.reu").write_bytes(image)
        cycles = 30_000_000 + a.passes * a.cyklusser
        env = dict(os.environ, VICE_EXTRA=f"-reuimage {tmp}/run.reu -reuimagerw")
        env.pop("WAYLAND_DISPLAY", None)
        env.setdefault("VICE_TIMEOUT", "3000")
        subprocess.run(["sh", C64 / "test/run.sh", tmp / "x.prg", tmp / "run.png", str(cycles), "16384"], env=env)
        data = (tmp / "run.reu").read_bytes()
        out.mkdir(parents=True, exist_ok=True)
        (out / f"bane{level + 1}.png").write_bytes((tmp / "run.png").read_bytes())
        if data[AT + 8:AT + 10] != b"OK":
            return f"bane {level + 1}: naaede ikke {a.passes} trin (se {out}/bane{level + 1}.png); saet --cyklusser op"
        n = (a.passes + a.hvert - 1) // a.hvert
        data = data[AT:AT + 16] + data[TIMES:TIMES + 64 * a.passes] + data[PICTURES:PICTURES + STEP * n]
        (out / f"bane{level + 1}.reu").write_bytes(data)
    return None


def times(data, passes):
    rows = []
    for i in range(passes):
        t = []
        for k in range(16):
            b = data[16 + i * 64 + k * 4:][:4]
            t.append(-((b[0] | b[1] << 8) * FRAME + (b[2] | b[3] << 8)))
        wrap = 65536 * FRAME
        rows.append([(t[y] - t[x]) % wrap if x is not None else (t[6] - t[0] - t[5] + t[4]) % wrap for _, x, y in PARTS]
                    + [data[16 + i * 64 + 40]])
    return rows


def compare(a, b, passes, hvert):
    at = 16 + 64 * passes
    bad = []
    for n in range((passes + hvert - 1) // hvert):
        x, y = a[at + n * STEP:][:STEP], b[at + n * STEP:][:STEP]
        # farve-RAM har kun fire bit
        diff = [i for i in range(8000) if x[i] != y[i] and (i < 7200 or (x[i] ^ y[i]) & 15)]
        if diff:
            i = diff[0]
            cell = i // 8 if i < 6400 else (i - 6400) % 800
            bad.append(f"trin {n * hvert}: {len(diff)} bytes ({'bitmap' if i < 6400 else 'skaerm' if i < 7200 else 'farver'}"
                       f" raekke {cell // 40} soejle {cell % 40})")
    return bad


def png(data, passes, hvert, step, path):
    from PIL import Image
    C = [(0, 0, 0), (255, 255, 255), (136, 57, 50), (103, 182, 189), (139, 63, 150), (85, 160, 73), (64, 49, 141), (191, 206, 114),
         (139, 84, 41), (87, 66, 0), (184, 105, 98), (80, 80, 80), (120, 120, 120), (148, 224, 137), (120, 105, 196), (159, 159, 159)]
    p = data[16 + 64 * passes + step // hvert * STEP:][:STEP]
    im = Image.new("RGB", (320, 160))
    for c in range(800):
        four = [0, p[6400 + c] >> 4, p[6400 + c] & 15, p[7200 + c] & 15]
        for y in range(8):
            for x in range(4):
                v = C[four[p[c * 8 + y] >> (6 - 2 * x) & 3]]
                for k in (0, 1):
                    im.putpixel((c % 40 * 8 + x * 2 + k, c // 40 * 8 + y), v)
    im.save(path)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("mappe", type=pathlib.Path)
    p.add_argument("baner", nargs="+", type=int)
    p.add_argument("--passes", type=int, default=600)
    p.add_argument("--hvert", type=int, default=2)
    p.add_argument("--kamera", type=int, default=0)
    p.add_argument("--antal", type=int, default=0)
    p.add_argument("--script")
    p.add_argument("--png", type=int)
    p.add_argument("--mod", type=pathlib.Path)
    p.add_argument("--cyklusser", type=int, default=700_000, help="loft pr. trin")
    p.add_argument("--kun-vis", action="store_true", help="koer ikke, vis en tidligere koersel")
    a = p.parse_args()
    if a.passes > 65536 or (a.passes + a.hvert - 1) // a.hvert > 512:
        p.error("hoejst 512 billeder: saet --hvert op")
    ok = True
    errors = {}
    if not a.kun_vis:
        with ThreadPoolExecutor(4) as pool:
            errors = dict(zip(a.baner, pool.map(lambda n: run(n - 1, a, a.mappe), a.baner)))
    print("cyklusser pr. billede, snit (stoerste)")
    print(f"{'bane':>5} {'ude':>4} " + " ".join(f"{n:>16}" for n, _, _ in PARTS))
    for n in a.baner:
        if errors.get(n):
            print(errors[n])
            ok = False
            continue
        data = (a.mappe / f"bane{n}.reu").read_bytes()
        rows = times(data, a.passes)
        cols = list(zip(*rows))
        print(f"{n:>5} {max(cols[-1]):>4} " + " ".join(f"{sum(c) // len(c):>8}({max(c):>6})" for c in cols[:-1]))
        if any(data[16 + i * 64 + 41] for i in range(a.passes)):
            print("      view_hover finder ikke figurerne")
            ok = False
        if a.png is not None:
            png(data, a.passes, a.hvert, a.png, a.mappe / f"bane{n}-trin{a.png}.png")
        if a.mod:
            other = (a.mod / f"bane{n}.reu").read_bytes()
            bad = compare(other, data, a.passes, a.hvert) if other[:8] == data[:8] else ["andre valg"]
            print(f"      {'alle billeder er ens' if not bad else f'{len(bad)} billeder er forskellige: ' + '; '.join(bad[:4])}")
            ok &= not bad
    sys.exit(0 if ok else 1)


main()
