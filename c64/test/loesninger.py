#!/usr/bin/env python3
"""Paritet på banernes løsninger: hver plan i build/spil/<bane>.plan (spil-loes.rs)
spilles på pc'en og i C64-kernen, trin for trin, til lidt efter den sidste redning.

    python3 c64/test/loesninger.py [BANE ...]

Det er paritet.py's sammenligning, bygget een gang, med hver banes egen liste.
Løsningerne bruger evnerne som en spiller: de finder andre fejl end stammer.sh,
der giver evner på skift i 800 trin. Kør den ikke samtidig med build.sh.
"""
import pathlib
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

here = pathlib.Path(__file__).resolve().parent
source = (here / "paritet.py").read_text()
assert source.rstrip().endswith("\nmain()")
paritet = {"__name__": "paritet", "__file__": str(here / "paritet.py")}
exec(compile(source.rstrip()[: -len("main()")], "paritet.py", "exec"), paritet)

ROOT, BUILD = paritet["ROOT"], here.parent / "build"


def one(n):
    plan = BUILD / "spil" / f"{n}.plan"
    out = subprocess.run([ROOT / "target/release/examples/spil-loes", "--tjek", str(n), plan], capture_output=True, text=True, check=True).stdout.split()
    passes = min(int(out[3]) + 60, 7000) if int(out[0]) else 1500
    try:
        return paritet["run"](n - 1, passes, plan)
    except SystemExit as e:
        return False, f"bane {n}: FEJL {e}"


def main():
    levels = [int(a) for a in sys.argv[1:]] or sorted(int(f.stem) for f in (BUILD / "spil").glob("*.plan"))
    subprocess.run(["cargo", "build", "-q", "--release", "-p", "l2-sim", "--example", "spil-loes"], cwd=ROOT, check=True)
    paritet["build"]()
    good = 0
    with ThreadPoolExecutor(8) as pool:
        for ok, text in pool.map(one, levels):
            print(text, flush=True)
            good += ok
    print(f"stemmer: {good} af {len(levels)}")
    sys.exit(good != len(levels))


main()
