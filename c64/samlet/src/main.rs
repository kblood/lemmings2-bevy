//! Filerne til en maskine med 16 MB REU, men uden Command Interface (MiSTer,
//! eller VICE med kun et REU-billede): `lemmings2.reu` med hele spillet,
//! programmet, en tom diskette til fremgangen og en `.mgl`, der starter det hele.
//!
//!     cargo run --release -- [UD] [--data ../build]     (UD: ../build/mister)
//!     cargo run --release -- --tjek    kun prøven af udpakkeren på alle baner
//!
//! Alt tages fra `build/l2data` (pack.py), `l2c64.prg` og `expand.bin`
//! (build.sh). Musik, skærmbilleder og intro ligger udpakket på deres pladser;
//! banerne pakkes hårdere end i datamappen (pak.rs) og lægges i det ledige.
mod check;
mod disk;
mod pak;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{fs, process::exit};

const SIZE: usize = 16 << 20;
const LEVEL: usize = 512 << 10;
/// load.c og expand.s: hovedet med listerne, og koden.
const STORE: usize = 0x60_0000;
const CACHE: usize = STORE + 0x404;
/// Banken med figurernes lister (asm/bob.s, start.c): 512 KB, som programmet selv fylder.
/// Ikke lige efter CACHE: expand.s husker stammens faelles billede i begge bytes dér.
const LISTS: usize = STORE + 0x7ff;
const EXTRA: usize = STORE + 0x406;
const CODE: usize = STORE + 0x800;
const FIRST: usize = STORE + 0xe00;
/// Banen, og programmets egne pladser i REU'en (LAGRING.md): objekternes striber; de seneste
/// billeders steder, prøvernes tabel, kopien af banen, buffer, udskiftet kode og fremgang; og
/// det samlede billedes eget hoved.
const OWN: [std::ops::Range<usize>; 4] = [0..LEVEL, 0x54_0000..0x57_0000, 0x5a_0000..0x60_0000, STORE..FIRST];
/// Billedsættene til egne farver (introen og andre film: gruppe $300 og op, +2)
/// kræver paletskift, som disse maskiner ikke har.
fn own_colours(group: usize) -> bool {
    group >= 0x300 && group & 7 == 2
}
/// front.c: begyndelsen af front.bin, og antallet af numre i hvert af dens to sæt.
const FRONT: usize = 0x10_0000;
const ENTRIES: usize = 301;
/// Det af en gruppe, spillet kan bruge på disse maskiner. Melodierne ("L2TU", antal
/// billeder) er fyldt op med nuller til en fast plads, og andet sæt i front.bin er til
/// egne farver; resten af pladsen er ledig.
fn needed(group: usize, r: std::ops::Range<usize>, all: &[u8]) -> std::ops::Range<usize> {
    let end = match group {
        0x100..0x110 if &all[r.start..r.start + 4] == b"L2TU" => {
            r.start + 16 + 16 * u16::from_le_bytes([all[r.start + 4], all[r.start + 5]]) as usize
        }
        0x200..0x300 if &all[FRONT..FRONT + 4] == b"L2FE" => {
            let entry = |n: usize| u32::from_le_bytes(all[FRONT + 16 + n * 4..][..4].try_into().unwrap()) as usize;
            FRONT + (ENTRIES..2 * ENTRIES).map(entry).filter(|&a| a > 0).min().unwrap_or(usize::MAX - FRONT)
        }
        _ => r.end,
    };
    r.start..r.end.min(end).max(r.start)
}
/// Stammernes baner.
const LEVELS: usize = 120;
/// Nummeret på det første fælles billede.
const SHARED: usize = 128;

type Result<T> = std::result::Result<T, String>;

