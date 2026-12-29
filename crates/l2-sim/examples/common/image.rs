//! Et banebillede til REU'en (uden grafik; den laegger c64-gfx i bagefter).
//! Kortet staar i c64/asm/layout.inc og tribe.inc.
#[path = "skills.rs"]
mod skills;

use l2_data::{level::Level, program::Program};
use l2_sim::{Sim, mem::*, terrain::{NOT_SOLID, PLANE, REDRAW}};

/// Programmets tabeller, som stammernes kode slaar op i: $4000-$CFFF.
const PROG: std::ops::Range<u32> = 0x4000..0xd000;
const REU_PROG: usize = 0x4a000;
/// De faerdige kast ($2a8c, 16 ord) ligger under PROG.
const REU_THROWS: usize = 0x53000;
/// Stangspringerens punktbaner ($386e6, ordtabel og baner) ligger over PROG.
const PATHS: std::ops::Range<u32> = 0x386e6..0x38e40;
const REU_PATHS: usize = 0x53100;
const REU_MUSIC: usize = 0x53f00;
/// Viftens tabeller (c64/lib/wind.s), se `wind`.
const REU_WIND: usize = 0x53900;
const REU_PARTFRAMES: usize = 0x54800;
const REU_SHOTFRAMES: usize = 0x59000;
const REU_SLOPE: usize = 0x5ac00;
const REU_POURRULES: usize = 0x5ba00;
const REU_CELLS: usize = 0x55000;
const REU_MASKFIRST: usize = 0x56f80;
const REU_MASKS: usize = 0x57000;
const REU_LEVEL: usize = 0x7f060;
/// Gyngernes tabeller (c64/common/swing.s), se `swing_tables`.
const REU_SWING: usize = 0x7b200;
/// Terraenets animation (c64/common/redraw.s), se `terrain_anim`.
const REU_TERR: usize = 0x7b600;

/// `s` skal vaere banen foer foerste trin.
pub fn build(prog: &Program, s: &Sim) -> Vec<u8> {
    let mut reu = vec![0u8; 512 * 1024];
    for i in 0..5 * PLANE {
        reu[i * 2..i * 2 + 2].copy_from_slice(&s.planes.read(i as u32).to_le_bytes());
    }
    // Programmets hukommelse med regler (mem.rs REGIONS), samlet: objekterne
    // foerst, saa indgangene paa $41204.
    let regions = [
        (OBJECTS, 0x1bb00),
        (ENTRANCES, ENTRANCES + 0x20),
        (STEER, STEER + 0x3d80),
        (SWINGS, 0xd1704),
        (POURS, POURS + 4 * POUR_SIZE),
    ];
    let mut at = 0x40000;
    for (from, to) in regions {
        for a in (from..to).step_by(2) {
            reu[at..at + 2].copy_from_slice(&s.m.w(a).to_le_bytes());
            at += 2;
        }
    }
    // Indgangene laeses af kernen som ord med lav byte foerst (ovenfor);
    // ANIMS ligesaa.
    // NSTATES tilstande (tribe.inc); faelderne og teleporteren ligger over $7d.
    for a in (0..0x90 * 20).step_by(2) {
        reu[0x7a600 + a..0x7a600 + a + 2].copy_from_slice(&s.m.w(0xb54c + a as u32).to_le_bytes());
    }
    for a in PROG {
        reu[REU_PROG + (a - PROG.start) as usize] = prog.u8(a);
    }
    for i in 0..s.cols * s.rows {
        let c = s.cells.get(i).unwrap_or(0);
        reu[REU_CELLS + i * 4..REU_CELLS + i * 4 + 4].copy_from_slice(&c.to_le_bytes());
    }
    for a in 0..32 {
        reu[REU_THROWS + a] = prog.u8(0x2a8c + a as u32);
    }
    for a in PATHS {
        reu[REU_PATHS + (a - PATHS.start) as usize] = prog.u8(a);
    }
    // Attractorens hoererum: 11 raekker a 16 celler ($37e6c), uden for PROG.
    for a in 0..22 {
        reu[REU_MUSIC + a] = s.m.b(0x37e6c + a as u32);
    }
    // og dens lyd (pc enter.rs, ordet paa $386d0 + 2 * (stamme - 1))
    if s.a.index > 0 {
        reu[REU_MUSIC + 22] = s.m.w(0x386d0 + (s.a.index as u32 - 1) * 2) as u8;
    }
    wind(s, &mut reu);
    masks(s, &mut reu);
    shots(prog, s, &mut reu);
    pour_rules(s, &mut reu);
    part_frames(s, &mut reu);
    anim_ticks(s, &mut reu);
    swing_tables(s, &mut reu);
    terrain_anim(s, &mut reu);
    header(s, &mut reu);
    record(s, &mut reu);
    skills::write(s, &mut reu);
    reu
}

