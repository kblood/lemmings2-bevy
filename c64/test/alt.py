#!/usr/bin/env python3
"""Alle prøverne side om side: build.sh test, m3.sh, plan.sh, blandet.sh og stammer.sh.

    c64/test/alt.sh [--kun DELE] [--baner BANER] [--jobs N] [--behold]

--kun    dele med komma imellem: byg, test, m3, plan, blandet, stammer (ellers alle)
--baner  kun disse baner (1-120, komma; 11-20 giver et stykke) i test, blandet og stammer
--jobs   hvor mange VICE, der højst kører på en gang (ellers alle kerner)
--behold lad mapperne ligge

Prøverne skriver alle i c64/build, og derfor kunne de kun køre efter hinanden. Her får
hver del sit eget træ i c64/build/alt/<del>: en kopi af c64 uden build, og et tomt build
med henvisninger til de få færdige filer, delen læser. Scripterne er de samme og ved
intet om det. Rust-programmerne bygges én gang først; i træerne er `cargo` et lille
script, der finder dem, så delene ikke venter på hinandens lås.

Dommen er scriptets egen slutkode og det antal bestået-linjer, der skal være: en del,
der dør undervejs eller springer noget over, er ikke bestået. Slutkoden er 0, når alle
dele er bestået. Kraever L2_DATA, llvm-mos, VICE_ROMS, Xvfb og en c64/build med plan0-9.bin
og reu0-9.reu.
"""
import argparse
import fcntl
import os
import pathlib
import re
import shutil
import signal
import subprocess
import sys
import threading
import time

C64 = pathlib.Path(__file__).resolve().parent.parent
ROOT = C64.parent
BUILD = C64 / "build"
ALT = BUILD / "alt"
POOL = 8                    # paritet.py kører højst så mange baner på en gang

CARGO = """#!/bin/sh
# alt.py: det færdigbyggede eksempel i stedet for cargo's lås
form=debug; navn=; ordre=$1; shift
while [ $# -gt 0 ]; do
    case $1 in
        --release) form=release ;;
        --example) navn=$2; shift ;;
        -p) shift ;;
        --) shift; break ;;
        -q) ;;
        *) echo "alt.py: ukendt cargo-valg $1" >&2; exit 2 ;;
    esac
    shift
done
[ -n "$navn" ] || { echo "alt.py: cargo uden --example" >&2; exit 2; }
f="@ROOT@/target/$form/examples/$navn"
[ -x "$f" ] || { echo "alt.py: $f er ikke bygget" >&2; exit 2; }
[ "$ordre" = run ] || exit 0
exec "$f" "$@"
"""


class Part:
    def __init__(self, name, command, passed, count, weight, env=None, files=(), after=None):
        self.name, self.command, self.passed, self.count = name, command, passed, count
        self.weight, self.env, self.files, self.after = weight, env or {}, files, after
        self.tree = ALT / (after or name)
        self.log = ALT / f"{name}.log"
        self.code = self.seconds = None
        self.good = 0


def tree(part):
    """Delens eget træ."""
    t = part.tree
    shutil.copytree(C64, t / "c64", ignore=lambda d, names: {"build", "__pycache__", "target"} & set(names), symlinks=True)
    build = t / "c64/build"
    build.mkdir()
    for f in ("Cargo.toml", "Cargo.lock", "crates", "target", "demo"):
        (t / f).symlink_to(ROOT / f)
    # banernes evner er skrevet af c64-survey; kopien skal vaere nyere end kilden
    shutil.copy(BUILD / "levels.skills", build)
    for f in part.files:
        (build / f).symlink_to(BUILD / f)


