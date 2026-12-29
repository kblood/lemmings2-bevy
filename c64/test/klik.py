#!/usr/bin/env python3
"""Vaelger C64'en samme lemming som pc'en, naar der klikkes i en flok?

    python3 c64/test/klik.py BANE [BANE ...] [--trin N] [--froe N]

BANE er 1-120. Hvert andet trin klikkes der et tilfaeldigt sted ved en figur med en af banens
evner (c64-klik.rs), baade paa pc'en og gennem spillets egen kode (pick.c) i VICE. Efter hvert
trin sammenlignes alle figurer, om noget er under musen, om evnen blev givet, og panelets tal.
Vaelg baner uden gynger, kanoner og kontakter: klikkene er ogsaa deres.
Kraever L2_DATA, llvm-mos, VICE_ROMS og xvfb. Maa ikke koere samtidig med build.sh.
"""
import argparse
import glob
import os
import pathlib
import struct
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

C64 = pathlib.Path(__file__).resolve().parent.parent
ROOT = C64.parent
OUT = C64 / "build/klik"
MOS = pathlib.Path(os.environ.get("MOS", pathlib.Path.home() / "tools/llvm-mos"))
PC = 8 + 1600


def sh(cmd, **kw):
    r = subprocess.run(cmd, cwd=kw.pop("cwd", ROOT), capture_output=True, text=True, **kw)
    if r.returncode:
        sys.exit(f"fejl i {' '.join(map(str, cmd))}:\n{r.stdout}{r.stderr[-4000:]}")


def run(level, passes, seed):
    d = OUT / f"bane{level + 1}"
    d.mkdir(exist_ok=True)
    sh([ROOT / "target/release/examples/c64-klik", str(level), str(passes), str(seed), d])
    prg = d / "klik.prg"
    for end in ("", ".elf"):        # ovl.py skriver ogsaa i prg'en
        (d / f"klik.prg{end}").write_bytes((OUT / f"klik.prg{end}").read_bytes())
    sh([sys.executable, C64 / "ovl.py", prg, d / "level.reu"])
    image = bytearray((d / "level.reu").read_bytes()).ljust(16 << 20, b"\0")
    clicks = (d / "klik.bin").read_bytes()
    image[0x5C000:0x5C004] = struct.pack("<HH", passes, 0)
    image[0x80000:0x80000 + len(clicks)] = clicks
    (d / "run.reu").write_bytes(image)
    cycles = passes * int(os.environ.get("CYCLES_PER_PASS", "1500000")) + 10_000_000
    env = dict(os.environ, VICE_EXTRA=f"-reuimage {d}/run.reu -reuimagerw")
    env.pop("WAYLAND_DISPLAY", None)
    sh(["sh", C64 / "test/run.sh", prg, d / "run.png", str(cycles), "16384"], env=env)
    c64 = (d / "run.reu").read_bytes()
    if c64[0x5C002:0x5C004] != b"OK":
        return f"bane {level + 1}: naaede ikke {passes} trin; saet CYCLES_PER_PASS op", False
    pc = (d / "pc.klik").read_bytes()
    count = given = hits = refused = 0
    for i in range(passes):
        x, y, _, _, slot, left, skill = struct.unpack_from("<HHHHBBB", clicks, i * 16)
        a, b = pc[i * PC:][:PC], c64[0x100000 + i * 2048:][:2048]
        bad = [f"{n} pc {a[k]} c64 {b[k]}" for k, n in enumerate(("over", "givet", "levende", "reddede", "slut", "antal")) if a[k] != b[k]]
        for k in range(a[5]):
            l = struct.unpack_from("<hhhhhBBB", a, 8 + k * 16)
            c = struct.unpack_from("<hhhhh", b, 16 + k * 16) + (b[16 + k * 16 + 14], b[16 + k * 16 + 13], b[1616 + k])
            if l[6] and c[6]:         # vaek er vaek
                continue
            bad += [f"figur {k} {n} pc {p} c64 {q}" for n, p, q in
                    zip(("x", "y", "retning", "tilstand", "billede", "evner", "vaek", "lunte"), l, c) if p != q]
        if slot != 0xFF:
            count += 1
            hits += a[0]
            given += a[1]
            refused += a[0] and left and not a[1]
        if bad:
            return (f"bane {level + 1}: AFVIGER i trin {i} (klik {count}: ({x},{y}), evne {skill:#x}, {left} tilbage; "
                    f"mangler {b[6]:#x}): " + ", ".join(bad[:8])), False
        if a[4]:
            break
    return f"bane {level + 1}: {i + 1} trin og {count} klik ens ({hits} ramte, {given} gav evnen, {refused} blev afvist)", True


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("levels", nargs="+", type=int)
    p.add_argument("--trin", type=int, default=1500)
    p.add_argument("--froe", type=int, default=1)
    a = p.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    made = C64 / "build/ovl/objs"       # overlayene er lang tid om at blive bygget
    source = [f for pattern in ("skills/*", "lib/*", "common/*", "ovl/*", "ovl.py", "asm/*.inc") for f in C64.glob(pattern)]
    if not made.exists() or made.stat().st_mtime < max(f.stat().st_mtime for f in source):
        sh(["sh", "ovl.sh"], cwd=C64)
    objs = (C64 / "build/ovl/objs").read_text().split()
    sh([MOS / "bin/mos-c64-clang", "-Oz", "-Iasm", "-Wl,-T,build/ovl/ovl.ld", "-T", "link.ld",
        "test/klik.c", "pick.c", *sorted(glob.glob("asm/*.s", root_dir=C64)), *objs, "-o", "build/klik/klik.prg"], cwd=C64)
    sh(["cargo", "build", "-q", "--release", "-p", "l2-sim", "--example", "c64-klik"])
    ok = True
    with ThreadPoolExecutor(4) as pool:
        for text, good in pool.map(lambda n: run(n - 1, a.trin, a.froe), a.levels):
            print(text, flush=True)
            ok &= good
    sys.exit(0 if ok else 1)


main()