/// Gyngerne: leddenes skridt for vinklen a (to ord paa $2eae + a, lav byte
/// foerst) og boelgen ($38308, 256 byte) paa +$300.
fn swing_tables(s: &Sim, reu: &mut [u8]) {
    for a in (0..0x204).step_by(2) {
        reu[REU_SWING + a..REU_SWING + a + 2].copy_from_slice(&s.m.w(0x2eae + a as u32).to_le_bytes());
    }
    for i in 0..256 {
        reu[REU_SWING + 0x300 + i] = s.m.b(0x38308 + i as u32);
    }
}

/// Objektdele i jorden (objects.rs animate_part og terrain.rs redraw), for
/// C64'en har ikke stilens animationer. Hovedet: antal dele, der proeves hvert
/// trin, antal dele i alt, billedets sted ved start, antal staalceller med huller. $10: op til 32 masker af
/// 16 byte (maske 0 er tom). $210: delene, de levende foerst: u16 laengde,
/// u16 delens plads fra OBJECTS, u8 art (1 loeber og taelles her, 2 loeber og
/// taelles af objects.s (i Classic anim.s), 4 gyngens maaler), u8 billeder, u8 celler, u8 0; saa
/// pr. celle: soejle, raekke, venter (maske + 1), en maske pr. billede. Celler
/// uden fast jord (NOT_SOLID) er udeladt; de kan kun aendre farverne.
fn terrain_anim(s: &Sim, reu: &mut [u8]) {
    const SHOWN: [u16; 11] = [1, 2, 4, 5, 6, 7, 8, 9, 10, 11, 12];
    let links: Vec<(u32, u16)> = (0..64)
        .map(|i| (s.m.l(LINKS + i * 6), s.m.w(LINKS + i * 6 + 4) as u16))
        .filter(|l| l.0 != 0)
        .collect();
    let has_objects = links.iter().any(|l| SHOWN.contains(&l.1));
    let gauges: Vec<u32> = (0..5.min(swings(s)))
        .map(|id| s.m.l(SWINGS + id * 0x1c + 0x18) - 0x18)
        .collect();
    let mut masks: Vec<[u16; 8]> = vec![[0; 8]];
    let mut mask_of = |tile: u16| -> u8 {
        let m = skills::tile_mask(s, tile);
        let i = masks.iter().position(|&x| x == m).unwrap_or_else(|| {
            masks.push(m);
            masks.len() - 1
        });
        assert!(i < 32, "for mange masker i jordens animation");
        i as u8
    };
    // (art, plads, billeder, celler)
    let mut parts: Vec<(u8, u16, u8, Vec<(u8, u8, u8, Vec<u8>)>)> = Vec::new();
    let mut r = OBJECTS;
    while s.m.w(r) != 0 {
        let linked = links.iter().any(|l| l.0 == r);
        for i in 0..s.m.w(r) as u32 {
            let p = r + 0x16 + i * 8;
            let (x, y, g) = (s.m.w(p), s.m.w(p + 2), s.m.u(p + 4));
            if g == 0x8000 {
                continue;
            }
            let runs = g & 0x1000 != 0;
            let art = if gauges.contains(&p) {
                4
            } else if !runs {
                0
            } else if linked && (has_objects || s.a.index == 0) {
                2
            } else {
                1
            };
            let anim = if g & 0x2000 == 0 { s.a.style.anims.get((g & 0xff) as usize) } else { None };
            let mut cells = Vec::new();
            let mut frames = 1;
            if let Some(a) = anim {
                frames = a.frames.len().max(1);
                for k in 0..a.w * a.h {
                    let c = ((y >> 3) as i32 + (k / a.w) as i32) * s.cols as i32 + (x >> 4) as i32 + (k % a.w) as i32;
                    if c < 0 || c as usize >= s.cols * s.rows {
                        continue;
                    }
                    let now = s.cells.get(c as usize).unwrap_or(0);
                    if now & NOT_SOLID != 0 {
                        continue;
                    }
                    let venter = if now & REDRAW != 0 { mask_of((now & 0x3ff) as u16) + 1 } else { 0 };
                    let ids = a.frames.iter().map(|f| mask_of(f[k])).collect();
                    cells.push(((c as usize % s.cols) as u8, (c as usize / s.cols) as u8, venter, ids));
                }
            }
            // Uden celler taeller kun billedet, og kun for en linket post ses det.
            if cells.is_empty() && !(art == 1 && linked) {
                continue;
            }
            // et sprite, der loeber, taelles ogsaa her, naar objects.s mangler
            let frames = if anim.is_some() { frames } else { reu[REU_PARTFRAMES + ((p - OBJECTS) / 2) as usize] as usize };
            parts.push((art, (p - OBJECTS) as u16, frames as u8, cells));
        }
        r += s.m.u(r + 2) as u32;
    }
    // Staalceller med huller, som ingen del har: et stempel genopretter dem
    // (steel_scan). De bliver en stille del ved nulordet efter sidste post.
    let holes: Vec<usize> = (0..s.cols * s.rows).filter(|&i| skills::steel_holes(s, i)).collect();
    assert!(holes.len() <= 8, "for mange staalceller med huller");
    let holed = holes.len() as u8;
    let has = |i: usize| parts.iter().any(|p| p.3.iter().any(|c| c.1 as usize * s.cols + c.0 as usize == i));
    let lone: Vec<_> = holes
        .into_iter()
        .filter(|&i| !has(i))
        .map(|i| {
            let id = mask_of((s.cells.get(i).unwrap_or(0) & 0x3ff) as u16);
            ((i % s.cols) as u8, (i / s.cols) as u8, 0, vec![id])
        })
        .collect();
    if !lone.is_empty() {
        parts.push((0, (r - OBJECTS) as u16, 1, lone));
    }
    // En celle, en levende del tegner hvert trin, venter ikke paa en stille.
    let live: std::collections::HashSet<(u8, u8)> =
        parts.iter().filter(|p| p.0 & 3 != 0).flat_map(|p| p.3.iter().map(|c| (c.0, c.1))).collect();
    for p in parts.iter_mut().filter(|p| p.0 == 0) {
        p.3.iter_mut().filter(|c| live.contains(&(c.0, c.1))).for_each(|c| c.2 = 0);
    }
    parts.sort_by_key(|p| p.0 == 0);
    assert!(parts.len() < 256);
    let h = &mut reu[REU_TERR..REU_TERR + 7];
    h[0] = parts.iter().filter(|p| p.0 != 0).count() as u8;
    h[1] = parts.len() as u8;
    h[2..4].copy_from_slice(&s.level.start_scroll.0.to_le_bytes());
    h[6] = holed;
    h[4..6].copy_from_slice(&s.level.start_scroll.1.to_le_bytes());
    for (i, m) in masks.iter().enumerate() {
        for (y, w) in m.iter().enumerate() {
            let at = REU_TERR + 0x10 + i * 16 + y * 2;
            reu[at..at + 2].copy_from_slice(&w.to_le_bytes());
        }
    }
    let mut at = REU_TERR + 0x210;
    for (art, off, frames, cells) in parts {
        let len = 8 + cells.len() * (3 + frames as usize);
        // Oevebanernes sidste effektfelter ligger fra 0x7c000 (c64fx.rs).
        let end = if s.no_clock { 0x7c000 } else { 0x7d000 };
        assert!(at + len <= end && cells.len() < 256, "jordens animation fylder for meget");
        reu[at..at + 2].copy_from_slice(&(len as u16).to_le_bytes());
        reu[at + 2..at + 4].copy_from_slice(&off.to_le_bytes());
        reu[at + 4..at + 8].copy_from_slice(&[art, frames, cells.len() as u8, 0]);
        at += 8;
        for (col, row, venter, ids) in cells {
            reu[at..at + 3].copy_from_slice(&[col, row, venter]);
            reu[at + 3..at + 3 + ids.len()].copy_from_slice(&ids);
            at += 3 + frames as usize;
        }
    }
}

