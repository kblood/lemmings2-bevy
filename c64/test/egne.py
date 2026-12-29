#!/usr/bin/env python3
"""Banerne i deres egne farver, proevet i VICE: pakken og palet-kommandoen paa C64
Ultimate er efterlignet (test/uci-pak.c), og pakkens stykker for den ene bane ligger
i REU'en. Skaermbilledet laves med den palet, spillet selv satte sidst.

  UCI=test/uci-pak.c sh build.sh script
  python3 test/egne.py UD.png BANE BILLEDER [--uden] [tid:stilling ...]

BANE er 0-119; BILLEDER er tiden (50 pr. sekund), og stillingerne er som i
play.py (fire ved ca. 300 starter banen). --uden: pakken er uden de egne farver.
Udskriver de satte paletter og tjekker REU'en mod det saet, banen skulle have."""
import os
import pathlib
import subprocess
import sys
import tempfile

root = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(root))
import image as reu_image  # noqa: E402
import pack  # noqa: E402

args = sys.argv[1:]
without = "--uden" in args
if without:
    args.remove("--uden")
shot, level, frames, steps = pathlib.Path(args[0]).resolve(), int(args[1]), int(args[2]), args[3:]
prg = root / "build/l2c64-script.prg"
HOME, OWN = 0x600000, 0x680000          # banens stykker af pakken

start = reu_image.image(level, chosen=False)
with tempfile.TemporaryDirectory() as tmp:
    tmp = pathlib.Path(tmp)
    one = tmp / "bane.reu"
    one.write_bytes(start[:pack.LEVEL])
    subprocess.run([sys.executable, root / "ovl.py", prg, one], check=True, stdout=subprocess.DEVNULL)
    base = bytearray(one.read_bytes())
    own = (root / f"build/egne{level}.bin").read_bytes()
    assert len(own) == pack.OWN
    start[:pack.LEVEL] = bytes(pack.LEVEL)      # alt skal komme fra pakken
    start[0x7F053:0x7F055] = bytes([0xB5, level])
    start[HOME:HOME + pack.LEVEL] = base
    start[OWN:OWN + len(own)] = own
    parts = [(level * pack.LEVEL, pack.LEVEL, HOME)]
    if not without:
        parts.append((pack.PAK_OWN + level * pack.OWN, pack.OWN, OWN))
    table = b"".join(b"".join((v >> 8).to_bytes(n, "little") for v, n in zip(p, (3, 2, 2))) + b"\0" for p in parts)
    start[0x5B8000:0x5B8000 + len(table)] = table
    machine = bytes((i * 16 + 8) & 255 for i in range(48))      # maskinens "egne" farver
    start[0x5B9000:0x5B9040] = machine + bytes(16)
    script, before = bytearray(), 0
    for step in steps:
        at, what = step.split(":")
        arg = 0
        if what.startswith("g"):
            slot, lemming = (int(x) for x in what[1:].split("."))
            bits, arg = 0x80, lemming << 3 | slot
        elif what[0] in "xy":
            n = int(what[1:])
            bits, arg = (0x40 | n >> 8 if what[0] == "x" else 0x20), n & 255
        else:
            bits = sum({"u": 1, "d": 2, "l": 4, "r": 8, "f": 16}.get(c, 0) for c in what)
        script += (int(at) - before if int(at) >= before else int(at)).to_bytes(2, "little") + bytes([bits, arg])
        before = int(at)
    script += b"\xff\xff\0\0"
    start[0x5B0000:0x5B0000 + len(script)] = script

    def run(palette):
        reu = tmp / "ram.reu"
        reu.write_bytes(start)
        vpl = tmp / "egne.vpl"
        vpl.write_text("".join(f"{r:02X} {g:02X} {b:02X} 0\n" for r, g, b in zip(*[iter(palette)] * 3)))
        env = dict(os.environ, VICE_EXTRA=f"-reuimage {reu} -reuimagerw -VICIIextpal -VICIIpalette {vpl} -VICIIfilter 0")
        env.pop("WAYLAND_DISPLAY", None)
        subprocess.run(["sh", root / "test/run.sh", prg, shot, str(3_000_000 + frames * 19656), "16384"], env=env, check=True)
        return reu.read_bytes()

    after = run(own[-64:-16])
    count = after[0x5B9030]
    log = [after[0x5B9100 + i * 256:][:48] for i in range(count)]
    front = (root / "build/front.bin").read_bytes()
    at = int.from_bytes(front[16 + 4 * (1561 + 1560):][:3], "little")
    known = {front[at + i * 48:][:48]: n for i, n in enumerate(("menu", "kort", "sider"))}
    known[machine] = "maskinens"
    known[own[-64:-16]] = "banens"
    print("paletter:", " ".join(known.get(p, "UKENDT " + p.hex()) for p in log))
    if log and log[-1] != own[-64:-16]:     # billedet, som det ses med den sidste
        run(log[-1])
    # det, der ligger i REU'en, uden det, som spillet selv retter (jorden, der graves)
    want = bytearray(base)
    if not without:
        for reu, size, offset in ((0x72400, 0x8000, 0), (0x30000, 0xC000, 0x8000)):
            want[reu:reu + size] = own[offset:offset + size]
    for name, a, b in (("hoved, panel", 0x30000, 0x32000), ("bitmap", 0x32000, 0x3A000), ("skaerm- og farve-RAM", 0x3A000, 0x3C000),
                       ("lemmingerne", 0x5C000, 0x72400), ("objekter og effekter", 0x72400, 0x7A400)):
        print(f"{name}: {sum(x != y for x, y in zip(after[a:b], want[a:b]))} byte afviger")
