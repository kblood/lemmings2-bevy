//! Banernes farver paa C64, valgt i haanden pr. stamme (bane / 10).
//!
//! Naermeste C64-farve gør mørke nuancer til sort (Shadow) og mørkeblå bunde til
//! blå eller grå, saa terrænet forsvinder i dem. Her siges det for hver af
//! stammens 16 farver, hvad den bliver: bunden bliver sort, og terrænets
//! skygger, flader og kanter faar hver sin lyshed. Stammer uden tabel (Classic,
//! Beach, Circus, Medieval) regnes om som foer; dér gik det godt.

/// Banens farver: pc-farve nr. -> C64-farve. Nr. 0 er baggrunden.
pub struct Look {
    /// Stammens farver (pc, RGB 4:4:4) med den C64-farve, de bliver til.
    pub map: &'static [(u16, u8)],
    /// Lemmingernes farver: dragt, haar og hud (pc'ens farve 1-3).
    pub lemming: [u8; 3],
}

const BLACK: u8 = 0;
const WHITE: u8 = 1;
const RED: u8 = 2;
const CYAN: u8 = 3;
const PURPLE: u8 = 4;
const GREEN: u8 = 5;
const BLUE: u8 = 6;
const YELLOW: u8 = 7;
const ORANGE: u8 = 8;
const BROWN: u8 = 9;
const PINK: u8 = 10;
const DARK: u8 = 11;
const GREY: u8 = 12;
const LIGHT_GREEN: u8 = 13;
const LIGHT_BLUE: u8 = 14;
const LIGHT_GREY: u8 = 15;

/// Dragten er lyseblaa overalt: moerkeblaa forsvinder paa sort, og graa og
/// lilla dragter ligner ikke lemminger.
const LEMMING: [u8; 3] = [LIGHT_BLUE, GREEN, WHITE];

pub fn look(tribe: usize) -> Option<Look> {
    let (map, lemming): (&[(u16, u8)], _) = match tribe {
        // Cavelem: sten og blade lysnet et trin.
        2 => (&[
            (0x000, BLACK), (0x02c, BLUE), (0x284, GREEN), (0xdfc, WHITE), (0xaac, LIGHT_GREY), (0x689, GREY),
            (0x156, DARK), (0x032, DARK), (0xa20, RED), (0x368, GREY), (0xa63, ORANGE), (0x725, RED),
            (0x011, DARK), (0x054, GREEN), (0x301, BROWN), (0x513, RED),
        ], LEMMING),
        // Egyptian: som foer, men sort bund.
        4 => (&[
            (0x023, BLACK), (0x068, BLUE), (0x070, GREEN), (0xccc, LIGHT_GREY), (0xec3, YELLOW), (0xca1, YELLOW),
            (0xb81, ORANGE), (0x961, ORANGE), (0xc36, RED), (0xa25, RED), (0x803, RED), (0x050, GREEN),
            (0x046, BLUE), (0x08a, LIGHT_BLUE), (0x191, GREEN), (0x444, DARK),
        ], LEMMING),
        // Highland: sort bund i stedet for moerkegraa.
        5 => (&[
            (0x223, BLACK), (0x00c, BLUE), (0xf60, ORANGE), (0xfff, WHITE), (0xcf9, LIGHT_GREEN), (0xea0, ORANGE),
            (0xe30, PINK), (0x720, RED), (0x08f, LIGHT_BLUE), (0x555, DARK), (0xaaa, LIGHT_GREY), (0x221, DARK),
            (0x8c5, LIGHT_GREEN), (0x683, GREEN), (0x351, GREEN), (0x131, DARK),
        ], LEMMING),
        // Outdoor: sort bund; groent og brunt stod taet paa den graa.
        7 => (&[
            (0x135, BLACK), (0x329, BLUE), (0x190, LIGHT_GREEN), (0xba8, LIGHT_GREY), (0xba3, YELLOW), (0xb82, ORANGE),
            (0x862, ORANGE), (0x650, BROWN), (0x441, BROWN), (0x331, BROWN), (0x873, ORANGE), (0x220, DARK),
            (0x170, GREEN), (0x151, GREEN), (0x36a, BLUE), (0x24b, BLUE),
        ], LEMMING),
        // Polar: sort bund, saa sneen har tre lyse trin og blaa skygger.
        8 => (&[
            (0x005, BLACK), (0x14a, BLUE), (0x79d, LIGHT_BLUE), (0xdff, WHITE), (0xbde, LIGHT_GREY), (0xabe, LIGHT_GREY),
            (0x48c, LIGHT_BLUE), (0x569, GREY), (0xfb0, ORANGE), (0x546, DARK), (0x235, BLUE), (0x224, BLUE),
            (0x624, BROWN), (0x066, GREEN), (0x824, RED), (0x000, BLACK),
        ], [LIGHT_BLUE, GREEN, PINK]),
        // Shadow: natten bliver sort; murene blaa og graa med lyse kanter.
        9 => (&[
            (0x036, BLACK), (0x004, DARK), (0x225, DARK), (0xd61, ORANGE), (0xff8, YELLOW), (0xfd0, YELLOW),
            (0xea0, ORANGE), (0x554, DARK), (0x800, RED), (0x411, BROWN), (0x003, BLUE), (0x35a, LIGHT_BLUE),
            (0x238, GREY), (0x118, DARK), (0x015, BLUE), (0x000, DARK),
        ], [LIGHT_BLUE, CYAN, PINK]),
        // Space: skrog og dragere lysnet et trin.
        10 => (&[
            (0x012, BLACK), (0x32a, BLUE), (0x080, GREEN), (0xbbc, LIGHT_GREY), (0xede, WHITE), (0xca2, YELLOW),
            (0xb62, ORANGE), (0x631, BROWN), (0xc00, RED), (0x909, PURPLE), (0x000, BLACK), (0x445, GREY),
            (0x222, DARK), (0x99b, LIGHT_GREY), (0xb4b, PURPLE), (0x66a, LIGHT_BLUE),
        ], LEMMING),
        // Sports: graesset har skygge, flade og lys.
        11 => (&[
            (0x40b, BLUE), (0x16e, LIGHT_BLUE), (0x072, DARK), (0xccc, LIGHT_GREY), (0xfff, WHITE), (0xf11, RED),
            (0xd11, RED), (0x921, BROWN), (0xe83, ORANGE), (0xb63, ORANGE), (0x117, BLACK), (0xf43, PINK),
            (0x1b2, LIGHT_GREEN), (0x222, BLACK), (0x092, GREEN), (0x999, GREY),
        ], [LIGHT_BLUE, YELLOW, WHITE]),
        _ => return None,
    };
    Some(Look { map, lemming })
}

impl Look {
    /// C64-farven for stammens farve nr. 0-15.
    pub fn colour(&self, pc: u16) -> u8 {
        self.map.iter().find(|m| m.0 == pc).map(|m| m.1).expect("farven mangler i c64_farver.rs")
    }
}