/// Pakker en gruppes filer ud (formatet: pack.py). Giver de områder, der blev skrevet.
fn unpack_group(folder: &Path, group: usize, out: &mut [u8]) -> Result<Option<std::ops::Range<usize>>> {
    let mut range: Option<std::ops::Range<usize>> = None;
    for part in 0.. {
        let name = folder.join(format!("{:02x}/{group:03x}{part:03x}", group >> 3));
        if part == 0 && !name.exists() {
            return Ok(None);
        }
        let f = fs::read(&name).map_err(|e| format!("{}: {e}", name.display()))?;
        let (start, end) = unpack_file(&f, out).ok_or(format!("{} er beskadiget", name.display()))?;
        let r = range.get_or_insert(start..end);
        *r = r.start.min(start)..r.end.max(end);
        if f[2] & 1 != 0 {
            break;
        }
    }
    Ok(range)
}

fn unpack_file(f: &[u8], out: &mut [u8]) -> Option<(usize, usize)> {
    let start = u32::from_le_bytes([*f.get(3)?, *f.get(4)?, *f.get(5)?, 0]) as usize;
    let (mut at, mut i) = (start, 6);
    let byte = |i: usize| f.get(i).map(|&b| b as usize);
    loop {
        let t = byte(i)?;
        i += 1;
        match t {
            0 => return Some((start, at)),
            1..0x80 => {
                out.get_mut(at..at + t)?.copy_from_slice(f.get(i..i + t)?);
                i += t;
                at += t;
            }
            0xe0.. => {
                let n = ((t & 31) << 8 | byte(i)?) + 1;
                out.get_mut(at..at + n)?.fill(byte(i + 1)? as u8);
                i += 2;
                at += n;
            }
            _ => {
                let mut n = (t & 63) + 4;
                if t >= 0xc0 {
                    n = ((t & 31) << 8 | byte(i)?) + 4;
                    i += 1;
                }
                let off = byte(i)? | byte(i + 1)? << 8;
                i += 2;
                if off == 0 || off > at || at + n > out.len() {
                    return None;
                }
                for k in at..at + n {
                    out[k] = out[k - off];
                }
                at += n;
            }
        }
    }
}

/// Det, flest af stammens baner har på hvert sted.
fn common(levels: &[&[u8]]) -> Vec<u8> {
    (0..LEVEL)
        .map(|i| {
            let mut best = (0, 0);
            for l in levels {
                let n = levels.iter().filter(|o| o[i] == l[i]).count();
                if n > best.0 {
                    best = (n, l[i]);
                    if 2 * n > levels.len() {
                        break;
                    }
                }
            }
            best.1
        })
        .collect()
}

/// Kører arbejdet på nogle få tråde og giver svarene i rækkefølge.
fn parallel<T: Send, R: Send>(jobs: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R>
where
    T: Sync,
{
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(4);
    let mut done: Vec<(usize, R)> = std::thread::scope(|s| {
        let all: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(job) = jobs.get(i) else { return mine };
                        mine.push((i, work(job)));
                    }
                })
            })
            .collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

/// De ledige stykker af REU'en; ingen krydser en 512 KB-grænse, hvor den
/// oprindelige REU (og VICE) tæller rundt.
struct Free(Vec<std::ops::Range<usize>>);

impl Free {
    fn new(mut used: Vec<std::ops::Range<usize>>) -> Self {
        used.sort_by_key(|r| r.start);
        let mut free = Vec::new();
        for bank in (0..SIZE).step_by(LEVEL) {
            let mut at = bank;
            for u in used.iter().filter(|u| u.start < bank + LEVEL && u.end > bank) {
                if u.start > at {
                    free.push(at..u.start);
                }
                at = at.max(u.end);
            }
            if at < bank + LEVEL {
                free.push(at..bank + LEVEL);
            }
        }
        Free(free)
    }
    fn size(&self) -> usize {
        self.0.iter().map(|r| r.len()).sum()
    }
    /// En hel, tom bank til det udpakkede fælles billede.
    fn bank(&mut self) -> Option<usize> {
        let i = self.0.iter().position(|r| r.len() == LEVEL)?;
        Some(self.0.remove(i).start)
    }
    /// Det mindste hul, der er stort nok.
    fn take(&mut self, n: usize) -> Option<usize> {
        let r = self.0.iter_mut().filter(|r| r.len() >= n).min_by_key(|r| r.len())?;
        r.start += n;
        Some(r.start - n)
    }
}

