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
import itertools
import os
import pathlib
import re
import shutil
import struct
import subprocess
import sys
import zlib
from concurrent.futures import ThreadPoolExecutor

C64 = pathlib.Path(__file__).resolve().parent
BUILD = C64 / "build"
OVL = BUILD / "ovl"
LEVELS = BUILD / "levels.skills"
TRIBES = "classic beach cavelem circus egyptian highland medieval outdoor polar shadow space sports".split()
SLOT, AT = 16 * 1024, 0x3C000
# overlayets tre omraader (asm/tribe.inc): navn, adresse, stoerrelse
REGIONS = [("ovl", 0x9000, 0x1000), ("ovl2", 0xC480, 0x0B80), ("ovl3", 0x7800, 0x1000)]
# Kan alt ikke vaere i RAM paa en gang, hentes noget af koden fra REU'en, naar den
# skal bruges (lib/seg.s). Et stykke er en fils kode, eller alle sektioner med
# navnet .text.g.<gruppe>.* i alle filer: kode, der kalder hinanden taet, skal vaere i
# samme gruppe, ellers skiftes der frem og tilbage. .text.res* bliver altid i RAM.
# Valget er det, der ventes at koste mindst DMA pr. trin: tallene er, hvor mange gange
# pr. trin stykket hentes, hvis det deles (skoen efter profiler, se test/profil.py).
LOADS = {
    "sigt": 0.1, "skud": 1.0, "lib/pour": 1.0, "common/redraw": 1.0,
    "skills/25-superlem": 1.0, "lib/throws": 1.0, "common/crater": 0.5,
    "common/swing": 6.0, "common/objects": 8.0, "skills/06-attractor": 40.0, "common/ice": 6.0,
    "lib/run": 10.0, "lib/wind": 3.0, "lib/ride": 2.0,
}
LOADS_ELSE = 4.0
SEG_CALL = 400                  # cyklusser ud over selve overfoerslen
# stykke i af en bane ligger paa SEG_AT + i * SEG_SLOT i banebilledet (REU_SEG)
SEG_AT, SEG_SLOT, SEG_MAX = 0x28000, 0x1000, 8
# store vinduer foerst i 3. del, ellers 2. del (1. del maa ikke dele adresser: NOCROSSREFS)
WINDOWS = (2, 1)
# Oevebanerne (121-124): spilleren vaelger selv otte af de 50 evner, saa overlayet har
# dem alle. Naesten alt ligger i kodestykker (banebilledet fra OEVE_AT, taet pakket);
# saa mange af OEVE_RAM, som der er plads til, bliver i RAM, de foerste helst.
OEVE, OEVE_AT, OEVE_END = 120, 0x60000, 0x6E000
OEVE_RAM = ("oeve/clock", "common/objects", "lib/run", "lib/air", "lib/move", "common/ice", "lib/wind", "lib/pour",
            "lib/digstep", "lib/water", "lib/click", "lib/column", "lib/drift", "lib/slide", "lib/ride")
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
    # .ovl.tick koerer i filernes raekkefoelge, og pc'en haelder, foer den skyder
    if {"lib/pour", "lib/shot"} <= set(files) and files.index("lib/pour") > files.index("lib/shot"):
        sys.exit(f"{tribe} {skills}: lib/pour skal koere foer lib/shot")
    return files


def assemble(name):
    """Objektet til en fil. Dens sektioner omdoebes til .c.<fil><sektion>, saa de
    holdes adskilt fra andre filers og kan placeres hver for sig."""
    tag = name.replace("/", "_")
    # 6502'eren laeser hoejbyten forkert, naar vektoren ligger paa $xxFF; kernens ligger paa lige adresser
    if bad := re.search(r"^\s*jmp\s*\((?!hook_).*", (C64 / f"{name}.s").read_text(), re.M):
        sys.exit(f"{name}.s: ingen jmp (vektor) i overlayfiler: {bad[0].strip()}")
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


class Full(Exception):
    pass


