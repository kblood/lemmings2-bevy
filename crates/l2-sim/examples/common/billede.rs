//! Pc-billederne til c64/test/billede.py (gennem c64-paritet): med
//! BILLEDER="fra-til", "fra-til@lemming" eller "fra-til@x,y" (banens punkter)
//! skrives for hvert af de trin det, pc'en viser: hele billedet, det samme
//! uden effekter, og uden effekter og figurer. Uden mus foelger billedet
//! figuren, ellers den, der sidst fik en evne.
use super::{art::Art, level_view};
use l2_data::{program::Program, source::Source};
use l2_sim::Sim;
use std::{fmt::Write as _, io::Write as _, path::Path, sync::Arc};

pub struct Pictures {
    art: Art,
    from: usize,
    to: usize,
    follow: Option<usize>,
    fixed: Option<(i16, i16)>,
    camera: Option<(i16, i16)>,
    raw: std::io::BufWriter<std::fs::File>,
    list: String,
    out: std::path::PathBuf,
}

impl Pictures {
    pub fn new(src: &dyn Source, prog: &Arc<Program>, out: &Path) -> Option<Pictures> {
        let what = std::env::var("BILLEDER").ok()?;
        let (span, at) = what.split_once('@').map_or((&what[..], None), |(a, b)| (a, Some(b)));
        let (from, to) = span.split_once('-').expect("BILLEDER=fra-til");
        let point = at.and_then(|a| a.split_once(',')).map(|(x, y)| (x.parse().unwrap(), y.parse().unwrap()));
        Some(Pictures {
            art: Art::load(src, prog.clone()).unwrap(),
            from: from.parse().unwrap(),
            to: to.parse().unwrap(),
            follow: at.filter(|_| point.is_none()).map(|a| a.parse().unwrap()),
            fixed: point,
            camera: None,
            raw: std::io::BufWriter::new(std::fs::File::create(out.join("pc.pics")).unwrap()),
            list: String::new(),
            out: out.into(),
        })
    }

    pub fn wanted(&self, pass: usize) -> bool {
        (self.from..=self.to).contains(&pass)
    }

    /// Billedets sted i trinnet, naar musen ikke bestemmer det. Det staar
    /// stille, saa laenge figuren er et stykke fra kanten.
    pub fn view(&mut self, s: &Sim, last: Option<usize>) -> (i16, i16) {
        let camera = self.camera.get_or_insert(s.scroll);
        let target = match (self.fixed, self.follow.or(last)) {
            (Some(p), _) => Some(p),
            (_, Some(k)) => s.lems.get(k).filter(|l| !l.gone()).map(|l| (l.x, l.y)),
            _ => None,
        };
        if let Some((x, y)) = target {
            let (dx, dy) = (x - camera.0 - 16, y - camera.1 - 16);
            if !(80..240).contains(&dx) || !(56..120).contains(&dy) {
                let (lo, hi) = (s.level.min_scroll, s.level.max_scroll);
                let to = |v: i16, lo: i16, hi: i16| v.min(hi).max(lo) & !15;
                *camera = (to(x - 176, lo.0, hi.0), to(y - 96, lo.1, hi.1));
            }
        }
        *camera
    }

    pub fn take(&mut self, pass: usize, s: &Sim) {
        if !self.wanted(pass) {
            return;
        }
        let mut bare = s.clone();
        (bare.bobs.clear(), bare.dots.clear(), bare.paths.clear(), bare.drops.clear());
        for l in &mut bare.lems {
            if l.state == 0x18 && l.stat & l2_sim::lem::stat::HIDDEN != 0 {
                l.stat |= l2_sim::lem::stat::GONE;      // stumperne er en effekt
            }
        }
        let mut empty = bare.clone();
        (empty.lems.clear(), empty.leaving.clear());
        for v in [s, &bare, &empty] {
            self.raw.write_all(&level_view::view(&self.art, v).px).unwrap();
        }
        let (ox, oy) = (s.scroll.0 + 16, s.scroll.1 + 16);
        writeln!(self.list, "T {pass} {ox} {oy} {} {} {}", s.dots.len(), s.drops.len(), s.sprites.len()).unwrap();
        for b in s.bobs.iter().filter(|b| b.anim >= 0 && b.frame >= 0) {
            let Some(f) = self.art.common.frame(b.anim as usize, b.frame as usize) else { continue };
            writeln!(self.list, "B {} {} {} {} {} {}", b.anim, b.frame, b.x - ox + f.dx, b.y - oy + f.dy, f.image.w, f.image.h).unwrap();
        }
        for (i, p) in s.sprites.iter().enumerate() {
            writeln!(self.list, "S {i} {} {} {} {} {}", p.anim, p.frame, (p.bank == l2_sim::Bank::Common) as u8, p.x - ox, p.y - oy).unwrap();
        }
        for l in s.lems.iter().filter(|l| !l.gone()) {
            writeln!(self.list, "L {} {} {} {} {} {} {} {} {} {}", l.id, l.state, l.frame, l.dir, l.x - ox, l.y - oy, l.stat, l.abil, l.hot_x, l.hot_y).unwrap();
        }
    }
}

impl Drop for Pictures {
    fn drop(&mut self) {
        std::fs::write(self.out.join("pc.list"), &self.list).unwrap();
        self.raw.flush().unwrap();
    }
}
