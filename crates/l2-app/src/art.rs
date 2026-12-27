//! The pictures shared by all screens, read from the user's copy of the game.

use crate::canvas::Palette;
use l2_data::{Result, gfx::{self, Image, LemmingAnim, SpriteBank}, program::Program, source::Source};
use std::sync::Arc;

/// Pointer pictures.
pub struct Pointers {
    pub hand: Image,
    pub thumb: Image,
    pub cross: Image,
    /// Over a lemming.
    pub square: Image,
    pub fan: Vec<Image>,
}

/// Everything from the program file and the lemmings' animations.
pub struct Art {
    pub prog: Arc<Program>,
    pub panel: SpriteBank,
    pub common: SpriteBank,
    pub menu: SpriteBank,
    pub main_screen: Image,
    pub menu_screen: Image,
    /// From `!`.
    pub font: Vec<Image>,
    /// From the space.
    pub panel_font: Vec<Image>,
    pub digits: Vec<Image>,
    pub lemmings: Vec<LemmingAnim>,
    pub walker: Vec<Image>,
    pub pointers: Pointers,
    /// Frames around the selected skill and the small buttons.
    pub skill_frame: [Image; 2],
    pub button_frame: [Image; 2],
    pub world: World,
}

pub struct World {
    pub screen: Image,
    pub palette: Palette,
    pub sprites: SpriteBank,
}

pub fn palette_at(d: &[u8], at: usize) -> Result<Palette> {
    let mut p = [0; 32];
    for (i, c) in p.iter_mut().enumerate() {
        *c = l2_data::be16(d, at + i * 2)?;
    }
    Ok(p)
}

impl Art {
    pub fn load(src: &dyn Source, prog: Arc<Program>) -> Result<Art> {
        let p = &*prog;
        let hw = |at, h| gfx::hw_sprite(p, at, h);
        let map = src.load("graphics/worldmap.dat")?;
        Ok(Art {
            panel: gfx::program_bank(p, gfx::BANK_PANEL)?,
            common: gfx::program_bank(p, gfx::BANK_COMMON)?,
            menu: gfx::program_bank(p, gfx::BANK_MENU)?,
            main_screen: gfx::program_screen(p, gfx::SCREEN_MAIN)?,
            menu_screen: gfx::program_screen(p, gfx::SCREEN_MENU)?,
            font: gfx::font_main(p)?,
            panel_font: gfx::font_panel(p)?,
            digits: gfx::digits(p)?,
            lemmings: gfx::lemmings(&src.load("alemms.comp")?)?,
            walker: gfx::walker(p)?,
            pointers: Pointers {
                hand: hw(0x510d0, 21)?,
                thumb: hw(0x5112c, 21)?,
                cross: hw(0x50940, 16)?,
                square: hw(0x50988, 16)?,
                fan: (0..16).map(|i| hw(0x5a048 + i * 0x48, 16)).collect::<Result<_>>()?,
            },
            skill_frame: [hw(0x50f20, 30)?, hw(0x50fa0, 30)?],
            button_frame: [hw(0x51020, 20)?, hw(0x51078, 20)?],
            world: World {
                screen: gfx::screen(&map, 64)?,
                palette: palette_at(&map, 0)?,
                sprites: SpriteBank::parse(&src.load("graphics/worldsprites.dat")?)?,
            },
            prog,
        })
    }

    pub fn advance(&self, c: u8) -> i32 {
        gfx::font_width(&self.prog, c) as i32
    }

    /// Name of a skill as the program writes it, padded to 14 characters.
    pub fn skill_name(&self, id: usize) -> &[u8] {
        self.prog.bytes((0x1bdd4 + id.min(51) * 14) as u32, 14).unwrap_or(b"")
    }

    pub fn palette(&self, at: usize) -> Palette {
        std::array::from_fn(|i| self.prog.u16((at + i * 2) as u32))
    }
}

/// Draws a frame of a bank with its offset.
pub fn draw(out: &mut Image, bank: &SpriteBank, anim: usize, frame: usize, x: i32, y: i32) {
    if let Some(f) = bank.frame(anim, frame) {
        out.blit(&f.image, x + f.dx as i32, y + f.dy as i32);
    }
}