class Elf:
    """En flytbar ELF32-fil: nok til at flytte relokationer om paa trampoliner."""

    def __init__(self, path):
        self.d = bytearray(pathlib.Path(path).read_bytes())
        self.shoff = struct.unpack_from("<I", self.d, 0x20)[0]
        size, count, names = struct.unpack_from("<HHH", self.d, 0x2E)
        assert count
        self.sh = [list(struct.unpack_from("<10I", self.d, self.shoff + i * size)) for i in range(count)]
        self.size = size
        self.names = [self.text(self.sh[names][4], s[0]) for s in self.sh]
        self.symtab = next(i for i, s in enumerate(self.sh) if s[1] == 2)
        h = self.sh[self.symtab]
        strs = self.sh[h[6]][4]
        self.syms = []  # [navn, vaerdi, sektion, info]
        for o in range(h[4], h[4] + h[5], 16):
            name, value, _, info, _, shndx = struct.unpack_from("<IIIBBH", self.d, o)
            self.syms.append([self.text(strs, name), value, shndx, info])
        self.new = []

    def text(self, start, at):
        return self.d[start + at : self.d.index(0, start + at)].decode()

    def relocs(self):
        """(sektion, sted, post i filen, symbol, type, addend)"""
        for h in self.sh:
            if h[1] == 4:
                for o in range(h[4], h[4] + h[5], 12):
                    at, info, add = struct.unpack_from("<IIi", self.d, o)
                    yield h[7], at, o, info >> 8, info & 255, add

    def opcode(self, section, at):
        return self.d[self.sh[section][4] + at - 1] if at else None

    def symbol(self, name, value=0, section=0):
        """Et nyt globalt symbol (uden sektion: udefineret). Dets nummer."""
        self.new.append((name, value, section, 0x10))
        return len(self.syms) + len(self.new) - 1

    def point(self, at, symbol, kind):
        struct.pack_into("<Ii", self.d, at + 4, symbol << 8 | kind, 0)

    def write(self, path):
        h = self.sh[self.symtab]
        st = self.sh[h[6]]
        strings = bytearray(self.d[st[4] : st[4] + st[5]])
        table = bytearray(self.d[h[4] : h[4] + h[5]])
        for name, value, section, info in self.new:
            table += struct.pack("<IIIBBH", len(strings), value, 0, info, 0, section)
            strings += name.encode() + b"\0"
        out = bytearray(self.d)
        for index, data in ((self.symtab, table), (h[6], strings)):
            self.sh[index][4], self.sh[index][5] = len(out), len(data)
            out += data
        for i, s in enumerate(self.sh):
            struct.pack_into("<10I", out, self.shoff + i * self.size, *s)
        pathlib.Path(path).write_bytes(out)


STORES = {0x8D, 0x8E, 0x8C, 0x99, 0x9D, 0xEE, 0xCE, 0xFE, 0xDE, 0x0E, 0x4E, 0x2E, 0x6E, 0x1E, 0x5E, 0x3E, 0x7E}
CALLS = {0x20, 0x4C}
ADDR16, ADDR16_LO, ADDR16_HI = 3, 4, 5


def practice(name):
    return name[1:].isdigit() and int(name[1:]) > OEVE


def seg_places(name, sizes):
    """Hvor stykkerne ligger i banens REU-billede: fast afstand, paa oevebanerne taet."""
    if not practice(name):
        return [SEG_AT + n * SEG_SLOT for n in range(len(sizes))]
    places, at = [], OEVE_AT
    for size in sizes:
        places.append(at)
        at += size + 255 & ~255
    assert at <= OEVE_END, f"{name}: kodestykkerne fylder {at - OEVE_AT} byte"
    return places


def unit(f, section):
    """Det stykke, en sektion hoerer til (None: altid i RAM). f: filen, uden .s"""
    if ".text" not in section and ".rodata" not in section:
        return None
    name = re.search(r"\.text\.(res|g\.(\w+))", section)
    return (name[2] if name else f)


def unit_sizes(files, built):
    size = {}
    for f in files:
        for section, flags, data in sections(built[f]):
            if flags & 2 and section.startswith(".c.") and (u := unit(f, section)):
                size[u] = size.get(u, 0) + len(data)
    return size