/// Viftens kraft ($1c264, 9 gange 4 byte), vinklen ($38206, 256 byte) og de
/// to ordtabeller ($37e82 lodret, $37f36 vandret, 91 ord); ord med lav byte foerst.
fn wind(s: &Sim, reu: &mut [u8]) {
    for i in 0..9 {
        reu[REU_WIND + i * 4..REU_WIND + i * 4 + 4].copy_from_slice(&s.m.l(0x1c264 + i as u32 * 4).to_le_bytes());
    }
    for i in 0..256 {
        reu[REU_WIND + 0x100 + i] = s.m.b(0x38206 + i as u32);
    }
    for (at, table) in [(0x200, 0x37e82u32), (0x300, 0x37f36)] {
        for i in 0..91 {
            reu[REU_WIND + at + i * 2..REU_WIND + at + i * 2 + 2].copy_from_slice(&s.m.w(table + i as u32 * 2).to_le_bytes());
        }
    }
}

/// Antal gynger (poster af art 0).
fn swings(s: &Sim) -> u32 {
    let (mut r, mut n) = (OBJECTS, 0);
    while s.m.w(r) != 0 {
        n += (s.m.w(r + 4) == 0) as u32;
        r += s.m.u(r + 2) as u32;
    }
    n
}

/// $7f000: minutter, udgangen, evnerne, vandet og gold-graensen. $7f037: Classics baal
/// (link-art 8; walk.s): top, hoejde, foerste kolonne og bredde i celler, u16 billedtaellerens
/// plads fra OBJECTS, foerste og sidste billede, der braender.
fn record(s: &Sim, reu: &mut [u8]) {
    let level = &s.level;
    reu[0x7f000] = s.minutes as u8;
    reu[0x7f050..0x7f052].copy_from_slice(&level.gold_loss.to_le_bytes());
    // Exit = liquid link 0 (contact.rs). Baner er hoejere end 192 px
    // (Holiday/Ocean op til 720 px), saa scan fuld hoyde og bredde;
    // en doer kan spanne to celler - den foerste findes raekker foerst.
    let mut door = None;
    let mut water = 0x7f00e;
    let mut fire: Vec<(u8, u8)> = Vec::new();
    for y in (0..720).step_by(8) {
        for x in (0..s.cols * 16).step_by(16) {
            let c = s.cell(x as i16, y as i16);
            let link = LINKS + (c >> 22 & 63) * 6;
            if s.a.classic() && c & 0x1800 == 0x800 && s.m.l(link) != 0 && s.m.w(link + 4) == 8 {
                let r = s.m.l(link);
                assert!(c >> 20 & 3 == 0 && s.m.w(r + 10) == 0x5f);
                fire.push((y as u8, (x / 16) as u8));
                reu[0x7f03b..0x7f03d].copy_from_slice(&((r - OBJECTS + 0x1c) as u16).to_le_bytes());
                reu[0x7f03d..0x7f03f].copy_from_slice(&[s.m.w(r + 6) as u8, s.m.w(r + 8) as u8]);
            }
            // Store contiguous runs of water cells as (row, first, end).
            if c & 0x0fc0_1800 == 0x401000 {
                let col = (x / 16) as u8;
                if water > 0x7f00e && reu[water - 3] == y as u8 && reu[water - 1] == col {
                    reu[water - 1] += 1;
                } else {
                    assert!(water < 0x7f00e + 48);
                    reu[water..water + 3].copy_from_slice(&[y as u8, col, col + 1]);
                    water += 3;
                }
            }
            if c & 0x0fc0_1800 == 0x1000 {
                if door.is_none() {
                    door = Some(((x as i16) + ((c >> 13) & 15) as i16, (y as i16) + ((c >> 17) & 7) as i16));
                }
            }
        }
    }
    assert!(!s.a.classic() || water < 0x7f037, "vandet naar ind i baalet");
    if let (Some(a), Some(b)) = (fire.first(), fire.last()) {
        let (high, wide) = (b.0 - a.0 + 8, b.1 - a.1 + 1);
        assert!(fire.len() == (high / 8 * wide) as usize, "baalet er ikke et rektangel");
        reu[0x7f037..0x7f03b].copy_from_slice(&[a.0, high, a.1, wide]);
    }
    // Oevebanerne har ingen udgang (kun Classic bruger stedet).
    let (x, y) = door.unwrap_or_else(|| if s.no_clock { (0, 0) } else { panic!("ingen udgang") });
    reu[0x7f001..0x7f003].copy_from_slice(&x.to_le_bytes());
    reu[0x7f003] = y as u8;
    reu[0x7f004] = 0x50 + s.a.index as u8;
    reu[0x7f005] = s.m.w(0xc02c + s.a.index as u32 * 2) as u8;
    for (i, &skill) in level.skills.iter().enumerate() {
        reu[0x7f006 + i] = skill as u8;
    }
}

