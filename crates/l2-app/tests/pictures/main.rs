//! What is drawn, compared with hashes of what the original program draws. `scenes.json` comes from
//! `node tools/oracle_pictures.mjs hashes`. Needs the game's files and fails without them.
//!
//! To see a difference, write the original's pictures with `oracle_pictures.mjs raw` and compare them
//! with the example `anim_proof`.

mod replay;

use replay::{Hash, Studio, int, list};
use serde_json::Value;
use std::sync::{Mutex, atomic::{AtomicUsize, Ordering}};

fn in_parallel(all: &[Value], check: impl Fn(&Value) -> Option<String> + Sync) -> Vec<String> {
    let (next, wrong) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    let threads = std::thread::available_parallelism().map_or(4, |n| (n.get() / 2).max(1));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while let Some(v) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Some(w) = check(v) {
                        wrong.lock().unwrap().push(w);
                    }
                }
            });
        }
    });
    let mut wrong = wrong.into_inner().unwrap();
    wrong.sort();
    wrong
}

/// Every state in both directions, with all frames of its animation.
#[test]
fn every_state_faces_the_right_way() {
    let studio = Studio::new();
    let poses = list(&studio.plan["poses"]);
    // Skills that the lemming performs; the numbers of the others lead to other states.
    for k in 1..=51 {
        for dir in [1, -1] {
            let state = if k == 6 { 0x60 } else { k };
            assert!(poses.iter().any(|p| int(&p["state"]) == state && int(&p["dir"]) == dir), "skill {k} {dir} is not tested");
        }
    }
    let wrong = in_parallel(poses, |p| {
        let mut h = Hash::START;
        let state = studio.pose(p, |_, i| h.add(&i.px));
        let name = format!("state {:02x} facing {}", int(&p["state"]), if int(&p["dir"]) < 0 { "left" } else { "right" });
        let want = (int(&p["gone"]) == 0).then(|| int(&p["entered"]) as i16);
        if state != want {
            return Some(format!("{name}: becomes {state:x?}, not {want:x?}"));
        }
        (state.is_some() && p["hash"] != h.text().as_str()).then_some(name)
    });
    assert!(wrong.is_empty(), "{} of {} drawn differently:\n{}", wrong.len(), poses.len(), wrong.join("\n"));
}

/// Every skill given to a lemming, both ways: the lemmings, what they throw and what they leave.
#[test]
fn skills_look_like_the_original() {
    let studio = Studio::new();
    let scenes = list(&studio.plan["scenes"]);
    let window = int(&studio.plan["window"]) as usize;
    let wrong = in_parallel(scenes, |s| {
        let mut have = Vec::new();
        studio.scene(s, |pass, _, i| {
            have.resize_with(have.len().max(pass.div_ceil(window)), || Hash::START);
            have.last_mut().unwrap().add(&i.px);
        });
        let have: String = have.iter().map(Hash::text).collect();
        let want = s["hash"].as_str().unwrap();
        let name = s["name"].as_str().unwrap();
        if have.len() != want.len() {
            return Some(format!("{name}: ends after another number of passes"));
        }
        let bad: Vec<_> = (0..want.len() / 4).filter(|i| have[i * 4..][..4] != want[i * 4..][..4]).collect();
        let first = bad.first()? * window + 1;
        Some(format!("{name}: {} of {} parts, the first in passes {first}-{}", bad.len(), want.len() / 4, first + window - 1))
    });
    assert!(wrong.is_empty(), "{} of {} drawn differently:\n{}", wrong.len(), scenes.len(), wrong.join("\n"));
}