def paged_objects(name, files, built, paged):
    """Objekterne til et overlay, hvor koden i stykkerne `paged` deles om et vindue:
    alt udefra, der peger paa deres kode, peges paa en trampolin. Returnerer
    (objekter, stykkernes sektionsnavne)."""
    elfs = {f: Elf(built[f]) for f in files}
    where = {}  # globalt navn -> (fil, sektion, sted)
    for f, e in elfs.items():
        for sym, value, shndx, info in e.syms:
            if info >> 4 and 0 < shndx < 0xFF00:
                where[sym] = f, shndx, value

    def target(f, symbol, add):
        sym, value, shndx, _ = elfs[f].syms[symbol]
        if shndx == 0:
            if sym not in where:
                return None
            g, shndx, value = where[sym]
            return g, shndx, value + add
        return (f, shndx, value + add) if shndx < 0xFF00 else None

    # sektion -> stykke; data bliver altid i RAM
    piece = {}
    for f, e in elfs.items():
        for i, section in enumerate(e.names):
            if section.startswith(".c.") and e.sh[i][5] and (u := unit(f, section)) in paged:
                piece[f, i] = paged.index(u)
    refs = []
    for f, e in elfs.items():
        for section, at, entry, symbol, kind, add in e.relocs():
            t = target(f, symbol, add)
            if t and kind in (ADDR16, ADDR16_LO, ADDR16_HI):  # ikke de korte spring
                code = ".text" in e.names[section]
                refs.append((f, section, at, entry, kind, t, e.opcode(section, at) if code else None, code))
    while True:
        drop = set()
        for f, section, at, entry, kind, t, op, code in refs:
            key = t[0], t[1]
            if key not in piece:
                continue
            inside = piece.get((f, section)) == piece[key]
            table = ".rodata" in elfs[t[0]].names[t[1]]
            if op in STORES:  # koden retter sig selv
                drop.add(key)
            elif not inside and (table or kind == ADDR16 and code and op not in CALLS):
                drop.add(key)  # en tabel, andre laeser
        if not drop:
            break
        piece = {k: v for k, v in piece.items() if k not in drop}
    thunks = {}
    for f, section, at, entry, kind, t, op, code in refs:
        key = t[0], t[1]
        if key not in piece or (piece.get((f, section)) == piece[key] and kind == ADDR16):
            continue
        if t not in thunks:
            n = len(thunks)
            elfs[t[0]].symbol(f"__s{n}", t[2], t[1])
            thunks[t] = n
        n = thunks[t]
        e = elfs[f]
        e.point(entry, e.symbol(f"__t{n}"), kind)
    objects = []
    for f, e in elfs.items():
        o = OVL / f"{name}.{f.replace('/', '_')}.o"
        e.write(o)
        objects.append(o)
    lines = ['.section ".text.thunks", "ax", @progbits']
    for t, n in thunks.items():
        lines += [f".globl __t{n}", f"__t{n}:", "    jsr seg_call", f"    .byte {piece[t[0], t[1]]}", f"    .word __s{n}"]
    pieces = [[elfs[f].names[i] for (f, i), m in piece.items() if m == n] for n in range(len(paged))]
    sizes = [sum(elfs[f].sh[i][5] for (f, i), m in piece.items() if m == n) for n in range(len(paged))]
    lines += ['.section ".data.segtab", "aw", @progbits', ".globl seg_window, seg_len",
              f"seg_window: .word __segwin_{name}", "seg_len: .word " + ", ".join(f"__segsize_{name}_{i}" for i in range(len(paged))),
              ".globl seg_at", "seg_at: .word " + ", ".join(f"{at >> 8:#x}" for at in seg_places(name, sizes))]
    s = OVL / f"{name}.thunks.s"
    s.write_text("\n".join(lines) + "\n")
    o = OVL / f"{name}.thunks.o"
    tool("mos-c64-clang", "-c", s, "-o", o)
    tag = f"{name}_thunks"
    tool("llvm-objcopy", f"--rename-section=.text.thunks=.c.{tag}.text", f"--rename-section=.data.segtab=.c.{tag}.data", o)
    return objects + [o], pieces


def pack(level, obj, pieces=(), sizes=None):
    """Fordeler et overlays sektioner paa de tre omraader (stoerste foerst)."""
    size = {}
    for name, flags, data in sections(obj):
        if flags & 2:
            size[name] = size.get(name, 0) + len(data)
    lengths = []
    for names in pieces:
        lengths.append(sum(size.pop(n, 0) for n in names))
    if sizes is not None:
        sizes[:] = lengths
    window = max(lengths, default=0)
    stray = [n for n in size if size[n] and n not in FIXED and not n.startswith(".c.")]
    if stray:
        sys.exit(f"bane {level}: ukendte sektioner {stray}")
    parts = [[n for n in FIXED], [], []]
    free = [r[2] - 1 for r in REGIONS]  # 1 byte til BYTE(0)
    free[0] -= sum(size.get(n, 0) for n in FIXED)
    at = None
    if window:
        at = next((i for i in WINDOWS if window <= free[i]), None)
        if at is None:
            raise Full(f"bane {level}: intet vindue paa {window} byte")
        free[at] -= window
    for name in sorted((n for n in size if n.startswith(".c.") and size[n]), key=lambda n: (-size[n], n)):
        for i in range(3):
            if size[name] <= free[i]:
                parts[i].append(name)
                free[i] -= size[name]
                break
        else:
            raise Full(f"bane {level}: overlayet er fuldt: {name[3:]} paa {size[name]} byte, ledigt {free}")
    return parts, sum(size.values()), at, window