def parts(options):
    chosen = options.kun.split(",")
    unknown = set(chosen) - {"byg", "test", "m3", "plan", "blandet", "stammer"}
    if unknown:
        sys.exit(f"ukendt del: {', '.join(unknown)}")
    wanted = levels(options.baner) if options.baner else range(1, 121)
    classic = [n for n in wanted if n <= 10]
    tribes = [n for n in wanted if n > 10]
    out = []
    if "byg" in chosen:
        # det almindelige spil skal ogsaa kunne linkes
        out.append(Part("byg", ["sh", "c64/build.sh"], r"^build/l2c64\.prg: \d+ byte", 1, 1))
    if "test" in chosen and classic:
        out.append(Part("test", ["sh", "c64/build.sh", "test"], r"^build/l2c64-test\.prg: \d+ byte", 1, 1, {"SKIP_AUTOPLAY": "1"}, [f"reu{n - 1}.reu" for n in classic]))
        out += [Part(f"test-{n}", ["sh", "c64/test/autplay.sh"], r"=> VUNDET$", 1, 1, {"LEVELS": str(n - 1)}, after="test") for n in classic]
    if "m3" in chosen:
        for skill in "11 12 13 14 15 16 18 33".split():
            out.append(Part(f"m3-{skill}", ["sh", "c64/test/m3.sh", skill], rf"^M3: 0x{skill} \d+/\d+ pass$", 1, 1))
    if "plan" in chosen:
        out.append(Part("plan", ["sh", "c64/test/plan.sh"], r"^Plan \d 2400/2400 pass$", 10, 10, files=[f"plan{n}.bin" for n in range(10)]))
    # hver paritet.py bygger sine overlays selv; stykker paa mindst 8 baner
    def runs(name, script, all_levels, rest):
        n = max(1, min(rest, -(-len(all_levels) // POOL)))
        for i in range(n):
            mine = all_levels[i::n]
            if mine:
                out.append(Part(f"{name}-{i + 1}" if n > 1 else name, ["sh", f"c64/test/{script}"], r"^bane .*: PARITET ", len(mine), min(POOL, len(mine)),
                                {"BANER": " ".join(map(str, mine))}))
    if "blandet" in chosen and classic:
        runs("blandet", "blandet.sh", classic, 1)
    if "stammer" in chosen and tribes:
        runs("stammer", "stammer.sh", tribes, max(1, options.jobs // POOL))
    return out


def levels(text):
    out = []
    for w in text.split(","):
        a, _, b = w.partition("-")
        out += range(int(a), int(b or a) + 1)
    return out


def run(part, env, processes):
    begun = time.monotonic()
    env = dict(env, **part.env)
    tmp = part.tree / f"tmp-{part.name}"
    tmp.mkdir(parents=True, exist_ok=True)
    env["TMPDIR"] = str(tmp)
    for attempt in (1, 2):
        with open(part.log, "w") as log:
            p = subprocess.Popen(["nice", *part.command], cwd=part.tree, env=env, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
            processes.append(p)
            part.code = p.wait()
        if 0 <= part.code < 128:
            break
        # slaaet ihjel udefra (fx en andens pkill): det siger intet om koden
        print(f"       {part.name}: afbrudt af signal {-part.code if part.code < 0 else part.code - 128}{', proeves igen' if attempt == 1 else ''}", flush=True)
    text = part.log.read_text(errors="replace")
    # stammer.sh skriver selv sporene i sin egen log
    extra = part.tree / "c64/build/stammer.txt"
    if part.name.startswith("stammer") and extra.exists():
        text += extra.read_text(errors="replace")
    part.good = len(re.findall(part.passed, text, re.M))
    part.seconds = time.monotonic() - begun
    part.text = text


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--kun", default="byg,test,m3,plan,blandet,stammer")
    p.add_argument("--baner")
    p.add_argument("--jobs", type=int, default=os.cpu_count() or 4)
    p.add_argument("--behold", action="store_true")
    o = p.parse_args()
    begun = time.monotonic()
    work = parts(o)
    if not work:
        sys.exit("ingen dele at køre")
    BUILD.mkdir(exist_ok=True)
    lock = open(BUILD / "alt.laas", "w")
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        sys.exit("alt.sh kører allerede i dette worktree")
    shutil.rmtree(ALT, ignore_errors=True)
    ALT.mkdir()
    missing = sorted({f for q in work for f in q.files if not (BUILD / f).exists()})
    if missing:
        sys.exit(f"mangler i c64/build: {', '.join(missing)} (se docstring)")
    print("bygger pc-programmerne ...", flush=True)
    made = subprocess.run(["cargo", "build", "-q", "-p", "l2-sim", "--examples"], cwd=ROOT, capture_output=True, text=True)
    if made.returncode:
        sys.exit(f"FEJL: pc-programmerne kan ikke bygges\n{made.stderr[-3000:]}")
    survey = ROOT / "crates/l2-sim/examples/c64-survey.rs"
    skills = BUILD / "levels.skills"
    if not skills.exists() or skills.stat().st_mtime < survey.stat().st_mtime:
        if subprocess.run([ROOT / "target/debug/examples/c64-survey", skills], cwd=ROOT).returncode:
            sys.exit("FEJL: banernes evner kan ikke læses (L2_DATA)")
    (ALT / "bin").mkdir()
    (ALT / "bin/cargo").write_text(CARGO.replace("@ROOT@", str(ROOT)))
    (ALT / "bin/cargo").chmod(0o755)
    env = dict(os.environ, PATH=f"{ALT / 'bin'}:{os.environ['PATH']}")
    for name in ("WAYLAND_DISPLAY", "DISPLAY", "LEVELS", "BANER", "LOG", "SKIP_AUTOPLAY"):
        env.pop(name, None)
    for part in work:
        if not part.after:
            tree(part)
    # de lange dele først; en del starter, når der er plads til dens VICE'er
    order = sorted(work, key=lambda q: -q.weight * q.count)
    done, processes, active, free = set(), [], {}, max(1, o.jobs)

    def stop(*_):
        for q in processes:
            try:
                os.killpg(q.pid, signal.SIGTERM)
            except OSError:
                pass
        sys.exit("afbrudt")

    signal.signal(signal.SIGTERM, stop)
    signal.signal(signal.SIGINT, stop)
    while order or active:
        for part in list(order):
            need = min(part.weight, o.jobs)
            if need > free or part.after and part.after not in done:
                continue
            if part.after and next(q for q in work if q.name == part.after).code:
                part.code, part.text, part.seconds = 1, f"{part.after} fejlede", 0
                order.remove(part)
                done.add(part.name)
                continue
            order.remove(part)
            free -= need
            t = threading.Thread(target=run, args=(part, env, processes), daemon=True)
            t.start()
            active[part.name] = part, t, need
        for name, (part, t, need) in list(active.items()):
            if not t.is_alive():
                del active[name]
                free += need
                done.add(name)
                ok = not part.code and part.good == part.count
                print(f"{'ok    ' if ok else 'FEJL  '} {name}: {part.good} af {part.count} ({part.seconds:.0f} s)", flush=True)
        time.sleep(0.05)
    print()
    failed = 0
    for group in "byg test m3 plan blandet stammer".split():
        mine = [q for q in work if q.name.split("-")[0] == group]
        if not mine:
            continue
        # selve bygningen af testudgaven tæller ikke som en bane
        count = [q for q in mine if q.after or not any(r.after == q.name for r in work)]
        bad = [q for q in mine if q.code or q.good != q.count]
        failed += len(bad)
        print(f"{'FEJL' if bad else 'OK  '} {group:8} {sum(q.good for q in count)} af {sum(q.count for q in count)}")
        for q in bad:
            print(f"     {q.name}: slutkode {q.code}, log {q.log if q.log.exists() else '-'}")
            tail = [line for line in q.text.splitlines() if ": PARITET" not in line]
            print("\n".join("       " + line for line in tail[-12:]))
    print(f"{'FEJL' if failed else 'ALT BESTÅET'}: {time.monotonic() - begun:.0f} s")
    if not failed and not o.behold:
        shutil.rmtree(ALT, ignore_errors=True)
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