/// "L2RL": banens maal og graenser.
pub fn header(s: &Sim, reu: &mut [u8]) {
    let level = &s.level;
    let style = &s.a.style;
    let entrances = level
        .placements
        .iter()
        .filter(|p| p.kind >= 0 && style.objects.get(p.kind as usize).is_some_and(|o| o.kind == 2))
        .count()
        .min(4);
    let (lo, hi) = (level.min_scroll, level.max_scroll);
    let h = &mut reu[REU_LEVEL..REU_LEVEL + 20];
    h[..4].copy_from_slice(b"L2RL");
    h[4..12].copy_from_slice(&[
        s.cols as u8,
        s.rows as u8,
        s.a.index as u8,
        level.release_rate as u8,
        s.seconds as u8,
        entrances as u8,
        s.total as u8,
        s.no_clock as u8, // en oevebane (ovl.py)
    ]);
    for (i, v) in [lo.0 + 16, lo.1 + 16, hi.0 + 335, hi.1 + 184].into_iter().enumerate() {
        h[12 + i * 2..14 + i * 2].copy_from_slice(&v.to_le_bytes());
    }
}

/// Skuddene (c64/lib/shot.s): billederne, der saetter sig i jorden (spyd og
/// pil, reb, snurretop, bold og rebkasterens udpakkede), 64 byte pr. billede:
/// dx, dy, raekker, 0 og maskens raekker a 16 punkter; og sigtets tabel
/// $38206, der ligger over programmets tabeller.
fn shots(prog: &Program, s: &Sim, reu: &mut [u8]) {
    let groups = [(2, 0, 32), (0xb, 32, 32), (6, 64, 16), (7, 80, 4), (12, 84, 1)];
    for (anim, first, count) in groups {
        for i in 0..count {
            let Some(f) = s.a.common.frame(anim, i) else { continue };
            assert!(f.w == 16 && f.h <= 16, "skudbillede {anim}/{i}: {}x{}", f.w, f.h);
            let at = REU_SHOTFRAMES + (first + i) * 64;
            reu[at..at + 4].copy_from_slice(&[f.dx as u8, f.dy as u8, f.h as u8, 0]);
            let bits = f.mask.as_deref().unwrap_or(&f.data);
            for (j, w) in bits[..f.h].iter().enumerate() {
                reu[at + 4 + j * 2..at + 6 + j * 2].copy_from_slice(&w.to_le_bytes());
            }
        }
    }
    for a in 0..1024 {
        reu[REU_SLOPE + a] = prog.u8(0x38206 + a as u32);
    }
}