def link(name, level, files, built, paged):
    """b<bane>.ovl.o med stykkerne `paged` i vinduet. (dele, byte i RAM, vinduets del, dets
    stoerrelse, stykkernes sektioner og laengder)"""
    o = OVL / f"{name}.ovl.o"
    pieces = []
    if paged:
        files = files + ["lib/seg"]
        objects, pieces = paged_objects(name, ["ovl/head", *files, "ovl/tail"], built, paged)
    else:
        objects = [built[f] for f in ["ovl/head", *files, "ovl/tail"]]
    tool("ld.lld", "-r", *objects, "-o", o)
    # alt, hvad overlayet selv definerer, er lokalt: samme fil er i flere overlays
    tool("llvm-objcopy", "--keep-global-symbol=__ingen", o)
    sizes = []
    return (*pack(level, o, pieces, sizes), pieces, sizes)


def fit(name, level, files, built):
    """Deler de stykker om vinduet, der ventes at koste mindst (LOADS)."""
    if practice(name):
        for keep in range(len(OEVE_RAM), -1, -1):
            paged = [u for u in unit_sizes(files, built) if u not in OEVE_RAM[:keep]]
            try:
                return (*link(name, level, files, built, paged), paged)
            except Full as e:
                error = str(e)
        sys.exit(error)
    size = {u: n for u, n in unit_sizes(files, built).items() if n > 100}
    cost = {u: LOADS.get(u, LOADS_ELSE) * (n + SEG_CALL) for u, n in size.items()}
    order = sorted(size, key=lambda u: (cost[u], u))
    # det faste, naar intet deles, og et skoen over seg.s og trampolinerne
    total = sum(len(d) for f in files for _, flags, d in sections(built[f]) if flags & 2)
    room = sum(r[2] - 1 for r in REGIONS)
    choices = []
    for n in range(2, min(SEG_MAX, len(order[:18])) + 1):
        for some in itertools.combinations(order[:18], n):
            sizes = [size[u] for u in some]
            if max(sizes) < REGIONS[WINDOWS[0]][2] and total - sum(sizes) + max(sizes) + 200 + 8 * n <= room:
                choices.append((sum(cost[u] for u in some), some))
    error = f"bane {level}: overlayet er fuldt, og intet valg af stykker hjaelper"
    for some in ((), *(c[1] for c in sorted(choices)[:400])):
        try:
            found = (*link(name, level, files, built, list(some)), list(some))
            break
        except Full as e:
            error = str(e)
    else:
        sys.exit(error)
    if os.environ.get("OVL_PAGE_ALL"):  # prisproeve: saa mange stykker i vinduet, som der kan vaere
        for u in order:
            paged = found[-1]
            if u not in paged and len(paged) < SEG_MAX:
                try:
                    found = (*link(name, level, files, built, paged + [u]), paged + [u])
                except Full:
                    pass
        # link skriver filerne: det sidste forsoeg kan have vaeret et, der ikke gik
        found = (*link(name, level, files, built, found[-1]), found[-1])
    return found


