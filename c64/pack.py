#!/usr/bin/env python3
"""Pakker banebilleder, menuskaerme, musik og intro til mappen build/l2data og
(til C64 Ultimate) til build/l2levels.pak.

Mappen henter spillet paa samme maade paa C64 Ultimate (Command Interface) og
i VICE (mappen som drev 8), og load.c pakker filerne ud i REU'en (unpack.s).
Pakken er de samme data upakket i een fil: den er langt hurtigere paa C64
Ultimate, saa spillet bruger den, naar den findes (LAGRING.md).

En gruppe er det, spillet henter paa en gang; dens filer hedder GGGPPP (gruppe
og del, hex) og ligger i undermappen GG (gruppen / 8). Hver fil er:

    2 byte    loadadresse (spises af LOAD)
    1 byte    1 = sidste del i gruppen
    3 byte    REU-adresse
    stumper   indtil 0
      $00              slut
      $01-$7F          saa mange byte, som de staar
      %10llllll lo hi  kopier l+4 byte fra (hi,lo) byte bagud
      %110lllll ll lo hi   det samme, laengden er (lllll ll)+4
      %111lllll ll bb  (lllll ll)+1 gange byten bb

En fil fylder hoejst 12 KB, skriver aldrig over en 512 KB-graense i REU'en og
kopierer kun fra sit eget.

    python3 pack.py [--kontrol]     (--kontrol: pak ud igen og sammenlign)

Foerst: cargo run -p l2-sim --example c64-reu -- 120
      cargo run --release -p l2-sim --example c64-gfx
      cargo run --release -p l2-app --no-default-features --example c64-front
      musikken (MUSIK.md), intro/build.sh og build.sh (skriver overlay i banerne)
"""
import multiprocessing
import pathlib
import shutil
import sys

build = pathlib.Path(__file__).resolve().parent / "build"
LEVELS, LEVEL = 120, 512 * 1024
# filens indhold efter loadadressen: bufferen er $5800-$87FF (load.c)
LIMIT = 12 * 1024
ADDRESS = 0xA000                # loadadressen er ligegyldig: spillet bestemmer selv
BANK = 512 * 1024
# korte gentagelser koster mere at pakke ud, end de sparer at hente
MINMATCH, MINOFFSET = 10, 16
# grupper (load.h)
G_MUSIC, G_TUNE, G_ENDING, G_FRONT, G_INTRO = 0x100, 0x101, 0x10D, 0x200, 0x300
G_SLUT, G_AWARD = 0x308, 0x310
MUSIC, FRONT, INTRO = 0x80000, 0x100000, 0xC00000
FRONT_BLOCK = 32 * 1024
SLOT = 0x18000                  # en stammemelodi
TUNES = [a + i * SLOT for a, n in ((0xB00000, 5), (0xB80000, 5), (0x500000, 2)) for i in range(n)]
# pakkens faste pladser (load.c)
PAK_MUSIC, PAK_INTRO, PAK_TUNES = LEVELS * LEVEL, 0x4040000, 0x4840000
PAK_SLUT, PAK_AWARD = 0x4A00000, 0x4C00000
# introen, slutningen og talismanen: samme slags fil og samme sted i REU'en
FILMS = {G_INTRO: ("intro.bin", PAK_INTRO), G_SLUT: ("slut.bin", PAK_SLUT), G_AWARD: ("award.bin", PAK_AWARD)}
SCENE_PART = 0x80000            # slutningen og talismanen: i pakken har hvert saet sin faste plads (load.c)