fn build(data: &Path) -> Result<Vec<u8>> {
    let folder = data.join("l2data");
    if !folder.is_dir() {
        return Err(format!("mangler {} (kør pack.py)", folder.display()));
    }
    let code = fs::read(data.join("expand.bin")).map_err(|_| "mangler expand.bin (kør build.sh)".to_string())?;
    if code.len() > FIRST - CODE {
        return Err("expand.bin er for stor".into());
    }
    let mut image = vec![0u8; SIZE];
    let mut used = OWN.to_vec();
    // (gruppe, sted, data): deler plads med noget, der allerede ligger der
    let mut shared: Vec<(usize, usize, Vec<u8>)> = Vec::new();
    for group in (0x100..0x1000).filter(|&g| !own_colours(g)) {
        let mut alone = vec![0u8; SIZE];
        let Some(r) = unpack_group(&folder, group, &mut alone)? else { continue };
        if group > 0x200 && group < 0x300 {
            alone[FRONT..FRONT + 0x1000].copy_from_slice(&image[FRONT..FRONT + 0x1000]);
        }
        let r = needed(group, r, &alone);
        if OWN.iter().any(|u| u.start < r.end && u.end > r.start) {
            return Err(format!("gruppe {group:03x} ({:06x}-{:06x}) ligger på programmets egen plads", r.start, r.end));
        }
        if used.iter().any(|u| u.start < r.end && u.end > r.start) {
            println!("gruppe {group:03x} ({:06x}-{:06x}) deler plads og pakkes", r.start, r.end);
            // et stykke krydser ingen 512 KB-grænse
            let mut at = r.start;
            while at < r.end {
                let end = r.end.min((at / LEVEL + 1) * LEVEL);
                shared.push((group, at, alone[at..end].to_vec()));
                at = end;
            }
            continue;
        }
        image[r.clone()].copy_from_slice(&alone[r.clone()]);
        used.push(r);
    }
    if used.len() < OWN.len() + 2 {
        return Err("datamappen er tom (kør pack.py)".into());
    }

    let mut levels = Vec::new();
    for n in 0..SHARED {
        let mut l = vec![0u8; LEVEL];
        if unpack_group(&folder, n, &mut l)?.is_some() {
            levels.push((n, l));
        }
    }
    // øvebanerne (efter de 120) hører til hver sin stamme
    let practice = levels.split_off(levels.iter().position(|l| l.0 >= LEVELS).unwrap_or(levels.len()));
    let tribes: Vec<&[(usize, Vec<u8>)]> = levels.chunk_by(|a, b| a.0 / 10 == b.0 / 10).collect();
    // hver stamme: det fælles billede, så banerne; alt pakkes ud igen og sammenlignes
    let bases = parallel(&tribes, |t| common(&t.iter().map(|l| &l.1[..]).collect::<Vec<_>>()));
    // det fælles billede lægges oven i det, der tilfældigvis ligger der: intet må springes over
    let anything: Vec<Vec<u8>> = bases.iter().map(|b| b.iter().map(|x| !x).collect()).collect();
    let mut jobs: Vec<Job> = Vec::new();
    for (i, t) in tribes.iter().enumerate() {
        jobs.push((SHARED + 1 + i, 0, &bases[i], &anything[i]));
        jobs.extend(t.iter().map(|l| (l.0, SHARED + 1 + i, &l.1[..], &bases[i][..])));
    }
    for (n, l) in &practice {
        let different = |b: &Vec<u8>| b.iter().zip(l).filter(|(x, y)| x != y).count();
        if let Some(i) = (0..bases.len()).min_by_key(|&i| different(&bases[i])) {
            jobs.push((*n, SHARED + 1 + i, l, &bases[i]));
        }
    }
    let nothing: Vec<Vec<u8>> = shared.iter().map(|g| g.2.iter().map(|x| !x).collect()).collect();
    let mut all: Vec<(&[u8], &[u8])> = jobs.iter().map(|j| (j.2, j.3)).collect();
    all.extend(shared.iter().zip(&nothing).map(|(g, n)| (&g.2[..], &n[..])));

    image[STORE..STORE + 4].copy_from_slice(b"L2PK");
    image[CODE..CODE + code.len()].copy_from_slice(&code);
    // hurtigst muligt at pakke ud inden for pladsen
    for (time, cache) in [(14, true), (8, true), (5, true), (14, false), (8, false), (3, false)] {
        let packed = parallel(&all, |&(data, base)| {
            let pieces = pak::pack(data, base, time);
            let mut out = base.to_vec();
            for (at, p) in &pieces {
                pak::unpack(p, &mut out, *at);
            }
            assert!(out == data, "en bane pakker ikke ud til det samme");
            pieces
        });
        let mut free = Free::new(used.clone());
        let lists = free.bank().ok_or("ingen hel, ledig bank til figurernes lister")?;
        let bank = if cache { free.bank() } else { None };
        if cache && bank.is_none() {
            continue;
        }
        let total: usize = packed.iter().flatten().map(|p| p.1.len() + 8).sum();
        if place(&mut image, &mut free, &packed, &jobs, &shared).is_none() {
            println!("{total} byte (tid {time}) kan ikke være der; prøver igen");
            continue;
        }
        image[LISTS] = (lists >> 16) as u8;
        image[CACHE] = bank.map_or(0, |b| b >> 16) as u8;
        println!("{} baner pakket til {total} byte; {} byte ledige{}", jobs.len() - tribes.len(), free.size(),
            if cache { "" } else { ", og ingen plads til stammens udpakkede billede" });
        return Ok(image);
    }
    Err("der er ikke plads til banerne".into())
}

