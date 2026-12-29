#!/usr/bin/env python3
"""Sammenligner det, C64'en tegner, med pc'ens billede af det samme trin.

    python3 c64/test/billede.py BANE[/SCRIPT] ... [--trin FRA-TIL[@lemming|@x,y]] [--skills 08,0f] [--mus] [--ark "TRIN[@x,y] ..."]

BANE er 1-120 eller stamme:nr. Banen spilles ens paa pc og i VICE (samme
tildelinger som paritet.py; SCRIPT er en fil i dens format), og i de oenskede
trin (hoejst 426) tegner C64'en med spillets view.c og fx.c. Skaermene hentes ud
af REU'en punkt for punkt; crates/l2-sim/examples/c64-billede.rs maaler hver
effekt og figur og skriver c64/build/billede/bane<N>/maal.png (pc til venstre,
C64 til hoejre). --ark giver hele billeder af bestemte trin i ark.png.
Kraever L2_DATA, llvm-mos, VICE_ROMS, xvfb og banebilleder med grafik (c64-reu,
c64-gfx). --uden-byg bruger den prg, der er bygget sidst.
"""
import argparse
import os
import pathlib
import struct
import subprocess
import sys
import threading
from concurrent.futures import ThreadPoolExecutor

C64 = pathlib.Path(__file__).resolve().parent.parent
ROOT = C64.parent
BUILD = C64 / "build" / "billede"
MOS = pathlib.Path(os.environ.get("MOS", pathlib.Path.home() / "tools/llvm-mos"))
TRIBES = "classic beach cavelem circus egyptian highland medieval outdoor polar shadow space sports".split()
SHOT = 8192
LOCK = threading.Lock()


def sh(cmd, **kw):
    r = subprocess.run([str(c) for c in cmd], cwd=kw.pop("cwd", ROOT), capture_output=True, text=True, **kw)
    if r.returncode:
        sys.exit(f"fejl i {' '.join(map(str, cmd))}:\n{r.stdout}{r.stderr[-4000:]}")
    return r.stdout


def build():
    BUILD.mkdir(parents=True, exist_ok=True)
    source = [f for g in ("asm/*", "common/*.s", "lib/*", "skills/*.s", "ovl/*", "ovl.*", "build/levels.skills") for f in C64.glob(g)]
    made = C64 / "build/ovl/map"
    if not made.exists() or made.stat().st_mtime < max(f.stat().st_mtime for f in source):
        sh(["sh", "ovl.sh"], cwd=C64)
    cc = [MOS / "bin/mos-c64-clang", "-Oz", "-Wall", "-Wno-char-subscripts", "-Iasm", "-I."]
    sh([*cc, "-fno-lto", "-fnonreentrant", "-ffunction-sections", "-c", "fx.c", "-o", "build/billede/fx.o"], cwd=C64)
    # banestart (gc fjerner programstarten, som kalder menuer og indlaeser)
    sh([*cc, "-fno-lto", "-fnonreentrant", "-ffunction-sections", "-c", "start.c", "-o", "build/billede/start.o"], cwd=C64)
    sh([MOS / "bin/mos-c64-clang", "-c", "swap.S", "-Iasm", "-o", "build/billede/swap.o"], cwd=C64)
    asm = [f"asm/{n}.s" for n in "core walk terrain tribe flight reu bob anim".split()]
    objs = (C64 / "build/ovl/objs").read_text().split()
    sh([*cc, "-Wl,-T,build/ovl/ovl.ld", "-T", "link.ld", "-Wl,--no-check-sections", "-mlto-zp=60", "-Wl,-Map=build/billede/billede.map", "test/billede.c", *asm, *objs,
        "build/billede/fx.o", "build/billede/start.o", "build/billede/swap.o", "build/asm/unpack_boot.o", "-o", "build/billede/billede.prg"], cwd=C64)
    sh([sys.executable, "prg.py", "build/billede/billede.prg"], cwd=C64)


def rust():
    sh(["cargo", "build", "-q", "--release", "-p", "l2-sim", "--example", "c64-paritet", "--example", "c64-billede"])


