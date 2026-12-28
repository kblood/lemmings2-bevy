#!/usr/bin/env python3
"""Stammernes overlays, et pr. bane.

    ovl.py --byg                     byg objekterne og linker-scriptet (ovl.sh)
    ovl.py prg [reu ...]             tag overlayene ud af den byggede prg

--byg: en banes overlay er dens evners filer (skills/XX-navn.s), stammens egne
filer (tribes/<stamme>/*.s), filerne i common/ og det, filerne beder om med
"/* needs: lib/navn */". En fil i common/ med "/* kun: 1,2,6 */" kommer kun med
paa baner, der har et objektlink af den art. Banens evner og linkarter staar i
build/levels.skills (skrives af c64-survey af spildata, hvis den mangler eller
er aeldre end den). Baner med samme evner, stamme og filer deler overlay.
Delene fordeles selv paa de tre omraader i C64'en: en sektion i en fil er
udelelig, ellers er der intet at tage stilling til.

Overlayene er linket sammen med netop den prg, saa begge faar det samme
bygningsnummer (ovl_id). Hvert banebillede faar sin banes overlay paa REU $3C000.
"""
import os
import pathlib
import re
import shutil
import struct
import subprocess
import sys
import zlib

C64 = pathlib.Path(__file__).resolve().parent
BUILD = C64 / "build"
OVL = BUILD / "ovl"
LEVELS = BUILD / "levels.skills"
TRIBES = "classic beach cavelem circus egyptian highland medieval outdoor polar shadow space sports".split()
SLOT, AT = 16 * 1024, 0x3C000
# overlayets tre omraader (asm/tribe.inc): navn, adresse, stoerrelse
REGIONS = [("ovl", 0x9000, 0x1000), ("ovl2", 0xC480, 0x0B80), ("ovl3", 0x7800, 0x1000)]
# evner, der udelades paa en bane, hvor alt ikke kan vaere der (i den raekkefoelge)
OPTIONAL = (0x2D, 0x05)
FIXED = (".ovl.head", ".ovl.states", ".ovl.init", ".ovl.tick", ".ovl.input")
MOS = pathlib.Path(os.environ.get("MOS", pathlib.Path.home() / "tools/llvm-mos")) / "bin"


def tool(name, *args):
    return subprocess.run([MOS / name, *args], check=True, capture_output=True, text=True, cwd=C64).stdout


def sections(path):
    """Sektionerne i en ELF32-fil: (navn, flag, indhold eller stoerrelse)."""
    d = pathlib.Path(path).read_bytes()
    shoff = struct.unpack_from("<I", d, 0x20)[0]
    size, count, names = struct.unpack_from("<HHH", d, 0x2E)
    if not count:  # flere end $FF00 sektioner
        count = struct.unpack_from("<I", d, shoff + 20)[0]
    head = [struct.unpack_from("<IIIIII", d, shoff + i * size) for i in range(count)]
    strings = head[names][4]
    for name, kind, flags, _, offset, length in head:
        name = d[strings + name : d.index(0, strings + name)].decode()
        yield name, flags, d[offset : offset + length] if kind != 8 else bytes(length)


def level_skills():
    """(bane, stamme, evner, linkarter) for hver bane."""
    survey = C64.parent / "crates/l2-sim/examples/c64-survey.rs"
    if not LEVELS.exists() or LEVELS.stat().st_mtime < survey.stat().st_mtime:
        LEVELS.parent.mkdir(exist_ok=True)
        subprocess.run(["cargo", "run", "-q", "-p", "l2-sim", "--example", "c64-survey", "--", LEVELS], check=True, cwd=C64.parent)
    for line in LEVELS.read_text().splitlines():
        level, tribe, skills, arts = line.split()
        yield int(level), tribe, [int(s, 16) for s in skills.split(",") if s != "-"], {int(a) for a in arts.split(",") if a != "-"}


def skill_files():
    return {int(p.name[:2], 16): f"skills/{p.stem}" for p in sorted(C64.glob("skills/*.s"))}


def header(name, word):
    """Listen i filens "/* ord: ... */"-linjer."""
    text = (C64 / f"{name}.s").read_text()
    return [w for line in re.findall(rf"^/\* {word}: (.*) \*/$", text, re.M) for w in re.split(r"[ ,]+", line.strip())]


