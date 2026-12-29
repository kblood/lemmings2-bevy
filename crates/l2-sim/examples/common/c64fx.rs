//! Effekterne til C64 (c64/fx.c): billederne fra pc'ens fælles bank omsat til
//! felter på 24x21 punkter (bob_draws format) og de få tabeller, som
//! tegningen mangler. Ligger på REU $76800 i hvert banebillede (se
//! c64/STAMMER.md, "Effekter"):
//!
//!     $000  16 poster à 8 byte: felt (u16), søjler, rækker, dx, dy, farve, billeder
//!     $080  pc-farve 0-15 -> multicolour-værdi 1-3
//!     $090  bombens billede pr. retning ($29f2)
//!     $100  Classic: figurens (hot_x, hot_y) pr. tilstand; stammer: skiens kurver ($38e9e)
//!     $300  felterne, 64 byte
//!     $1400 Classic: eksplosionens stumper ($49f42), 53 billeder à 160 byte

use l2_data::{gfx::CLEAR, program::Program};
use l2_sim::{Sim, mem::LINKS};

pub const AT: usize = 0x76800;
pub const END: usize = 0x7a400;
const TILES: usize = 0x300;
const PARTICLES: usize = 0x1400;
/// Oevebanerne har alle effekter; det, der ikke er plads til, kommer her, efter jordens
/// animation (image.rs REU_TERR), som er kort paa dem.
const SPARE: usize = 0x7c000;
const SPARE_END: usize = 0x7d000;

/// Effekternes numre (fx.c har de samme) og billederne i fællesbanken.
const IMAGES: [usize; 16] = [2, 6, 7, 8, 0xb, 0xe, 0, 1, 0xa, 0xf, 0x10, 0x11, 0x13, 0x15, 9, 0x14];
/// Granat, ballon, faldskærm, eksplosion, stråle, flamme og kanonens lunte får egne farver på bar baggrund.
const HOT: [usize; 8] = [3, 6, 7, 8, 10, 11, 12, 15];

fn wanted(effect: usize, skills: &[u8], cannon: bool) -> bool {
    let has = |list: &[u8]| list.iter().any(|s| skills.contains(s));
    match effect {
        0 => has(&[0x05, 0x1b]),
        1 => has(&[0x1b]),
        2 => has(&[0x10]),
        3 => has(&[0x1a, 0x21]),
        4 => has(&[0x2d]),
        6 | 7 => has(&[0x04]),
        10 => has(&[0x17]),
        11 => has(&[0x24]),
        12 => has(&[0x28]),
        13 => has(&[0x2b]),
        14 => has(&[0x0f]),
        15 => cannon,
        _ => true,
    }
}

