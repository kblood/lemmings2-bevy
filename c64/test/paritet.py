#!/usr/bin/env python3
"""Paritet mellem pc (l2-sim) og C64-kernen i VICE for en hvilken som helst bane.

    python3 c64/test/paritet.py BANE [BANE ...] [--passes N] [--script FIL] [--skills 08,0f] [--mus] [--seed N] [--antal N]

BANE er 1-120 (eller stamme:nr, fx circus:4), eller 121-124: oevebanerne, hvor --skills er
de hoejst otte valgte evner. Tildelingerne vaelges paa pc'en
(banens evner paa skift, --skills: kun de naevnte af dem), eller laeses af FIL med linjer "trin evne [lemming]".
Musen styres i FIL med "trin mus x y [taster]" (banens punkter; 1 venstre knap, 2 viften valgt),
eller flytter sig selv rundt ved figurerne med --mus.
"trin nuke" i FIL dobbeltklikker paa atombomben (uden evner i FIL gives de stadig paa skift).
Med --seed N er tildelinger og mus tilfaeldige; samme tal giver samme forloeb.
--antal er antallet af lemminger (60; spillet kan startes med 100).
Melder det foerste trin, der afviger, hvilke lemminger og felter, og hvad
C64'en mangler. Kraever L2_DATA, llvm-mos, VICE_ROMS og xvfb.
"""
import argparse
import glob
import hashlib
import os
import pathlib
import struct
import subprocess
import sys
import threading
from concurrent.futures import ThreadPoolExecutor

C64 = pathlib.Path(__file__).resolve().parent.parent
ROOT = C64.parent
BUILD = C64 / "build" / "paritet"
MOS = pathlib.Path(os.environ.get("MOS", pathlib.Path.home() / "tools/llvm-mos"))
TRIBES = "classic beach cavelem circus egyptian highland medieval outdoor polar shadow space sports".split()
MISSING = {0xF0: "intet overlay til stammen", 0xF1: "faelde/objekt", 0xF2: "is", 0xF3: "eksplosion", 0xF4: "for mange stempler"}


LOCK = threading.Lock()


def sh(cmd, **kw):
    r = subprocess.run(cmd, cwd=kw.pop("cwd", ROOT), capture_output=True, text=True, **kw)
    if r.returncode:
        sys.exit(f"fejl i {' '.join(map(str, cmd))}:\n{r.stdout}{r.stderr[-4000:]}")
    return r.stdout


def build():
    BUILD.mkdir(parents=True, exist_ok=True)
    sh(["cargo", "build", "-q", "-p", "l2-sim", "--example", "c64-paritet"])
    # samme kilder som sidst: samme prg (build.sh skriver build/ovl/map igen)
    parts = [p for d in ("asm", "common", "lib", "skills", "tribes", "ovl") for p in (C64 / d).rglob("*") if p.is_file()]
    parts += [C64 / p for p in ("ovl.py", "link.ld", "test/paritet.c")]
    digest = hashlib.sha256(b"".join(p.read_bytes() for p in sorted(parts)))
    # det, ovl.py selv laeser af miljoeet, giver en anden prg af de samme kilder
    digest.update(f"{MOS} {os.environ.get('OVL_PAGE_ALL')}".encode())
    digest = digest.hexdigest()
    stamp = BUILD / "kilder"
    ovl = C64 / "build/ovl/map"
    if stamp.exists() and ovl.exists() and (BUILD / "paritet.prg.elf").exists() \
            and stamp.read_text() == digest + ovl.read_text():
        return
    stamp.unlink(missing_ok=True)
    sh(["sh", "ovl.sh"], cwd=C64)
    objs = (C64 / "build/ovl/objs").read_text().split()
    asm = sorted(glob.glob("asm/*.s", root_dir=C64))
    sh([MOS / "bin/mos-c64-clang", "-Oz", "-Iasm", "-Wl,-T,build/ovl/ovl.ld", "-T", "link.ld",
        "test/paritet.c", *asm, *objs, "-o", "build/paritet/paritet.prg"], cwd=C64)
    stamp.write_text(digest + ovl.read_text())