def level_files(tribe, skills, arts, have):
    """Filerne (uden .s) i en banes overlay."""
    files = [have[s] for s in sorted(set(skills)) if s in have]
    every = sorted(f"{p.parent.relative_to(C64)}/{p.stem}" for d in (f"tribes/{tribe}", "common") for p in (C64 / d).glob("*.s"))
    files += [f for f in every if not header(f, "kun") or arts & {int(a) for a in header(f, "kun")}]
    for f in files:  # listen vokser undervejs, saa behov har selv behov
        files += [n for n in header(f, "needs") if n not in files]
    return files


def assemble(name):
    """Objektet til en fil. Dens sektioner omdoebes til .c.<fil><sektion>, saa de
    holdes adskilt fra andre filers og kan placeres hver for sig."""
    tag = name.replace("/", "_")
    o = OVL / "o" / f"{tag}.o"
    tool("mos-c64-clang", "-c", f"{name}.s", "-Iasm", "-o", o)
    renames = []
    for section, flags, data in sections(o):
        if flags & 2 and data and section not in FIXED:
            if section.startswith(".bss"):
                sys.exit(f"{name}.s: ingen .bss i overlayfiler (brug .data)")
            renames.append(f"--rename-section={section}=.c.{tag}{section}")
    if renames:
        tool("llvm-objcopy", *renames, o)
    return o


def pack(level, obj):
    """Fordeler et overlays sektioner paa de tre omraader (stoerste foerst)."""
    size = {}
    for name, flags, data in sections(obj):
        if flags & 2:
            size[name] = size.get(name, 0) + len(data)
    stray = [n for n in size if size[n] and n not in FIXED and not n.startswith(".c.")]
    if stray:
        sys.exit(f"bane {level}: ukendte sektioner {stray}")
    parts = [[n for n in FIXED], [], []]
    free = [r[2] - 1 for r in REGIONS]  # 1 byte til BYTE(0)
    free[0] -= sum(size.get(n, 0) for n in FIXED)
    for name in sorted((n for n in size if n.startswith(".c.") and size[n]), key=lambda n: (-size[n], n)):
        for i in range(3):
            if size[name] <= free[i]:
                parts[i].append(name)
                free[i] -= size[name]
                break
        else:
            sys.exit(f"bane {level}: overlayet er fuldt: {name[3:]} paa {size[name]} byte, ledigt {free}")
    return parts, sum(size.values())


def build():
    shutil.rmtree(OVL, ignore_errors=True)
    (OVL / "o").mkdir(parents=True)
    have = skill_files()
    overlays = {}  # (stamme, banens flyttede evner, filer) -> (navn, filer, baner)
    arts_of = {}
    for level, tribe, skills, arts in level_skills():
        arts_of[level] = arts
        if tribe != TRIBES[0]:
            files = level_files(tribe, skills, arts, have)
            key = (tribe, tuple(sorted(set(skills) & have.keys())), tuple(files))
            overlays.setdefault(key, (f"b{level:03}", files, []))[2].append(level)
    built = {}
    for f in ["ovl/head", "ovl/tail", *sorted({f for _, files, _ in overlays.values() for f in files})]:
        built[f] = assemble(f)
    lines, objs, scripts = [], [], [[], [], []]
    for (tribe, skills, _), (name, files, levels) in overlays.items():
        o = OVL / f"{name}.ovl.o"
        left = list(skills)
        while True:
            tool("ld.lld", "-r", built["ovl/head"], *(built[f] for f in files), built["ovl/tail"], "-o", o)
            # alt, hvad overlayet selv definerer, er lokalt: samme fil er i flere overlays
            tool("llvm-objcopy", "--keep-global-symbol=__ingen", o)
            try:
                parts, used = pack(levels[0], o)
                break
            except SystemExit:
                out = next((s for s in OPTIONAL if s in left), None)
                if out is None:
                    raise
                left.remove(out)
                files = level_files(tribe, left, arts_of[levels[0]], have)
                print(f"ovl.py: bane {','.join(map(str, levels))} har ikke plads til {have[out]}: udeladt", file=sys.stderr)
        lines.append(f"{name} {tribe} {','.join(f'{n:02x}' for n in skills) or '-'} {used} {','.join(map(str, levels))}")
        objs.append(f"build/ovl/{name}.ovl.o")
        for i, (region, _, _) in enumerate(REGIONS):
            inside = " ".join(f"KEEP(*{name}.ovl.o({s}))" for s in parts[i])
            # lld taber LMA-kaeden i en OVERLAY, hvis en sektion er tom
            scripts[i].append(f"    .{region}_{name} {{ {inside}{'' if parts[i] else ' BYTE(0)'} }}")
    ld = ["/* skrevet af ovl.py; adresserne svarer til OVL1-OVL3 i asm/tribe.inc */", "MEMORY {"]
    ld += [f"    {n} : ORIGIN = {a:#x}, LENGTH = {s:#x}" for n, a, s in REGIONS]
    ld += ["}", "SECTIONS {"]
    for i, (region, _, _) in enumerate(REGIONS):
        ld += [f"OVERLAY : {'NOCROSSREFS ' if i == 0 else ''}AT({(i + 1) << 20:#x}) {{", *scripts[i], f"}} >{region}"]
    ld += ["}", """/* overlayene maa ikke ramme kernen, skaerme, bitmaps, sigtekorn eller I/O (link.ld) */
ASSERT(ORIGIN(ovl) >= 0x9000 && ORIGIN(ovl) + LENGTH(ovl) <= 0xA000, "overlayets 1. del skal ligge mellem skaerm A og bitmap A");
ASSERT(ORIGIN(ovl2) >= 0xC480 && ORIGIN(ovl2) + LENGTH(ovl2) <= 0xD000, "overlayets 2. del skal ligge mellem skaerm B og I/O");
ASSERT(ORIGIN(ovl3) + LENGTH(ovl3) <= 0x8800, "overlayets 3. del skal ligge under sigtekornet");
ASSERT(ADDR(.kern) + SIZEOF(.kern) <= ORIGIN(ovl3), "kernen rammer overlayets 3. del: saenk KERN i link.ld");"""]
    (OVL / "ovl.ld").write_text("\n".join(ld) + "\n")
    (OVL / "objs").write_text(" ".join(objs) + "\n")
    (OVL / "map").write_text("\n".join(lines) + "\n")