type Job<'a> = (usize, usize, &'a [u8], &'a [u8]);

/// Lægger alle stykker i det ledige og skriver listerne. None: der er ikke plads.
fn place(image: &mut [u8], free: &mut Free, packed: &[Vec<(usize, Vec<u8>)>], jobs: &[Job], shared: &[(usize, usize, Vec<u8>)]) -> Option<()> {
    // et tals stykker, bagfra; giver det førstes adresse
    let mut put = |pieces: &[(usize, Vec<u8>)], offset: usize, mut next: usize| {
        for (at, p) in pieces.iter().rev() {
            let to = free.take(p.len() + 8)?;
            image[to..to + 3].copy_from_slice(&next.to_le_bytes()[..3]);
            image[to + 3..to + 6].copy_from_slice(&(offset + at).to_le_bytes()[..3]);
            image[to + 6..to + 8].copy_from_slice(&(p.len() as u16).to_le_bytes());
            image[to + 8..to + 8 + p.len()].copy_from_slice(p);
            next = to;
        }
        Some(next)
    };
    let mut lists = Vec::new();
    for ((number, base, ..), pieces) in jobs.iter().zip(packed) {
        let mut entry = put(pieces, 0, 0)?.to_le_bytes();
        entry[3] = *base as u8;
        lists.push((STORE + 4 + number * 4, entry[..4].to_vec()));
    }
    let mut extra: Vec<(usize, usize)> = Vec::new();
    for ((group, at, _), pieces) in shared.iter().zip(&packed[jobs.len()..]).rev() {
        let next = extra.last().filter(|e| e.0 == *group).map_or(0, |e| e.1);
        let to = put(pieces, *at, next)?;
        match extra.last_mut() {
            Some(e) if e.0 == *group => e.1 = to,
            _ => extra.push((*group, to)),
        }
    }
    assert!(extra.len() <= 31, "for mange grupper deler plads");
    for (i, (group, to)) in extra.iter().enumerate() {
        let mut e = (*group as u32).to_le_bytes().to_vec();
        e.extend((*to as u32).to_le_bytes());
        lists.push((EXTRA + i * 8, e));
    }
    lists.push((EXTRA + extra.len() * 8, vec![0xff; 4]));
    for (at, bytes) in lists {
        image[at..at + bytes.len()].copy_from_slice(&bytes);
    }
    Some(())
}

