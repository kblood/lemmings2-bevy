//! What each tribe's ten levels need of the C64 port: skills, shapes, entrances, object kinds.
use l2_data::{level::Level, program::Program, source::find_folder, style::Style, STYLES};
use std::{collections::BTreeMap, sync::Arc};

fn main() {
    let src = find_folder().expect("set L2_DATA to the game directory");
    let prog = Arc::new(Program::load(&src).unwrap());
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
