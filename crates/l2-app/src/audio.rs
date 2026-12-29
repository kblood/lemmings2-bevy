//! Mixes the music and one sound effect, as the program shares out the four channels: effects have a
//! single one, so a new effect ends the last.

use crate::front::{Cue, Tune};
use l2_data::{Result, STYLES, mmd::{Module, Player}, program::Program, sfx::{self, Effect}, source::Source};
use std::{collections::{HashMap, VecDeque}, sync::{Arc, Mutex, MutexGuard}};

pub const RATE: u32 = 44_100;
/// Two of Paula's channels at full volume just reach full scale, as in the music.
const EFFECT: f32 = 63.0 / 64.0 / 2.0;

#[derive(Default)]
pub struct Mixer {
    music: Option<Player>,
    effect: Option<(Arc<Effect>, f64)>,
    /// Sound of the intro, which is made picture by picture.
    film: VecDeque<[f32; 2]>,
    /// Enough of it is there to begin.
    rolling: bool,
}

/// What waits before the intro's sound begins, and the most that may wait: 1/12 and 1/4 s.
const FILM_START: usize = RATE as usize / 12;
const FILM_MOST: usize = RATE as usize / 4;

impl Mixer {
    pub fn play(&mut self, e: Arc<Effect>) {
        self.effect = Some((e, 0.0));
    }

    /// Starts a tune from its beginning, or silence.
    pub fn music(&mut self, m: Option<Arc<Module>>) {
        self.music = m.map(|m| Player::new(m, RATE));
    }

    /// More of the intro's sound.
    pub fn film(&mut self, more: &[[f32; 2]]) {
        self.film.extend(more);
        if self.film.len() > FILM_MOST {
            // Nobody listens yet, or the picture was held up: stay close to it.
            self.film.drain(..self.film.len() - FILM_START);
        }
        self.rolling |= self.film.len() >= FILM_START;
    }

    /// The intro is over; what waits is not played.
    pub fn film_end(&mut self) {
        self.film.clear();
        self.rolling = false;
    }

    pub fn next_frame(&mut self) -> [f32; 2] {
        let mut out = self.music.as_mut().map_or([0.0; 2], Player::next_frame);
        if self.rolling {
            match self.film.pop_front() {
                Some(v) => out = [out[0] + v[0], out[1] + v[1]],
                None => self.rolling = false,
            }
        }
        if let Some((e, at)) = &mut self.effect {
            match e.samples.get(*at as usize) {
                Some(&v) => {
                    out.iter_mut().for_each(|o| *o += v as f32 / 128.0 * EFFECT);
                    *at += e.rate as f64 / RATE as f64;
                }
                None => self.effect = None,
            }
        }
        out.map(|v| v.clamp(-1.0, 1.0))
    }
}

/// Loads what the game asks to hear and hands it to the mixer.
pub struct Sounds {
    src: Arc<dyn Source>,
    effects: Vec<Arc<Effect>>,
    tunes: HashMap<String, Arc<Module>>,
    pub mixer: Arc<Mutex<Mixer>>,
}

impl Sounds {
    pub fn load(src: Arc<dyn Source>, prog: &Program) -> Result<Sounds> {
        let effects = sfx::load(&*src, prog)?.into_iter().map(Arc::new).collect();
        Ok(Sounds { src, effects, tunes: HashMap::new(), mixer: Default::default() })
    }

    pub fn cue(&mut self, c: Cue) -> Result<()> {
        match c {
            Cue::Effect(n) => {
                if let Some(e) = usize::try_from(n).ok().and_then(|n| self.effects.get(n)) {
                    lock(&self.mixer).play(e.clone());
                }
            }
            Cue::Music(t) => {
                let m = t.map(|t| self.tune(t)).transpose();
                // A tune that cannot be read is silence, not the tune before it.
                lock(&self.mixer).music(m.as_ref().ok().cloned().flatten());
                m?;
            }
        }
        Ok(())
    }

    fn tune(&mut self, t: Tune) -> Result<Arc<Module>> {
        let file = match t {
            Tune::Main => "Maintune".into(),
            Tune::End => "endtune".into(),
            Tune::Tribe(n) => format!("{}/tune", STYLES[n % STYLES.len()]),
        };
        if let Some(m) = self.tunes.get(&file) {
            return Ok(m.clone());
        }
        let m = Arc::new(Module::parse(&self.src.load(&file)?)?);
        self.tunes.insert(file, m.clone());
        Ok(m)
    }
}

pub fn lock(m: &Mutex<Mixer>) -> MutexGuard<'_, Mixer> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Endless interleaved stereo samples of a mixer that others keep controlling.
pub struct Stream {
    mixer: Arc<Mutex<Mixer>>,
    ready: std::vec::IntoIter<f32>,
}

impl Stream {
    pub fn new(mixer: Arc<Mutex<Mixer>>) -> Stream {
        Stream { mixer, ready: Vec::new().into_iter() }
    }
}

impl Iterator for Stream {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.ready.len() == 0 {
            // Little enough at a time that effects start without a delay one could hear.
            let mut m = lock(&self.mixer);
            self.ready = (0..128).flat_map(|_| m.next_frame()).collect::<Vec<_>>().into_iter();
        }
        self.ready.next()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_intro_waits_for_enough_sound_and_never_falls_far_behind() {
        let mut m = Mixer::default();
        m.film(&[[0.5; 2]; 882]);
        assert_eq!(m.next_frame(), [0.0; 2]);
        for _ in 0..30 {
            m.film(&[[0.5; 2]; 882]);
        }
        assert!(m.film.len() <= FILM_MOST);
        assert_eq!(m.next_frame(), [0.5; 2]);
        m.film_end();
        assert_eq!(m.next_frame(), [0.0; 2]);
    }

    #[test]
    fn a_new_effect_ends_the_last() {
        let e = |v| Arc::new(Effect { rate: RATE, samples: vec![v; 4] });
        let mut m = Mixer::default();
        m.play(e(64));
        assert!(m.next_frame()[0] > 0.0);
        m.play(e(-64));
        for _ in 0..4 {
            assert!(m.next_frame()[1] < 0.0);
        }
        assert_eq!(m.next_frame(), [0.0; 2]);
    }
}
