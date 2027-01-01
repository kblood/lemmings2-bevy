//! Lists the solutions in `demo/` for the program, so that a new or changed file there is all it takes.

use std::{env, fmt::Write, fs, path::Path};

fn main() {
    let folder = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../demo");
    let mut list = String::from("[\n");
    for level in 1..=120 {
        let file = folder.join(format!("{level}.plan"));
        if file.is_file() {
            let _ = writeln!(list, "Some(include_str!({:?})),", file.canonicalize().unwrap());
        } else {
            list.push_str("None,\n");
        }
    }
    list.push(']');
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("plans.rs"), list).unwrap();
    // With its contents: also when a file comes or goes.
    println!("cargo::rerun-if-changed={}", folder.display());
    println!("cargo::rerun-if-changed=build.rs");
}