def pack_part(data, start, stop):
    """Pakker data[start:], til filen er fuld. Giver (bytes, ny start)."""
    out = bytearray()
    lit = bytearray()
    table = {}
    i = start
    room = LIMIT - 4 - 1        # hoved og slutbyte

    def flush():
        while lit:
            piece = lit[:127]
            del lit[:127]
            out.append(len(piece))
            out.extend(piece)

    while i < stop:
        # plads til de ventende litteraler og een stump mere
        if len(out) + len(lit) + (len(lit) + 126) // 127 + 6 > room:
            break
        b = data[i]
        run = 1
        top = min(stop - i, 8192)
        while run < top and data[i + run] == b:
            run += 1
        best, off = 0, 0
        key = data[i:i + MINMATCH]
        chain = table.get(key)
        if chain and len(key) == MINMATCH and stop - i >= MINMATCH:
            top = min(stop - i, 8192 + 3)
            for c in reversed(chain[-24:]):
                if i - c > 0xFFFF:
                    break
                if i - c < MINOFFSET:
                    continue
                n = MINMATCH
                while n < top and data[c + n] == data[i + n]:
                    n += 1
                if n > best:
                    best, off = n, i - c
                    if n == top:
                        break
        if run >= 5 and run >= best:
            flush()
            out += bytes([0xE0 | (run - 1) >> 8, (run - 1) & 255, b])
            n = run
        elif best > MINMATCH or best == MINMATCH and not lit:
            flush()
            if best <= 67:
                out.append(0x80 | (best - 4))
            else:
                out += bytes([0xC0 | (best - 4) >> 8, (best - 4) & 255])
            out += off.to_bytes(2, "little")
            n = best
        else:
            lit.append(b)
            n = 1
        for p in range(i, i + n, 1 if n < 32 else 7):
            chain = table.setdefault(data[p:p + MINMATCH], [])
            chain.append(p)
        i += n
    flush()
    out.append(0)
    return out, i


def group(job):
    """(gruppe, REU-adresse, data) -> [(filnavn, indhold)]"""
    number, reu, data = job
    files = []
    at = 0
    while at < len(data):
        stop = min(len(data), at + BANK - (reu + at) % BANK)
        body, end = pack_part(data, at, stop)
        head = ADDRESS.to_bytes(2, "little") + bytes([end == len(data)]) + (reu + at).to_bytes(3, "little")
        files.append((f"{number:03x}{len(files):03x}", bytes(head + body)))
        at = end
    assert len(files) <= 4096
    return files


def unpack(files, reu):
    """Pakker en gruppes filer ud i reu (bytearray), som unpack.s goer."""
    for name, f in files:
        d = int.from_bytes(f[3:6], "little")
        first = d
        i = 6
        while True:
            t = f[i]
            i += 1
            if not t:
                break
            if t < 0x80:
                reu[d:d + t] = f[i:i + t]
                i += t
                d += t
            elif t >= 0xE0:
                n = ((t & 31) << 8 | f[i]) + 1
                reu[d:d + n] = bytes([f[i + 1]]) * n
                i += 2
                d += n
            else:
                if t >= 0xC0:
                    n = ((t & 31) << 8 | f[i]) + 4
                    i += 1
                else:
                    n = (t & 63) + 4
                off = f[i] | f[i + 1] << 8
                i += 2
                assert first <= d - off, name
                for k in range(n):
                    reu[d + k] = reu[d - off + k]
                d += n
        assert i == len(f) and len(f) - 2 <= LIMIT and first // BANK == (d - 1) // BANK, name


def read(name, hint):
    path = build / name
    if not path.exists():
        sys.exit(f"mangler {path} ({hint})")
    return path.read_bytes()