def level_number(s):
    if ":" in s:
        t, n = s.split(":")
        return TRIBES.index(t) * 10 + int(n) - 1
    return int(s) - 1


def run(what, span, sheet):
    name, _, script_file = what.partition("/")
    level = level_number(name)
    first, last = (int(v) for v in span.split("@")[0].split("-"))
    passes = last + 1
    if last - first >= 426:
        sys.exit("hoejst 426 trin")
    d = BUILD / (f"bane{level + 1}" + (f"-{pathlib.Path(script_file).stem}" if script_file else ""))
    d.mkdir(exist_ok=True)
    tool = ROOT / "target/release/examples"
    args = [tool / "c64-paritet", level, passes, d]
    if script_file:
        args.append(pathlib.Path(script_file).resolve())
    sh(args, env=dict(os.environ, BILLEDER=span))
    # banens billede med grafik, og overlayet til netop denne prg
    (d / "level.reu").write_bytes((C64 / f"build/reu{level}.reu").read_bytes())
    with LOCK:
        sh([sys.executable, C64 / "ovl.py", BUILD / "billede.prg", d / "level.reu"])
    image = bytearray((d / "level.reu").read_bytes())
    image += bytes((16 << 20) - len(image))
    script, mouse = (d / "script.bin").read_bytes(), (d / "mouse.bin").read_bytes()
    image[0x100000:0x100004] = struct.pack("<HH", passes, len(script) // 4)
    image[0x110000:0x110000 + len(script)] = script
    image[0x120000:0x120000 + len(mouse)] = mouse
    image[0x600405] = 0x48                      # figurlisterne: billederne ligger fra $600000
    reu = d / "run.reu"
    reu.write_bytes(image)
    cycles = 12_000_000 + passes * int(os.environ.get("CYCLES_PER_PASS", "1000000")) + (last - first + 1) * 2_000_000
    sh(["sh", C64 / "test/run.sh", BUILD / "billede.prg", d / "run.png", cycles, "16384"],
       env=dict(os.environ, VICE_TIMEOUT="1500", VICE_EXTRA=f"-reuimage {reu} -reuimagerw -debugcart"))
    out = reu.read_bytes()
    reu.unlink()
    if out[0x100004:0x100006] != b"OK":
        sys.exit(f"{d}: C64-programmet blev ikke faerdigt; saet CYCLES_PER_PASS op")
    pc = (d / "pc.txt").read_text().splitlines()
    text = f"== {d.name} ({TRIBES[level // 10]} {level % 10 + 1})\n"
    for i in range(passes):
        h, active, saved, over, missing = struct.unpack_from("<IBBBB", out, 0x200000 + i * 8)
        if pc[i] != f"{i:4} {h:08x} {active:2} {saved:2} {over}":
            text += f"REGLERNE AFVIGER fra trin {i}: billederne derefter er ikke de samme (mangler {missing:#x})\n"
            break
    count = (d / "pc.list").read_text().count("T ")
    (d / "c64.pics").write_bytes(image[0x30006:0x30007] + out[0x600000:0x600000 + count * 3 * SHOT])
    text += sh([tool / "c64-billede", d, level, "maal", d / "maal.png"])
    if sheet:
        text += sh([tool / "c64-billede", d, level, "ark", d / "ark.png", *sheet])
    return text


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("levels", nargs="+")
    p.add_argument("--trin", default="60-459")
    p.add_argument("--skills")
    p.add_argument("--mus", action="store_true")
    p.add_argument("--ark", default="")
    p.add_argument("--uden-byg", action="store_true")
    a = p.parse_args()
    if a.mus:
        os.environ["PARITET_MUS"] = "1"
    if a.skills:
        os.environ["PARITET_SKILLS"] = a.skills
    if not a.uden_byg:
        build()
    rust()

    def one(what):
        try:        # en bane, der fejler, maa ikke skjule de andres
            return run(what, a.trin, a.ark.split())
        except SystemExit as e:
            return f"{what}: FEJL {e}"

    with ThreadPoolExecutor(4) as pool:
        for text in pool.map(one, a.levels):
            print(text, flush=True)


main()
