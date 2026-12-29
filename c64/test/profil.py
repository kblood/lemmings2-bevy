#!/usr/bin/env python3
"""Hurtig paritet og profil uden VICE: samme argumenter som paritet.py.

    python3 c64/test/profil.py 12 101 --mus --passes 2500        # paritet og cyklusser pr. trin
    PROFIL=25 python3 c64/test/profil.py 99 --mus                # de 25 dyreste rutiner
    PROFIL=25 TRIN=300:310 python3 c64/test/profil.py 99 --mus   # kun de trin
    PROFIL=25 TRIN=max python3 c64/test/profil.py 99 --mus       # det dyreste trin

Koerer paritet.py's program i test/emu.c (en lille 6510 med REU). Cyklusserne er
uden skaermens tyverier, altsaa ca. 5 % lavere end VICE's, og VICE er stadig
dommeren: koer paritet.py til sidst. Den stopper ogsaa, hvis en figurs trin roerer
xrec uden xrec_need (STAMMER.md, "Hastighed"). Kolonnerne: rutinens egne
cyklusser pr. trin, med alt den kalder, og antal kald. Kode, der kun naas med jmp,
taeller med i rutinen foer; MAERKER=1 viser alle maerker for sig."""
import os
import struct
import subprocess
import sys

sys.dont_write_bytecode = True
import paritet
from paritet import BUILD, C64

EMU = BUILD / "emu"


def symbols():
    out = subprocess.run([paritet.MOS / "bin/llvm-nm", "-n", BUILD / "paritet.prg.elf"], capture_output=True, text=True, check=True).stdout
    return [(int(a, 16), k, n) for a, k, n in (line.split(None, 2) for line in out.splitlines() if line[0] != " ")]


def report(d, blob, n, passes):
    cost, calls, deep = (struct.unpack_from("<65536Q", blob, i * 524288) for i in range(3))
    level = int(d.name[4:])
    mine = next(l.split()[0] for l in (C64 / "build/ovl/map").read_text().splitlines() if str(level) in l.split()[4].split(","))
    # overlayene deler adresser: kun symboler fra banens egen fil duer (tabellen i .ovl.o er lokal)
    names, resident = {}, {}
    text = subprocess.run([paritet.MOS / "bin/llvm-readelf", "-sW", BUILD / "paritet.prg.elf"], capture_output=True, text=True, check=True).stdout
    heads = subprocess.run([paritet.MOS / "bin/llvm-readelf", "-SW", BUILD / "paritet.prg.elf"], capture_output=True, text=True, check=True).stdout
    index = {}
    for line in heads.splitlines():
        if line.strip().startswith("[") and "]" in line:
            i, rest = line.strip()[1:].split("]", 1)
            if i.strip().isdigit() and rest.split():
                index[i.strip()] = rest.split()[0]
    for line in text.splitlines():
        w = line.split()
        if len(w) < 8 or not w[0].endswith(":") or w[6] not in index:
            continue
        section, at, name = index[w[6]], int(w[1], 16), w[7]
        if section.startswith((".ovl", ".seg_")):
            if section.endswith("_" + mine) or section.startswith(f".seg_{mine}_"):
                names.setdefault(at, name)
        elif at not in resident or resident[at].startswith("."):
            resident[at] = name
    names = {**resident, **names}
    names.pop(0, None)
    if not os.environ.get("MAERKER"):   # kun rutiner, der er kaldt med jsr eller jmp (vektor)
        names = {a: n for a, n in names.items() if calls[a]}
    order = sorted(names)
    spent, count, inside, label = {}, {}, {}, None
    k = 0
    for at in range(65536):
        while k < len(order) and order[k] <= at:
            label = names[order[k]]
            k += 1
        if cost[at]:
            spent[label] = spent.get(label, 0) + cost[at]
            count.setdefault(label, calls[order[k - 1]] if k else 0)
            inside.setdefault(label, deep[order[k - 1]] if k else 0)
    total = sum(spent.values()) or 1
    lines = [f"  profil: {total // max(1, passes)} cyklusser pr. trin i {passes} trin"]
    for name, c in sorted(spent.items(), key=lambda x: -x[1])[:n]:
        lines.append(f"    {100 * c / total:5.1f} % {c // passes:8} {inside[name] // passes:8} {count[name] / passes:8.1f} kald  {name}")
    return "\n".join(lines)


def emulate(d, image, passes, script, dump, nohash=False):
    image = bytearray(image)
    image[0x5C000:0x5C008] = struct.pack("<HHHH", passes, len(script) // 4, dump, int(nohash))
    image[0x5D000:0x5D000 + len(script)] = script
    image += bytes(0x100000 - len(image))
    mouse = (d / "mouse.bin").read_bytes()
    image[0xA0000:0xA0000 + len(mouse)] = mouse
    reu = d / "run.reu"
    at = {n: a for a, _, n in symbols()}
    env = dict(os.environ, EMU_PASS=hex(at["core_pass"]), EMU_XREC=" ".join(hex(at[n]) for n in ("xrec", "xrec_in", "tribe_ticks", "ticks_end")))

    def once(*extra):
        reu.write_bytes(image)
        r = subprocess.run([EMU, BUILD / "paritet.prg", reu, *extra], capture_output=True, text=True, env=env)
        if r.returncode:
            sys.exit(f"{d}: {r.stderr}")
        return reu.read_bytes()

    out = once(d / "profil.bin")
    top = int(os.environ.get("PROFIL", 0))
    if top and nohash:
        spent = struct.unpack_from(f"<{passes}I", out, 0xC0000)
        a, b = 0, passes - 1
        if (t := os.environ.get("TRIN")) == "max":
            a = b = spent.index(max(spent))
        elif t:
            a, b = map(int, t.split(":"))
        once(d / "profil.bin", str(a), str(b))
        with paritet.LOCK:
            print(f"bane {d.name[4:]} trin {a}-{b}\n" + report(d, (d / "profil.bin").read_bytes(), top, b - a + 1), flush=True)
    return out


if __name__ == "__main__":
    BUILD.mkdir(parents=True, exist_ok=True)
    subprocess.run(["cc", "-O2", "-o", EMU, C64 / "test/emu.c"], check=True)
    os.environ["CYKLUS"] = "1"
    paritet.vice = emulate
    paritet.main()
