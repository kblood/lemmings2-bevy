#!/usr/bin/env python3
"""Deler en binær fil i chunk-PRG-filer, som C-programmet kan loade ind i REU'en.

C64'ens eneste rene skrubeplads er $0400-$07FF (1 KB): programmet ligger fra $0801 og
op, skærmene i $8C00/$CC00, bitmapterne i $A000/$E000. Derfor loader programmet filen
chunk for chunk via KERNAL (LOAD"navn",8,1 lægger indholdet på den adresse der står i
filhovedet), og staser hver chunk i REU'en. Her: levels.bin -> chunks/L2D000.prg, ...
Hver fil er 2 bytes little-endian adresse ($0400) fulgt af chunken.
"""
import pathlib
import subprocess
import sys

ADDR = 0x0400
CHUNK = 1024


def main() -> int:
    src = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "build/levels.bin")
    dst = pathlib.Path(sys.argv[2] if len(sys.argv) > 2 else "build/chunks")
    data = src.read_bytes()
    dst.mkdir(parents=True, exist_ok=True)
    for old in dst.glob("L2D*.prg"):
        old.unlink()
    n = 0
    for off in range(0, len(data), CHUNK):
        chunk = data[off : off + CHUNK]
        body = ADDR.to_bytes(2, "little") + chunk
        # PRG-fyldes med 0xFF op til en fast størrelse? Nej: KERNAL lægger kun de bytes der er.
        (dst / f"L2D{n:03d}.prg").write_bytes(body)
        n += 1
    print(f"{src}: {len(data)} bytes -> {n} chunks i {dst}")
    # En rigtig d64: VICE kan ikke montere en mappe som drev (VICE 3.9), så chunk-filerne
    # skrives ind i et billigt d64-billed med c1541.
    img = dst.parent / (dst.name + ".d64")
    if img.exists():
        img.unlink()
    subprocess.run(["c1541", "-format", "l2data,00", "d64", str(img)], check=True,
                   capture_output=True)
    cmd = ["c1541", "-attach", str(img)]
    for k in range(n):
        cmd += ["-write", str(dst / f"L2D{k:03d}.prg"), f"L2D{k:03d}"]
    subprocess.run(cmd, check=True, capture_output=True)
    print(f"{img}: {n} filer")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())