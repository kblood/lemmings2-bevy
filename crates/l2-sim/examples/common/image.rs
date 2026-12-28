//! Et banebillede til REU'en (uden grafik; den laegger c64-gfx i bagefter).
//! Kortet staar i c64/asm/layout.inc og tribe.inc.
#[path = "skills.rs"]
mod skills;

use l2_data::{level::Level, program::Program};
use l2_sim::{Assets, Sim, mem::*, terrain::PLANE};

/// Programmets tabeller, som stammernes kode slaar op i: $4000-$CFFF.
const PROG: std::ops::Range<u32> = 0x4000..0xd000;
const REU_PROG: usize = 0x4a000;
/// De faerdige kast ($2a8c, 16 ord) ligger under PROG.
const REU_THROWS: usize = 0x53000;
/// Stangspringerens punktbaner ($386e6, ordtabel og baner) ligger over PROG.
const PATHS: std::ops::Range<u32> = 0x386e6..0x38e40;
const REU_PATHS: usize = 0x53100;
const REU_MUSIC: usize = 0x53f00;
const REU_PARTFRAMES: usize = 0x54800;
const REU_SHOTFRAMES: usize = 0x59000;
const REU_SLOPE: usize = 0x5a600;
const REU_POURRULES: usize = 0x5ba00;
const REU_CELLS: usize = 0x55000;
const REU_MASKFIRST: usize = 0x56f80;
const REU_MASKS: usize = 0x57000;
const REU_LEVEL: usize = 0x7f060;

/// `s` skal vaere banen foer foerste trin.
pub fn build(prog: &Program, s: &Sim) -> Vec<u8> {
    let level: &Level = &s.level;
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
    masks(s, &mut reu);
    shots(prog, s, &mut reu);
    pour_rules(s, &mut reu);
    part_frames(s, &mut reu);
    header(s, &mut reu);
    record(s, &mut reu);
    skills::write(s, &mut reu);
    reu
}

/// $7f000: minutter, udgangen, evnerne, vandet og gold-graensen.
fn record(s: &Sim, reu: &mut [u8]) {
    let level = &s.level;
    reu[0x7f000] = s.minutes as u8;
    reu[0x7f050..0x7f052].copy_from_slice(&level.gold_loss.to_le_bytes());
    // Exit = liquid link 0 (contact.rs). Baner er hoejere end 192 px
    // (Holiday/Ocean op til 720 px), saa scan fuld hoyde og bredde;
    // en doer kan spanne to celler - den foerste findes raekker foerst.
    let mut door = None;
    let mut water = 0x7f00e;
    for y in (0..720).step_by(8) {
        for x in (0..s.cols * 16).step_by(16) {
            let c = s.cell(x as i16, y as i16);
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
    let (x, y) = door.unwrap();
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
        0,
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
    for a in 0..512 {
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