def skill_name(n):
    names = [p.name for p in C64.glob(f"skills/{n:02x}-*.s")]
    return names[0][:-2] if names else f"tilstand {n:#04x}"


def object_diff(c64, pc, links):
    """Ord, der ikke er ens i de objektposter, et link peger paa (REU $40000);
    de andre er pynt. Billedordets bit $800 (tegn igen) saetter kun pc'en."""
    word = lambda b, a: int.from_bytes(b[a : a + 2], "little")
    linked = {word(links, i * 6 + 2) - 0xA8FC for i in range(64) if any(links[i * 6 : i * 6 + 4])}
    at = []
    for i in (i for r in sorted(linked) for i in range(r, r + word(pc, r + 2), 2)):
        a, b = (int.from_bytes(x[i:i + 2], "little") for x in (pc, c64[0x40000 : 0x40000 + len(pc)]))
        if a != b and a & ~0x800 != b & ~0x800:
            at.append(f"+{i:#05x}: pc {a:#06x} c64 {b:#06x}")
    return f"{len(at)} ord; " + ", ".join(at[:10]) if at else ""


def lemmings(blob, passes):
    at = 0
    for _ in range(passes):
        n = blob[at]
        at += 1
        yield [struct.unpack_from("<hhhhhhBBBB", blob, at + k * 16) for k in range(n)]
        at += n * 16


