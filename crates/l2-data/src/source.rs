//! Where the files come from: a folder, or a set of buffers (a web page that fetched them, or tests).

#[cfg(feature = "std")]
use crate::{Error, Result, err, rnc};
#[cfg(not(feature = "std"))]
use crate::{Error, Result, rnc};
#[cfg(feature = "std")]
use std::{collections::HashMap, path::PathBuf};
#[cfg(not(feature = "std"))]
use alloc::{collections::BTreeMap, string::String};
use crate::prelude::*;

pub trait Source: Send + Sync {
    /// Raw bytes of a file, `name` relative to the game folder with `/` separators.
    fn read(&self, name: &str) -> Result<Vec<u8>>;

    /// The same, unpacked when it is RNC-packed.
    fn load(&self, name: &str) -> Result<Vec<u8>> {
        rnc::maybe_unpack(&self.read(name)?).map_err(|e| Error(format!("{name}: {e}")))
    }
}

#[cfg(feature = "std")]
pub struct Folder(pub PathBuf);

#[cfg(feature = "std")]
impl Source for Folder {
    fn read(&self, name: &str) -> Result<Vec<u8>> {
        // Walk part by part and ignore case, because the Amiga did.
        let mut path = self.0.clone();
        for part in name.split('/') {
            if part.is_empty() || part.starts_with('.') || part.contains(['\\', ':']) {
                return err(format!("odd file name {name:?}"));
            }
            let direct = path.join(part);
            path = if direct.exists() {
                direct
            } else {
                std::fs::read_dir(&path)
                    .ok()
                    .and_then(|d| d.flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(part)))
                    .map(|e| e.path())
                    .ok_or_else(|| Error(format!("{name} not found in {}", self.0.display())))?
            };
        }
        std::fs::read(&path).map_err(|e| Error(format!("{}: {e}", path.display())))
    }
}

#[derive(Default)]
#[cfg(feature = "std")]
pub struct Memory(pub HashMap<String, Vec<u8>>);
#[cfg(not(feature = "std"))]
#[derive(Default)]
pub struct Memory(pub BTreeMap<String, Vec<u8>>);

impl Source for Memory {
    fn read(&self, name: &str) -> Result<Vec<u8>> {
        self.0.get(&name.to_ascii_lowercase()).cloned().ok_or_else(|| Error(format!("{name} not loaded")))
    }
}

/// Every file the engine reads, for sources that must fetch them in advance.
pub fn file_list() -> Vec<String> {
    let mut v: Vec<String> = [
        "Lemmings2", "alemms.comp", "Maintune", "endtune", "l2extendedfx2", "soundfx/l2basicfx", "soundfx/L2ExtendedFX",
        "graphics/worldmap.dat", "graphics/worldsprites.dat", "graphics/TalBack.dat", "graphics/talisman.dat",
    ]
    .map(String::from)
    .to_vec();
    for s in crate::STYLES {
        v.extend(["astyle.dat", "tribe.dat", "tune"].map(|f| format!("{s}/{f}")));
    }
    v
}

/// What only the scenes before and after the game read. The game goes on without them.
pub fn scene_list() -> Vec<String> {
    let data = [
        "ArkCloud", "CloudMasks", "CloudPicAnim", "CloudVBR", "HOVEL", "Hovelbobs", "Lightningbobs", "NIGHTVIL_LT", "NIGHTVIL_RT",
        "STARANIM", "TwoAnim", "VillageCloud", "dayvillage", "dayvillageBCD", "dayvillagebobs", "fires", "font", "hovelBCD",
        "lems+bee+catbobs", "scene5BCD", "scene6BCD", "scene9BCD", "set1-9", "set2", "set2-6", "set2-9", "set3-5", "set4", "set5",
        "set6", "set8", "talisman_parts", "titlebobs",
    ];
    ["l2intro", "psygnosis", "endseq.dat"].map(String::from).into_iter().chain(data.iter().map(|f| format!("Data/{f}"))).collect()
}

#[cfg(feature = "std")]
/// The folder of the user's copy: `L2_DATA`, else the places this project uses. Tests skip without it.
#[cfg(feature = "std")]
pub fn find_folder() -> Option<Folder> {
    let candidates = std::env::var("L2_DATA").into_iter().map(PathBuf::from).chain(
        ["local-data/game", "../local-data/game", "D:/Games/Emulator/Amiga/Non-ADF/HD/Lemmings2"].map(PathBuf::from),
    );
    candidates.into_iter().find(|p| p.join("alemms.comp").is_file()).map(Folder)
}