def jobs():
    for n in range(LEVELS):
        image = bytearray(read(f"reu{n}.reu", "c64-reu"))
        if len(image) != LEVEL:
            sys.exit(f"reu{n}.reu: {len(image)} byte, ventede {LEVEL}")
        if image[0x30000:0x30004] != b"L2GF":
            sys.exit(f"reu{n}.reu: ingen grafik, koer c64-gfx")
        image[0x7F040] = 0                  # spilleren spiller selv: ingen autoplay
        image[0x7F100:0x7F164] = bytes(100)  # og ingen loesningsplan
        yield n, 0, bytes(image)
    music = read("music.bin", "MUSIK.md")
    # titelmelodien ved start, slutmelodien (anden halvdel) foerst naar den skal bruges
    yield G_MUSIC, MUSIC, music[:0x20000]
    yield G_ENDING, MUSIC + 0x20000, music[0x20000:]
    tunes = read("tunes.bin", "MUSIK.md")
    if len(tunes) != len(TUNES) * SLOT:
        sys.exit("tunes.bin har en forkert stoerrelse")
    for n, at in enumerate(TUNES):
        yield G_TUNE + n, at, tunes[n * SLOT:(n + 1) * SLOT]
    front = read("front.bin", "l2-app-eksemplet c64-front")
    for n in range(0, len(front), FRONT_BLOCK):
        yield G_FRONT + n // FRONT_BLOCK, FRONT + n, front[n:n + FRONT_BLOCK]
    # introen: hoved, afspiller og lyd; saa de faste farver og de egne farver,
    # der begge laegges paa de faste farvers plads (intro/player.c)
    for number, (name, _) in FILMS.items():
        if (build / name).exists():
            film = (build / name).read_bytes()
            at = [int.from_bytes(film[8 + i * 8:11 + i * 8], "little") for i in range(3)]
            size = [int.from_bytes(film[12 + i * 8:15 + i * 8], "little") for i in range(3)]
            yield number, INTRO, film[:at[0] + size[0]]
            for i in (1, 2):
                if size[i]:
                    yield number + i, INTRO + at[1], film[at[i]:at[i] + size[i]]


def check(job):
    number, reu, data = job
    files = group(job)
    ram = bytearray(reu + len(data))
    unpack(files, ram)
    assert ram[reu:] == data, f"gruppe {number:03x} pakker ikke ud til det samme"
    return files


def write_pak(groups):
    """Den samme, upakket i een fil."""
    with open(build / "l2levels.pak", "wb") as pak:
        for number, reu, data in groups:
            if number < LEVELS:
                at = number * LEVEL
            elif number == G_MUSIC:
                at = PAK_MUSIC
            elif number == G_ENDING:
                at = PAK_MUSIC + 0x20000
            elif G_TUNE <= number < G_TUNE + len(TUNES):
                at = PAK_TUNES + (number - G_TUNE) * SLOT
            elif G_FRONT <= number < G_INTRO:
                at = PAK_MUSIC + 0x40000 + (number - G_FRONT) * FRONT_BLOCK
            else:       # filmenes stykker, hvor de ligger i filen
                name, at = FILMS[number & ~7]
                film = (build / name).read_bytes()
                i = number & 7
                if number >= G_SLUT:
                    assert len(data) <= SCENE_PART, "scenen er for stor til pakken"
                    data = data.ljust(SCENE_PART, b"\0")
                    at += i * SCENE_PART
                elif i:
                    at += int.from_bytes(film[8 + i * 8:11 + i * 8], "little")
            pak.seek(at)
            pak.write(data)
        return pak.seek(0, 2)


def main():
    work = check if "--kontrol" in sys.argv else group
    groups = list(jobs())
    with multiprocessing.Pool() as pool:
        done = pool.map(work, groups, chunksize=1)
    out = build / "l2data"
    out.mkdir(exist_ok=True)
    # gamle datafiler vaek; fremgangen (lemmings2.sav) bliver
    for old in out.iterdir():
        if old.is_dir() and len(old.name) == 2:
            shutil.rmtree(old)
    count = size = 0
    for (number, _, _), files in zip(groups, done):
        folder = out / f"{number >> 3:02x}"
        folder.mkdir(exist_ok=True)
        for name, content in files:
            (folder / name).write_bytes(content)
            count += 1
            size += len(content)
    levels = sum(len(c) for files in done[:LEVELS] for _, c in files)
    print(f"{out}: {count} filer, {size} byte (en bane i snit {levels // LEVELS})")
    print(f"{build / 'l2levels.pak'}: {write_pak(groups)} byte")


if __name__ == "__main__":
    main()