def insert(prg, images):
    elf = {name: data for name, _, data in sections(f"{prg}.elf")}
    overlays = {}  # (stamme, flyttede evner, linkarter) -> de tre dele
    keys = {}
    moved = skill_files().keys()
    for level, tribe, skills, arts in level_skills():
        keys[level] = TRIBES.index(tribe), frozenset(set(skills) & moved), frozenset(arts)
    for line in (OVL / "map").read_text().splitlines():
        name, _, _, _, levels = line.split()
        parts = [elf.get(f".{r}_{name}", b"") for r, _, _ in REGIONS]
        for level in levels.split(","):
            overlays[keys[int(level)]] = parts
    symbols = tool("llvm-nm", f"{prg}.elf".replace(f"{C64}/", "")).splitlines()
    at = next(int(line.split()[0], 16) for line in symbols if line.endswith(" ovl_id"))
    data = bytearray(prg.read_bytes())
    at += 2 - (data[0] | data[1] << 8)
    data[at : at + 4] = bytes(4)
    ident = zlib.crc32(bytes(data) + b"".join(b"".join(p) for p in overlays.values())).to_bytes(4, "little")
    data[at : at + 4] = ident
    prg.write_bytes(data)

    for image in images:
        with open(image, "r+b") as f:
            f.seek(0x7F000)
            record = f.read(0x70)
            tribe = record[0x66] if record[0x60:0x64] == b"L2RL" else 0
            slot = b""
            if tribe:
                # billedet har ikke banens nummer: det kendes paa stamme, evner og objektlinks
                f.seek(0x41000)
                links = f.read(64 * 6)
                arts = frozenset(links[i + 4] for i in range(0, len(links), 6) if any(links[i : i + 4]))
                key = tribe, frozenset(set(record[6:14]) & moved), arts
                if key not in overlays:
                    sys.exit(f"{image}: intet overlay til banens evner; slet {LEVELS} og byg forfra")
                one, two, three = overlays[key]
                head = b"L2OV" + bytes([tribe, 0]) + ident + b"".join(len(p).to_bytes(2, "little") for p in (one, two, three))
                slot = head.ljust(16, b"\0") + one + two + three
            assert len(slot) <= SLOT
            f.seek(AT)
            f.write(slot.ljust(SLOT, b"\0"))


if __name__ == "__main__":
    if sys.argv[1] == "--byg":
        build()
    else:
        insert(pathlib.Path(sys.argv[1]).resolve(), [pathlib.Path(a).resolve() for a in sys.argv[2:]])
