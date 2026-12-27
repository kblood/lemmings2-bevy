#!/usr/bin/env python3
"""Koerer test/ucitest.c paa en C64 Ultimate: uploader en 1 MB testfil til /Temp,
starter programmet og tjekker, at anden halvdel er landet i REU'en.
Brug: C64U_HOST=<adresse> python3 c64/test/ucitest.py
      C64U_HOST=<adresse> python3 c64/test/ucitest.py <sti paa maskinen> <bane>
Den anden form henter en bane fra den uploadede l2levels.pak."""
import ftplib, io, os, random, subprocess, sys, time, urllib.request

HOST = os.environ.get("C64U_HOST") or sys.exit("saet C64U_HOST")
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
CC = os.path.expanduser(os.environ.get("MOS", "~/tools/llvm-mos") + "/bin/mos-c64-clang")
PRG = os.path.join(ROOT, "c64/build/ucitest.prg")

flags, level = [], None
if len(sys.argv) > 2:
    path, level = sys.argv[1], int(sys.argv[2])
    flags = [f'-DUCI_FILE="{path}"', f"-DUCI_OFFSET={level * 0x80000}ul"]
    with open(os.path.join(ROOT, "c64/build/l2levels.pak"), "rb") as f:
        f.seek(level * 0x80000)
        expected = f.read(0x80000)
subprocess.run([CC, "-Oz", *flags, "c64/test/ucitest.c", "c64/uci.c", "-o", PRG], cwd=ROOT, check=True)
if level is None:
    data = random.Random().randbytes(0x100000)
    expected = data[0x80000:]
    with ftplib.FTP(HOST, timeout=30) as ftp:
        ftp.login()
        ftp.storbinary("STOR /Temp/ucitest.bin", io.BytesIO(data))
req = urllib.request.Request(f"http://{HOST}/v1/runners:run_prg", data=open(PRG, "rb").read(),
                             headers={"Content-Type": "application/octet-stream"}, method="POST")
urllib.request.urlopen(req, timeout=20).read()
for _ in range(90):
    time.sleep(2)
    with urllib.request.urlopen(f"http://{HOST}/v1/machine:readmem?address=C000&length=128", timeout=20) as r:
        out = r.read()
    if out[0] in (0xAA, 0xEE):
        break
text = lambda b: b.split(b"\0")[0].decode("latin1")
print("raa:", out[:11].hex(" "))
print("interface:", out[1], "| identify", out[2], text(out[16:56]), "| sti", out[3], text(out[64:104]))
print("open", out[4], "seek", out[5], "load", out[6], f"tid {out[7]:02x}.{out[8]:x} s")
want = mix = 0
for b in expected:
    want = (want + b) & 0xFFFF
    mix = (mix + want) & 0xFFFF
got, gotmix = out[9] | out[10] << 8, out[11] | out[12] << 8
ok = out[0] == 0xAA and out[4] == out[5] == out[6] == 0 and (want, mix) == (got, gotmix)
print(f"sum forventet {want:04x}/{mix:04x}, faaet {got:04x}/{gotmix:04x}:", "OK" if ok else "FEJL")
sys.exit(0 if ok else 1)