fn write(path: &Path, data: &[u8]) -> Result<()> {
    fs::create_dir_all(path.parent().unwrap()).and_then(|_| fs::write(path, data)).map_err(|e| format!("{}: {e}", path.display()))?;
    println!("{}", path.display());
    Ok(())
}

/// Kører `expand.s` fra billedet for alle baner og delte grupper, i to
/// rækkefølger, så både det pakkede og det gemte fælles billede bruges.
fn check(data: &Path, out: &Path) -> Result<()> {
    let file = out.join("games/C64/Lemmings2/lemmings2.reu");
    let image = fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let folder = data.join("l2data");
    let mut m = check::Machine::new(image);
    let front = m.reu[FRONT..FRONT + 0x1000].to_vec();
    let (mut count, mut slowest, mut sum) = (0, 0, 0);
    for n in (0..SHARED).chain((0..SHARED).rev().step_by(7)).chain((0x100..0x1000).filter(|&g| !own_colours(g))) {
        let mut want = if n < SHARED { vec![0u8; LEVEL] } else { vec![0u8; SIZE] };
        let mut range = unpack_group(&folder, n, &mut want)?;
        if n >= SHARED {
            let Some(r) = range else { continue };
            want[FRONT..FRONT + front.len()].copy_from_slice(&front);
            range = Some(needed(n, r, &want));
        }
        m.ram[0x8200..0x8800].copy_from_slice(&m.reu[CODE..FIRST]);
        // det, der ligger der i forvejen, må ikke spille ind
        let before = m.cycles;
        if range.is_some() && n < SHARED {
            m.reu[..LEVEL].fill(n as u8 ^ 0x5a);
        }
        let got = m.call(0x8200, n as u8, (n >> 8) as u8);
        match range {
            None if got == 1 => continue,
            Some(r) if got == 0 && (n >= SHARED && m.reu[r.clone()] == want[r.clone()] || n < SHARED && m.reu[..LEVEL] == want[..]) => {}
            _ => return Err(format!("gruppe {n:03x} pakkes forkert ud (svar {got})")),
        }
        if n < SHARED {
            count += 1;
            sum += m.cycles - before;
            slowest = slowest.max(m.cycles - before);
        }
    }
    let seconds = |c: u64| c as f64 / 985_248.0;
    println!("{count} udpakninger af baner er rigtige: i snit {:.1} s, højst {:.1} s ved 1 MHz (uden skærmens andel)", seconds(sum / count), seconds(slowest));
    Ok(())
}

const MGL: &str = include_str!("lemmings2.mgl");

fn run() -> Result<()> {
    let mut data = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("build");
    let (mut out, mut test) = (None, false);
    let mut args = std::env::args_os().skip(1);
    while let Some(a) = args.next() {
        if a == "--data" {
            data = args.next().ok_or("--data mangler en mappe")?.into();
        } else if a == "--tjek" {
            test = true;
        } else {
            out = Some(PathBuf::from(a));
        }
    }
    let out = out.unwrap_or(data.join("mister"));
    if test {
        return check(&data, &out);
    }
    let prg = fs::read(data.join("l2c64.prg")).map_err(|_| "mangler l2c64.prg (kør build.sh)".to_string())?;
    let image = build(&data)?;
    let games = out.join("games/C64/Lemmings2");
    write(&games.join("lemmings2.reu"), &image)?;
    write(&games.join("lemmings2.prg"), &prg)?;
    // fremgangen ligger på disketten: en, der findes, røres ikke
    let save = games.join("lemmings2.d64");
    if save.exists() {
        println!("{} (beholdt)", save.display());
    } else {
        write(&save, &disk::empty("LEMMINGS 2", "L2"))?;
    }
    write(&out.join("_Computer/Lemmings 2.mgl"), MGL.as_bytes())?;
    check(&data, &out)
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        exit(1);
    }
}