def vice(d, image, passes, script, dump, nohash=False):
    image = bytearray(image)
    image[0x5C000:0x5C008] = struct.pack("<HHHH", passes, len(script) // 4, dump, int(nohash))
    image[0x5D000:0x5D000 + len(script)] = script
    # musen og viftens styrke ligger over banebilledet (1 MB REU)
    image += bytes(0x100000 - len(image))
    mouse = (d / "mouse.bin").read_bytes()
    image[0xA0000:0xA0000 + len(mouse)] = mouse
    reu = d / "run.reu"
    reu.write_bytes(image)
    cycles = passes * int(os.environ.get("CYCLES_PER_PASS", "1500000")) + 10_000_000
    env = dict({"VICE_TIMEOUT": "1800"}, **os.environ, VICE_EXTRA=f"-reuimage {reu} -reuimagerw -debugcart")
    sh(["sh", C64 / "test/run.sh", BUILD / "paritet.prg", d / "run.png", str(cycles), "1024"], env=env)
    out = reu.read_bytes()
    if out[0x5C006:0x5C008] != b"OK":
        sys.exit(f"{d}: C64-programmet naaede ikke {passes} trin; saet CYCLES_PER_PASS op")
    return out


def terrain_diff(c64, pc, cols):
    """De foerste punkter, hvor den faste jord (plan 4) er forskellig; de andre
    planer er farver, hvor pc'en ogsaa tegner animationer."""
    plane = len(pc) // 5
    at = [i for i in range(4 * plane, 5 * plane) if c64[i] != pc[i]]
    if not at:
        return ""
    points = sorted({(((i % plane) // 2) // cols, ((i % plane) // 2 % cols) * 16 + b + (0 if i & 1 else 8), i // plane)
                     for i in at[:40] for b in range(8) if (c64[i] ^ pc[i]) & 0x80 >> b})
    def bit(data, x, y, p):
        return data[p * plane + (y * cols + x // 16) * 2 + (0 if x % 16 >= 8 else 1)] >> (7 - x % 8) & 1

    return f"{len(at)} bytes; " + ", ".join(f"({x},{y}) plan {p}: pc {bit(pc, x, y, p)} c64 {bit(c64, x, y, p)}"
                                            for y, x, p in points[:8])


def sound_diff(out, d, passes):
    """Lydene pr. trin, uden raekkefoelgen (C64'en gaar gennem objekterne bagfra). Koen har
    8 pladser, og den nyeste tager den sidste, saa derudover sammenlignes kun antallet 8."""
    theirs = [sorted(int(n, 16) for n in l.split()) for l in (d / "pc.snd").read_text().split("\n")]
    kinds, bad = {}, []
    for i in range(passes):
        at = 0xD0000 + i * 16
        got = sorted(out[at + 1:at + 1 + min(out[at], 8)])
        for n in theirs[i]:
            kinds[n] = kinds.get(n, 0) + 1
        if got != theirs[i] and not (len(theirs[i]) > 8 and len(got) == 8 and set(got) <= set(theirs[i])):
            bad.append(f"trin {i}: pc {[hex(n) for n in theirs[i]]} c64 {[hex(n) for n in got]}")
    said = "  lyde: " + ", ".join(f"{n:#04x} x{k}" for n, k in sorted(kinds.items()))
    return said, bad


def run(level, passes, script_file):
    d = BUILD / f"bane{level + 1}"
    d.mkdir(exist_ok=True)
    args = [ROOT / "target/debug/examples/c64-paritet", str(level), str(passes), d]
    if script_file:
        args.append(pathlib.Path(script_file).resolve())
    sh(args)
    # overlayet i netop denne prg's udgave (ovl.py skriver ogsaa i prg'en)
    with LOCK:
        sh([sys.executable, C64 / "ovl.py", BUILD / "paritet.prg", d / "level.reu"])
    image = (d / "level.reu").read_bytes()
    script = (d / "script.bin").read_bytes()
    pc = (d / "pc.txt").read_text().splitlines()
    out = vice(d, image, passes, script, 0xFFFF)
    c64, missing = [], None
    for i in range(passes):
        h, active, saved, over, miss = struct.unpack_from("<IBBBB", out, 0x94000 + i * 8)
        c64.append(f"{i:4} {h:08x} {active:2} {saved:2} {over}")
        if miss and missing is None:
            missing = (i, miss)
    (d / "c64.txt").write_text("\n".join(c64) + "\n")
    where = f"oevebane {level - 119}" if level >= 120 else f"{TRIBES[level // 10]} {level % 10 + 1}"
    head = f"bane {level + 1} ({where}), {len(script) // 4} tildelinger"
    first = next((i for i in range(passes) if pc[i] != c64[i]), None)
    lines = []
    if missing:
        what = MISSING.get(missing[1]) or f"{skill_name(missing[1])} er ikke flyttet"
        lines.append(f"  C64 mangler fra trin {missing[0]}: {what} ({missing[1]:#04x})")
    ground = terrain_diff(out, (d / "pc.terrain").read_bytes(), image[0x7F064])
    lines_t = [f"  terraenet afviger efter trin {passes}: {ground}"] if ground else []
    objects = object_diff(out, (d / "pc.objects").read_bytes(), image[0x41000:0x41180])
    lines_t += [f"  objekterne afviger efter trin {passes}: {objects}"] if objects else []
    theirs = (d / "pc.fan").read_bytes()
    wind = next((i for i in range(passes) if out[0x90000 + i] != theirs[i]), None)
    if wind is not None:
        lines_t.append(f"  viftens styrke afviger foerst i trin {wind}: pc {theirs[wind]} c64 {out[0x90000 + wind]}")
    said, bad = sound_diff(out, d, passes)
    if os.environ.get("LYDE"):
        lines.append(said)
    if bad:
        lines_t.append(f"  lydene afviger i {len(bad)} trin: " + "; ".join(bad[:8]))
    if os.environ.get("CYKLUS"):
        # en koersel til uden hash: den regner spillet ikke
        timed = vice(d, image, passes, script, 0xFFFF, nohash=True)
        spent = sorted(struct.unpack_from(f"<{passes}I", timed, 0xC0000))
        lines.append(f"  cyklusser pr. trin: snit {sum(spent) // passes}, median {spent[passes // 2]}, stoerste {spent[-1]}")
    if first is None and lines_t:
        return False, "\n".join([f"{head}: sporet stemmer i {passes} trin"] + lines_t + lines)
    if first is None:
        _, _, saved, over = pc[-1].split()[1:]
        return True, "\n".join([f"{head}: PARITET {passes}/{passes} trin (reddet {saved}, slut {over})"] + lines + lines_t)
    lines = [f"{head}: AFVIGER foerst i trin {first} (af {passes})", f"  pc : {pc[first]}", f"  c64: {c64[first]}"] + lines
    for k in range(0, len(script), 4):
        at, lem, skill = struct.unpack_from("<HBB", script, k)
        if at <= first and at > first - 60:
            lines.append(f"  trin {at}: lemming {lem} fik {skill_name(skill)}")
    out = vice(d, image, first + 1, script, first)
    theirs = list(lemmings((d / "pc.lems").read_bytes(), first + 1))
    shown = 0
    for back, at in ((1, 0x70000), (0, 0x70000 + 1600)):
        if first < back:
            continue
        for k, want in enumerate(theirs[first - back]):
            got = struct.unpack_from("<hhhhhhBBBB", out, at + k * 16)
            names = ("x", "y", "dir", "state", "frame", "fall", "turned", "gone", "abil")
            diff = [f"{n} pc {a} c64 {b}" for n, a, b in zip(names, want, got) if a != b and n in ("x", "y", "dir", "state", "frame", "gone", "abil")]
            # faldlaengden taeller kun, mens der faldes
            if diff and shown < 8:
                shown += 1
                lines.append(f"  trin {first - back} lemming {k}: " + ", ".join(diff))
    if first:  # var jorden eller objekterne allerede forskellige foer trinnet?
        early = d / "foer"
        early.mkdir(exist_ok=True)
        sh([*args[:2], str(first), early, *args[4:]])
        out = vice(d, image, first, script, 0xFFFF)
        for what, at in (("terraenet", terrain_diff(out, (early / "pc.terrain").read_bytes(), image[0x7F064])),
                         ("objekterne", object_diff(out, (early / "pc.objects").read_bytes(), image[0x41000:0x41180]))):
            if at:
                lines.append(f"  {what} afveg allerede foer trin {first}: {at}")
    return False, "\n".join(lines + lines_t)


def level_number(s):
    if ":" in s:
        t, n = s.split(":")
        return TRIBES.index(t) * 10 + int(n) - 1
    return int(s) - 1


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("levels", nargs="+", type=level_number)
    p.add_argument("--passes", type=int, default=1200)
    p.add_argument("--script")
    p.add_argument("--skills", help="hex, fx 08,0f,1c")
    p.add_argument("--mus", action="store_true", help="en mus, der selv flytter sig")
    p.add_argument("--seed", help="tilfaeldige tildelinger og mus")
    p.add_argument("--antal", type=int, help="antal lemminger (60, hoejst 100)")
    a = p.parse_args()
    if a.antal is not None and not 1 <= a.antal <= 100:
        p.error("--antal skal vaere 1-100")
    if not 1 <= a.passes <= 7000:
        p.error("--passes skal vaere 1-7000")
    if a.mus:
        os.environ["PARITET_MUS"] = "1"
    if a.seed:
        os.environ["PARITET_SEED"] = a.seed
    if a.antal:
        os.environ["PARITET_ANTAL"] = str(a.antal)
    if a.skills:
        os.environ["PARITET_SKILLS"] = a.skills
    build()
    ok = True
    with ThreadPoolExecutor(min(int(os.environ.get("JOBS", 8)), len(a.levels))) as pool:
        def one(n):
            try:  # en bane, der fejler, maa ikke skjule de andres
                return run(n, a.passes, a.script)
            except SystemExit as e:
                return False, f"bane {n + 1}: FEJL {e}"

        for good, text in pool.map(one, a.levels):
            print(text, flush=True)
            ok &= good
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
