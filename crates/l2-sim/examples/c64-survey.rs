//! What each tribe's ten levels need of the C64 port: skills, shapes, entrances, object kinds.
//! `c64-survey FILE` instead writes what `c64/ovl.py` builds the overlays from: a line
//! "level tribe skills arts" for each level (121-124: the practice levels): skill ids (hex) and the kinds of object
//! links (decimal), comma separated, or "-".
use l2_data::{STYLES, level::Level, program::Program, source::find_folder, style::Style};
use l2_sim::{Assets, Sim, mem::LINKS};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

fn main() {
    let src = find_folder().expect("set L2_DATA to the game directory");
    let prog = Arc::new(Program::load(&src).unwrap());
    if let Some(file) = std::env::args().nth(1) {
        let lines: String = (0..124)
            .map(|n| {
                let l = Arc::new(Level::load(&prog, n).unwrap());
                let assets = Arc::new(Assets::load(&src, prog.clone(), l.style).unwrap());
                let s = Sim::new(assets, l.clone(), 60);
                let mut skills: Vec<u16> = l.skills.iter().zip(l.counts).filter(|(s, c)| **s != 0 && *c != 0).map(|(s, _)| *s).collect();
                // Oevebanerne: spilleren vaelger selv, saa alle evner skal med.
                if n >= 120 {
                    skills = (1..=50).collect();
                }
                skills.sort_unstable();
                skills.dedup();
                let links = (0..64).map(|i| LINKS + i * 6).filter(|&a| s.m.l(a) != 0);
                let arts: BTreeSet<u16> = links.map(|a| s.m.w(a + 4) as u16).collect();
                let skills: Vec<String> = skills.iter().map(|s| format!("{s:02x}")).collect();
                let arts: Vec<String> = arts.iter().map(u16::to_string).collect();
                let list = |v: Vec<String>| if v.is_empty() { "-".to_string() } else { v.join(",") };
                format!("{} {} {} {}\n", n + 1, STYLES[l.style], list(skills), list(arts))
            })
            .collect();
        std::fs::write(file, lines).unwrap();
        return;
    }
    let mut used: BTreeMap<u16, Vec<&str>> = BTreeMap::new();
    for t in 0..12 {
        let style = Style::load(&src, t).unwrap();
        let mut skills = BTreeMap::new();
        let (mut shapes, mut kinds) = (BTreeMap::new(), BTreeMap::new());
        let (mut entrances, mut rates) = (BTreeMap::new(), BTreeMap::new());
        for n in t * 10..t * 10 + 10 {
            let l = Level::load(&prog, n).unwrap();
            for (i, &s) in l.skills.iter().enumerate() {
                if s != 0 && l.counts[i] != 0 {
                    *skills.entry(s).or_insert(0) += 1;
                }
            }
            *shapes.entry((l.columns, l.rows)).or_insert(0) += 1;
            *rates.entry(l.release_rate).or_insert(0) += 1;
            let mut e = 0;
            for p in l.placements.iter().filter(|p| p.kind >= 0) {
                if let Some(o) = style.objects.get(p.kind as usize) {
                    *kinds.entry(o.kind).or_insert(0) += 1;
                    e += (o.kind == 2) as i32;
                }
            }
            *entrances.entry(e).or_insert(0) += 1;
        }
        for &s in skills.keys() {
            used.entry(s).or_default().push(STYLES[t]);
        }
        println!("{t} {}", STYLES[t]);
        println!("  skills {}", skills.iter().map(|(s, n)| format!("{s:#04x}:{n}")).collect::<Vec<_>>().join(" "));
        println!("  shapes {shapes:?} rates {rates:?} entrances {entrances:?} object kinds {kinds:?}");
    }
    println!("shared:");
    for (s, t) in used {
        println!("  {s:#04x} {} {}", t.len(), t.join(" "));
    }
}