/// Antal billeder i hver objektdels animation (objects.rs part_frames), paa
/// delens plads (adresse - OBJECTS) / 2; C64'en har ikke stilens animationer.
fn part_frames(s: &Sim, reu: &mut [u8]) {
    let mut r = OBJECTS;
    while s.m.w(r) != 0 {
        for i in 0..s.m.w(r) as u32 {
            let p = r + 0x16 + i * 8;
            let g = s.m.u(p + 4);
            let n = (g & 0xff) as usize;
            let len = match (g & 0x2000 != 0, g & 0x4000 != 0) {
                (true, true) => s.a.common.anims.get(n).map(Vec::len),
                (true, false) => s.a.style.sprites.anims.get(n).map(Vec::len),
                _ => s.a.style.anims.get(n).map(|a| a.frames.len()),
            };
            reu[REU_PARTFRAMES + ((p - OBJECTS) / 2) as usize] = len.unwrap_or(1) as u8;
        }
        r += s.m.u(r + 2) as u32;
    }
}

/// De linkede, loebende deles billedord (c64/common/anim.s): Classic har ikke
/// objects.s til at taelle dem. Antal, saa plads fra OBJECTS og antal billeder.
fn anim_ticks(s: &Sim, reu: &mut [u8]) {
    const REU_ANIMTICKS: usize = 0x30e00;
    let linked: std::collections::BTreeSet<u32> = (0..64).map(|i| s.m.l(LINKS + i * 6)).filter(|&r| r != 0).collect();
    let mut n = 0;
    for &r in &linked {
        for i in 0..s.m.w(r) as u32 {
            let p = r + 0x16 + i * 8;
            let g = s.m.u(p + 4);
            if g == 0x8000 || g & 0x1000 == 0 || n == 8 {
                continue;
            }
            let at = REU_ANIMTICKS + 1 + n * 3;
            reu[at..at + 2].copy_from_slice(&((p + 6 - OBJECTS) as u16).to_le_bytes());
            reu[at + 2] = reu[REU_PARTFRAMES + ((p - OBJECTS) / 2) as usize];
            n += 1;
        }
    }
    reu[REU_ANIMTICKS] = n as u8;
}