def build():
    shutil.rmtree(OVL, ignore_errors=True)
    (OVL / "o").mkdir(parents=True)
    have = skill_files()
    overlays = {}  # (stamme, banens flyttede evner, filer) -> (navn, filer, baner)
    arts_of = {}
    for level, tribe, skills, arts in level_skills():
        arts_of[level] = arts
        if tribe == TRIBES[0]:
            # Classics regler er i kernen; overlayet er kun objekternes tegning og
            # jordens animation (redraw_init skal koere efter anim_init)
            files = ["common/anim", "common/redraw"]
            overlays.setdefault((tribe, (), tuple(files)), ("classic", files, []))[2].append(level)
        else:
            files = level_files(tribe, skills, arts, have) + ["oeve/clock"] * (level > OEVE)
            key = (tribe, tuple(sorted(set(skills) & have.keys())), tuple(files))
            overlays.setdefault(key, (f"b{level:03}", files, []))[2].append(level)
    with ThreadPoolExecutor(int(os.environ.get("JOBS", "4"))) as pool:
        names = ["ovl/head", "ovl/tail", "lib/seg", *sorted({f for _, files, _ in overlays.values() for f in files})]
        built = dict(zip(names, pool.map(assemble, names)))
        fitted = list(pool.map(lambda o: fit(o[0], o[2][0], o[1], built), overlays.values()))
    lines, objs, scripts, symbols = [], [], [[], [], []], []
    for ((tribe, skills, _), (name, files, levels)), found in zip(overlays.items(), fitted):
        parts, used, at, window, pieces, sizes, paged = found
        lines.append(f"{name} {tribe} {','.join(f'{n:02x}' for n in skills) or '-'} {used + window} {','.join(map(str, levels))}"
                     f" {len(pieces)}" + "".join(f" {f}={n}" for f, n in zip(paged, sizes)))
        objs.append(f"build/ovl/{name}.ovl.o")
        for i, (region, origin, _) in enumerate(REGIONS):
            inside = " ".join(f"KEEP(*{name}.ovl.o({s}))" for s in parts[i])
            if i == at:  # hullet, stykkerne hentes ind i
                inside = f". += {window:#x}; " + inside
                symbols.append(f"__segwin_{name} = {origin:#x};")
            # lld taber LMA-kaeden i en OVERLAY, hvis en sektion er tom
            scripts[i].append(f"    .{region}_{name} {{ {inside}{'' if parts[i] or i == at else ' BYTE(0)'} }}")
        for n, sections_ in enumerate(pieces):
            inside = " ".join(f"KEEP(*{name}.ovl.o({s}))" for s in sections_)
            scripts[at].append(f"    .seg_{name}_{n} {{ {inside} }}")
            symbols.append(f"__segsize_{name}_{n} = SIZEOF(.seg_{name}_{n});")
    ld = ["/* skrevet af ovl.py; adresserne svarer til OVL1-OVL3 i asm/tribe.inc */", "MEMORY {"]
    ld += [f"    {n} : ORIGIN = {a:#x}, LENGTH = {s:#x}" for n, a, s in REGIONS]
    ld += ["}", "SECTIONS {"]
    for i, (region, _, _) in enumerate(REGIONS):
        ld += [f"OVERLAY : {'NOCROSSREFS ' if i == 0 else ''}AT({(i + 1) << 20:#x}) {{", *scripts[i], f"}} >{region}"]
    ld += ["}", *symbols, """/* overlayene maa ikke ramme kernen, skaerme, bitmaps, sigtekorn eller I/O (link.ld) */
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
        keys[level] = (TRIBES.index(tribe), frozenset(set(skills) & moved), frozenset(arts)) if tribe != TRIBES[0] else 0
    for line in (OVL / "map").read_text().splitlines():
        name, _, _, _, levels, count = line.split()[:6]
        parts = [elf.get(f".{r}_{name}", b"") for r, _, _ in REGIONS]
        pieces = [elf[f".seg_{name}_{n}"] for n in range(int(count))]
        for level in levels.split(","):
            if int(level) > OEVE:
                keys[int(level)] = keys[int(level)][0], "oeve"
            overlays[keys[int(level)]] = parts, pieces, seg_places(name, [len(p) for p in pieces])
    symbols = tool("llvm-nm", f"{prg}.elf".replace(f"{C64}/", "")).splitlines()
    at = next(int(line.split()[0], 16) for line in symbols if line.endswith(" ovl_id"))
    data = bytearray(prg.read_bytes())
    at += 2 - (data[0] | data[1] << 8)
    data[at : at + 4] = bytes(4)
    ident = zlib.crc32(bytes(data) + b"".join(b"".join(p + q) for p, q, _ in overlays.values())).to_bytes(4, "little")
    data[at : at + 4] = ident
    # kun naar den er aendret: paritet.py kalder os for hver bane, mens andre VICE laeser den samme
    # prg, og en skrivning toemmer filen foerst (saa "naaede" en tilfaeldig bane "ikke 800 trin")
    if prg.read_bytes() != data:
        prg.write_bytes(data)

    for image in images:
        with open(image, "r+b") as f:
            f.seek(0x7F000)
            record = f.read(0x70)
            tribe = record[0x66] if record[0x60:0x64] == b"L2RL" else 0
            slot = b""
            if tribe or record[0x60:0x64] == b"L2RL":
                # billedet har ikke banens nummer: det kendes paa stamme, evner og objektlinks
                f.seek(0x41000)
                links = f.read(64 * 6)
                arts = frozenset(links[i + 4] for i in range(0, len(links), 6) if any(links[i : i + 4]))
                key = (tribe, frozenset(set(record[6:14]) & moved), arts) if tribe else 0
                if tribe and record[0x6B]:      # en oevebane (image.rs header)
                    key = tribe, "oeve"
                if key not in overlays:
                    sys.exit(f"{image}: intet overlay til banens evner; slet {LEVELS} og byg forfra")
                (one, two, three), pieces, places = overlays[key]
                for piece, place in zip(pieces, places):
                    f.seek(place)
                    f.write(piece)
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