/// `rgb`: banens 16 farver; `lemming`: de tre figurfarver (C64-numre);
/// `palette`: C64'ens farver; `bg`: baggrunden.
#[allow(clippy::too_many_arguments)]
pub fn write(
    prog: &Program, s: &Sim, skills: &[u8], rgb: &[[f32; 3]; 16], lemming: [u8; 3], bg: u8,
    palette: &[[u8; 3]; 16], dist: impl Fn([f32; 3], [f32; 3]) -> f32, common: &l2_data::gfx::SpriteBank,
    reu: &mut [u8],
) -> usize {
    reu[AT..END].fill(0);
    let c64 = |i: u8| palette[i as usize].map(f32::from);
    let near = |c: [f32; 3], among: &[u8]| (0..among.len()).min_by(|&a, &b| dist(c, c64(among[a])).total_cmp(&dist(c, c64(among[b])))).unwrap();
    let plain: [u8; 16] = std::array::from_fn(|v| 1 + near(rgb[v], &lemming) as u8);
    reu[AT + 0x80..AT + 0x90].copy_from_slice(&plain);
    for i in 0..32 {
        reu[AT + 0x90 + i] = prog.u8(0x29f2 + i as u32 * 2 + 1);
    }
    let classic = s.a.index == 0;
    if classic {
        for i in 0..0x90u32 {
            let t = 0xb54c + i * 20;
            let [hx, hy, state] = [2, 4, 14].map(|k| s.m.w(t + k));
            let at = AT + 0x100 + (state as u16 as usize).min(0x8f) * 2;
            if reu[at] == 0 && reu[at + 1] == 0 {
                reu[at] = hx as u8;
                reu[at + 1] = hy as u8;
            }
        }
        if skills.contains(&0x18) {
            for a in 0..53 * 160 {
                reu[AT + PARTICLES + a] = prog.u8(0x49f42 + a as u32);
            }
        }
    } else {
        for a in 0..0x200 {
            reu[AT + 0x100 + a] = prog.u8(0x38e9e + a as u32);
        }
    }

    let mut end = if classic { PARTICLES } else { END - AT };
    let mut hole = (usize::MAX / 128, 0);
    // kanoner med lunte: link-art 1 (objects.rs run_objects)
    let cannon = (0..64).any(|i| s.m.l(LINKS + i * 6) != 0 && s.m.w(LINKS + i * 6 + 4) == 1);
    let mut tile = 0;
    for (effect, &anim) in IMAGES.iter().enumerate() {
        if !wanted(effect, skills, cannon) {
            continue;
        }
        let frames: Vec<_> = (0..common.anims[anim].len()).map(|i| common.frame(anim, i)).collect();
        // Boksen om alt, der ses, i forhold til billedets sted.
        let (mut x0, mut y0, mut x1, mut y1) = (999i32, 999i32, -999i32, -999i32);
        for f in frames.iter().flatten() {
            for (i, &v) in f.image.px.iter().enumerate() {
                if v != CLEAR {
                    let (x, y) = (f.dx as i32 + (i % f.image.w) as i32, f.dy as i32 + (i / f.image.w) as i32);
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
                }
            }
        }
        if x1 < x0 {
            continue;
        }
        // En smule over et felt skæres væk i begge sider.
        let cols = ((x1 - x0 + 21) / 24).max(1);
        let rows = ((y1 - y0 + 19) / 21).max(1);
        let ox = x0 + ((x1 - x0 - cols * 24).max(0)) / 2;
        let oy = y0 + ((y1 - y0 - rows * 21).max(0)) / 2;
        // Farverne: de lyseste i den ene, resten i den anden.
        let mut value = plain;
        let mut screen = 0;
        if HOT.contains(&effect) {
            let luma = |v: usize| 0.3 * rgb[v][0] + 0.6 * rgb[v][1] + 0.1 * rgb[v][2];
            let mut used: Vec<(usize, usize)> = Vec::new();
            for &v in frames.iter().flatten().flat_map(|f| f.image.px.iter()).filter(|&&v| v != CLEAR) {
                match used.iter_mut().find(|u| u.0 == (v & 15) as usize) {
                    Some(u) => u.1 += 1,
                    None => used.push(((v & 15) as usize, 1)),
                }
            }
            used.sort_by(|a, b| luma(b.0).total_cmp(&luma(a.0)));
            let half = used.iter().map(|u| u.1).sum::<usize>() / 2;
            let mut seen = 0;
            let mut sum = [[0f32; 4]; 2];
            for &(v, n) in &used {
                let k = usize::from(seen >= half.max(1));
                seen += n;
                value[v] = 1 + k as u8;
                for c in 0..3 {
                    sum[k][c] += rgb[v][c] * n as f32;
                }
                sum[k][3] += n as f32;
            }
            let others: Vec<u8> = (0..16).filter(|&c| c != bg).collect();
            let pick = |a: [f32; 4]| {
                if a[3] == 0.0 { return others[0]; }
                others[near([a[0] / a[3], a[1] / a[3], a[2] / a[3]], &others)]
            };
            let (hi, lo) = (pick(sum[0]), pick(sum[1]));
            screen = hi << 4 | lo;
        }
        let full = |tile: usize, end: usize| TILES + (tile + frames.len() * (rows * cols) as usize) * 64 > end;
        if !classic && end < SPARE - AT && full(tile, end) {
            reu[SPARE..SPARE_END].fill(0);
            hole = (tile, end);
            tile = (SPARE - AT - TILES) / 64;
            end = SPARE_END - AT;
        } else if full(tile, end) && !full(hole.0, hole.1) {
            // et lille billede kan vaere i det, der blev til overs
            (tile, end) = hole;
        }
        let entry = AT + effect * 8;
        reu[entry..entry + 8].copy_from_slice(&[
            tile as u8, (tile >> 8) as u8, cols as u8, rows as u8, ox as i8 as u8, oy as i8 as u8, screen, frames.len() as u8,
        ]);
        for f in &frames {
            for r in 0..rows {
                for c in 0..cols {
                    let at = AT + TILES + tile * 64;
                    assert!(TILES + tile * 64 + 64 <= end, "for mange effektfelter");
                    tile += 1;
                    let Some(f) = f else { continue };
                    let pixel = |x: i32, y: i32| {
                        let (x, y) = (x - f.dx as i32, y - f.dy as i32);
                        if x < 0 || y < 0 || x >= f.image.w as i32 || y >= f.image.h as i32 {
                            return 0;
                        }
                        let v = f.image.px[y as usize * f.image.w + x as usize];
                        if v == CLEAR { 0 } else { value[(v & 15) as usize] }
                    };
                    for y in 0..21 {
                        for x in 0..12 {
                            let (px, py) = (ox + c * 24 + x * 2, oy + r * 21 + y);
                            let (a, b) = (pixel(px, py), pixel(px + 1, py));
                            let v = if a != 0 { a } else { b };
                            reu[at + (y * 3 + x / 4) as usize] |= v << (6 - x % 4 * 2);
                        }
                    }
                }
            }
        }
    }
    tile
}