/// Haeldningens regeltabeller (filler, sand, lim: $fe44, $ff44, $10044), hver 64
/// grene i programmet, oversat til en kode pr. opslag (c64/lib/pour.s).
fn pour_rules(s: &Sim, reu: &mut [u8]) {
    for (t, table) in [0xfe44u32, 0xff44, 0x10044].into_iter().enumerate() {
        for i in 0..64 {
            let at = table + i * 4;
            let disp = if s.m.b(at + 1) == 0 { s.m.w(at + 2) as i32 } else { s.m.b(at + 1) as i8 as i32 };
            reu[REU_POURRULES + t * 64 + i as usize] = match (at as i32 + 2 + disp) as u32 {
                0x10244 => 0,
                0x10252 => 1,
                0x10254 => 2,
                0x10266 => 3,
                0x10268 => 4,
                _ => 5,
            };
        }
    }
}

/// Alle terraenmasker, 128 byte pr. billede: dx, dy, raekker, ord pr. raekke,
/// derefter raekkerne (ord med lav byte foerst). `REU_MASKFIRST[n]` er maske
/// n's foerste billede. 13-15 er de billeder fra faellesbanken, pc'en tegner
/// i jorden (stacker, platformer, planter); bit 7 i ord pr. raekke siger "tegn".
fn masks(s: &Sim, reu: &mut [u8]) {
    let terrain = s.a.masks.anims.len();
    assert!(terrain < 13);
    let drawn = [(13, 3), (14, 4), (15, 0x12)];
    let mut slot = 0;
    for (n, anim, draw) in (1..=terrain).map(|n| (n, n - 1, false)).chain(drawn.map(|(n, a)| (n, a, true))) {
        let bank = if draw { &s.a.common } else { &s.a.masks };
        reu[REU_MASKFIRST + n] = slot as u8;
        for i in 0..bank.anims[anim].len() {
            let f = bank.frame(anim, i).unwrap();
            let words = f.w / 16;
            assert!(slot < 128 && f.h * words * 2 <= 92, "maske {n}: {}x{}", f.w, f.h);
            let at = REU_MASKS + slot * 128;
            let flag = if draw { 0x80 } else { 0 };
            reu[at..at + 4].copy_from_slice(&[f.dx as u8, f.dy as u8, f.h as u8, words as u8 | flag]);
            // masken, naar billedet har en (som pc'ens stempel); for de tegnede
            // er det faste plan lig masken
            let bits = f.mask.as_deref().unwrap_or(&f.data);
            for (j, w) in bits[..f.h * words].iter().enumerate() {
                reu[at + 4 + j * 2..at + 6 + j * 2].copy_from_slice(&w.to_le_bytes());
            }
            slot += 1;
        }
    }
}
