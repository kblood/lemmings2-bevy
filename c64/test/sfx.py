"""Dommen over lydproeven (sfx.sh): sfx.py SID-DUMP WAV irq.s"""
import array
import re
import sys
import wave

FRAME, HZ = 19656, 985248


def table(source, name):
    text = re.search(rf"^{name}:\s*\.byte (.*)$", source, re.M).group(1)
    return [int(v.strip().lstrip("$"), 16 if "$" in v else 10) for v in text.split(",")]


writes, now = [], 0
for line in open(sys.argv[1]):
    delta, reg, value = map(int, line.split())
    now += delta
    writes.append((now, reg, value))
source = open(sys.argv[3]).read()
length, first, add, form = (table(source, n) for n in ("fxlen", "fxfreq", "fxadd", "fxw"))
problems = []


def check(ok, text):
    if not ok:
        problems.append(text)


# en effekt begynder, naar stemme 3 faar sin klang ($d414 = $f4) af effect:
starts = [t for t, reg, value in writes if reg == 20 and value == 0xF4]
check(len(starts) == 5, f"{len(starts)} effekter begyndte, ventede 5")
for i, begin in enumerate(starts):
    n = [0, 1, 2, 3, 0][i]
    end = begin + length[n] * FRAME + FRAME // 2
    mine = [(t, reg, v) for t, reg, v in writes if begin <= t < end]
    pitch = [v for t, reg, v in mine if reg == 15][:length[n] - 1]
    want = [(first[n] + add[n] * k) & 255 for k in range(1, length[n])]
    check(pitch == want, f"effekt {n + 1}: tonerne {pitch}, ventede {want}")
    gates = [(t, v) for t, reg, v in mine if reg == 18]
    check([v for _, v in gates[:length[n]]] == [form[n]] * (length[n] - 1) + [form[n] & 0xFE], f"effekt {n + 1}: kontrol {[v for _, v in gates]}")
    if i < 4:
        last = gates[-1][0] - gates[0][0]
        check(abs(last - (length[n] - 1) * FRAME) < 1500, f"effekt {n + 1}: varede {last / FRAME:.1f} billeder, ventede {length[n] - 1}")

# musikken: hvert billede stemme 1, og stemme 3 undtagen mens effekten har den
music = [t for t, reg, v in writes if reg == 1 and v == 0x12]
third = [t for t, reg, v in writes if reg == 15 and v == 0x0E and t >= music[0]]
check(len(music) == 60, f"musikken spillede {len(music)} billeder, ventede 60")
check(max((b - a for a, b in zip(music, music[1:])), default=0) < FRAME * 1.2, "musikken hakkede")
check(len(third) == 61 - length[0], f"stemme 3 fik {len(third)} billeder musik, ventede {61 - length[0]}")

with wave.open(sys.argv[2]) as w:
    rate = w.getframerate()
    sound = array.array("h", w.readframes(w.getnframes()))[::w.getnchannels()]


# de to koersler begynder ikke lige hurtigt: den foerste lyd er den foerste effekt. Et
# enkelt smaeld, naar SID'en taendes, taeller ikke: lyden skal vare ved i 40 ms
hold = rate // 25
onset = next((i for i, v in enumerate(sound) if abs(v) > 1500 and max(map(abs, sound[i + hold // 2:i + hold]), default=0) > 1500), 0) * HZ / rate
late = onset - starts[0] - FRAME if starts else 0


def peak(a, b):
    a, b = a + late, b + late
    part = sound[int(a * rate / HZ):int(b * rate / HZ)]
    return max(part) - min(part) if part else 0


loud, quiet = [], []
if len(starts) == 5 and music:
    for n, begin in enumerate(starts[:4]):
        loud.append(peak(begin + FRAME, begin + (length[n] - 1) * FRAME))
        # klangen doer ud paa godt 0,1 s
        quiet.append(peak(begin + (length[n] + 8) * FRAME, begin + 49 * FRAME))
    loud.append(peak(music[2], music[-1]))
    check(min(loud) > 2000, f"for svag lyd i optagelsen: {loud}")
    check(max(quiet[:3]) < min(loud) / 10, f"stoej i pauserne: {quiet}")
print(f"SFX: {len(writes)} skrivninger til SID'en, udsving {loud}, i pauserne {quiet}")
print("\n".join(f"  {p}" for p in problems) + ("\nFAIL" if problems else "PASS"))
sys.exit(bool(problems))
