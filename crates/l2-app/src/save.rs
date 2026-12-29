//! Results of the campaign and where they are kept. The format is this engine's own.

use l2_sim::Medal;
use std::{collections::HashMap, fmt::Write};

pub const TRIBES: usize = 12;
pub const LEVELS: usize = 10;
/// Lemmings of a tribe at its first level.
pub const FULL: usize = 60;

const HEADER: &str = "l2-results 1";

#[derive(Clone, Debug, PartialEq)]
pub struct Results {
    /// Saved lemmings and medal; `(0, None)` while not finished.
    pub levels: [[(usize, Medal); LEVELS]; TRIBES],
    /// All levels are open with a full tribe; the four corners of the main menu.
    pub all_open: bool,
}

impl Default for Results {
    fn default() -> Results {
        Results { levels: [[(0, Medal::None); LEVELS]; TRIBES], all_open: false }
    }
}

impl Results {
    /// Lemmings a level starts with: those saved in the one before (`$19e0`).
    pub fn total(&self, tribe: usize, level: usize) -> usize {
        if level == 0 || self.all_open { FULL } else { self.levels[tribe][level - 1].0 }
    }

    /// `$1a16`.
    pub fn open(&self, tribe: usize, level: usize) -> bool {
        level == 0 || self.total(tribe, level) > 0
    }

    /// Levels finished without a gap.
    pub fn done(&self, tribe: usize) -> usize {
        self.levels[tribe].iter().take_while(|r| r.0 > 0).count()
    }

    /// The first unfinished level, or the first of all.
    pub fn next(&self, tribe: usize) -> usize {
        self.done(tribe) % LEVELS
    }

    /// Keeps a result unless an earlier one saved more (`$de4c`).
    pub fn store(&mut self, tribe: usize, level: usize, saved: usize, medal: Medal) {
        let old = &mut self.levels[tribe][level];
        if saved >= old.0 {
            *old = (saved, medal);
        }
    }

    pub fn to_text(&self) -> String {
        let mut out = format!("{HEADER}\n");
        for tribe in &self.levels {
            for (saved, medal) in tribe {
                let _ = write!(out, "{saved}/{} ", *medal as u8);
            }
            out.push('\n');
        }
        out
    }

    /// `None` when the text is not a complete, sensible set of results.
    pub fn from_text(s: &str) -> Option<Results> {
        let mut lines = s.lines();
        if lines.next()? != HEADER {
            return None;
        }
        let mut r = Results::default();
        for tribe in &mut r.levels {
            let mut words = lines.next()?.split_whitespace();
            for level in tribe {
                let (saved, medal) = words.next()?.split_once('/')?;
                let saved = saved.parse().ok().filter(|n| *n <= FULL)?;
                let medals = [Medal::None, Medal::Bronze, Medal::Silver, Medal::Gold];
                *level = (saved, *medals.get(medal.parse::<usize>().ok()?)?);
            }
        }
        Some(r)
    }
}

/// Named texts that outlast the program.
pub trait Store: Send + Sync {
    fn get(&self, name: &str) -> Option<String>;
    fn put(&mut self, name: &str, text: &str) -> Result<(), String>;
}

/// Lasts as long as the program: for tests, and where nothing can be kept.
#[derive(Default)]
pub struct Forgetful(HashMap<String, String>);

impl Store for Forgetful {
    fn get(&self, name: &str) -> Option<String> {
        self.0.get(name).cloned()
    }
    fn put(&mut self, name: &str, text: &str) -> Result<(), String> {
        self.0.insert(name.into(), text.into());
        Ok(())
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub struct Files(pub std::path::PathBuf);

#[cfg(not(target_arch = "wasm32"))]
impl Files {
    /// `L2_SAVES`, else the user's folder for program data.
    pub fn find() -> Option<Files> {
        let var = |n| std::env::var_os(n).map(std::path::PathBuf::from);
        let own = |p: std::path::PathBuf| p.join("lemmings2-bevy");
        var("L2_SAVES").or(var("APPDATA").map(own)).or(var("HOME").map(|h| own(h.join(".local/share")))).map(Files)
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Store for Files {
    fn get(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.0.join(name).with_extension("txt")).ok()
    }
    fn put(&mut self, name: &str, text: &str) -> Result<(), String> {
        let path = self.0.join(name).with_extension("txt");
        std::fs::create_dir_all(&self.0).and_then(|_| std::fs::write(&path, text)).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// A page's own memory in the browser, which keeps it between visits.
#[cfg(target_arch = "wasm32")]
pub struct Browser;

#[cfg(target_arch = "wasm32")]
impl Browser {
    /// `None` where the browser allows the page no memory.
    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }

    fn key(name: &str) -> String {
        format!("lemmings2-bevy/{name}")
    }
}

#[cfg(target_arch = "wasm32")]
impl Store for Browser {
    fn get(&self, name: &str) -> Option<String> {
        Browser::storage()?.get_item(&Browser::key(name)).ok()?
    }
    fn put(&mut self, name: &str, text: &str) -> Result<(), String> {
        let put = Browser::storage().and_then(|s| s.set_item(&Browser::key(name), text).ok());
        put.ok_or("the browser keeps nothing for this page".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn campaign_rules() {
        let mut r = Results::default();
        assert!(r.open(3, 0) && !r.open(3, 1));
        r.store(3, 0, 41, Medal::Silver);
        assert_eq!((r.total(3, 1), r.next(3), r.done(3)), (41, 1, 1));
        r.store(3, 0, 12, Medal::Bronze);
        assert_eq!(r.levels[3][0], (41, Medal::Silver));
        r.all_open = true;
        assert!(r.open(5, 9) && r.total(5, 9) == FULL);
    }

    #[test]
    fn text_round_trip() {
        let mut r = Results::default();
        r.store(0, 0, 60, Medal::Gold);
        r.store(11, 9, 1, Medal::Bronze);
        assert_eq!(Results::from_text(&r.to_text()), Some(r.clone()));
        assert_eq!(Results::from_text(""), None);
        assert_eq!(Results::from_text(&r.to_text().replace("60/3", "61/3")), None);
        assert_eq!(Results::from_text(&r.to_text().replace("60/3", "60/9")), None);
    }
}
