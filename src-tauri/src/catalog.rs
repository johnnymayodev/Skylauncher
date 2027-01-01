//! Built-in catalog of the figures of Skylanders: Spyro's Adventure and the traps of Trap
//! Team, and creating new `.sky` files for them.

use std::{
    collections::hash_map::RandomState,
    hash::{BuildHasher, Hasher},
    sync::atomic::{AtomicU64, Ordering},
};

use serde::Serialize;

use crate::{
    models::{Element, picture_name},
    portal::{BLOCK_SIZE, CHARACTER_AT, FIGURE_SIZE, VERSION_AT},
};

/// Sector 0's fixed MIFARE key A on Skylanders figures.
const SECTOR_0_KEY_A: [u8; 6] = [0x4B, 0x0B, 0x20, 0x10, 0x7C, 0xCB];
const SECTOR_0_ACCESS: [u8; 4] = [0x0F, 0x0F, 0x0F, 0x69];
const DATA_SECTOR_ACCESS: [u8; 4] = [0x7F, 0x0F, 0x08, 0x69];
/// SAK and ATQA bytes in block 0, after the UID and BCC.
const CARD_HEADER: [u8; 3] = [0x81, 0x01, 0x0F];

/// A Skylander that users can add to their collection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub character: u16,
    pub version: u16,
    pub name: &'static str,
    pub element: Element,
}

/// What the frontend needs to show each catalog entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogFigure {
    pub character: u16,
    pub name: &'static str,
    pub element: Element,
    pub model: String,
}

/// The 32 characters of Spyro's Adventure, Dark Spyro, and the four Legendary versions.
pub const SPYROS_ADVENTURE: &[Entry] = &[
    Entry {
        character: 0,
        version: 0,
        name: "Whirlwind",
        element: Element::Air,
    },
    Entry {
        character: 1,
        version: 0,
        name: "Sonic Boom",
        element: Element::Air,
    },
    Entry {
        character: 2,
        version: 0,
        name: "Warnado",
        element: Element::Air,
    },
    Entry {
        character: 3,
        version: 0,
        name: "Lightning Rod",
        element: Element::Air,
    },
    Entry {
        character: 4,
        version: 0,
        name: "Bash",
        element: Element::Earth,
    },
    Entry {
        character: 5,
        version: 0,
        name: "Terrafin",
        element: Element::Earth,
    },
    Entry {
        character: 6,
        version: 0,
        name: "Dino-Rang",
        element: Element::Earth,
    },
    Entry {
        character: 7,
        version: 0,
        name: "Prism Break",
        element: Element::Earth,
    },
    Entry {
        character: 8,
        version: 0,
        name: "Sunburn",
        element: Element::Fire,
    },
    Entry {
        character: 9,
        version: 0,
        name: "Eruptor",
        element: Element::Fire,
    },
    Entry {
        character: 10,
        version: 0,
        name: "Ignitor",
        element: Element::Fire,
    },
    Entry {
        character: 11,
        version: 0,
        name: "Flameslinger",
        element: Element::Fire,
    },
    Entry {
        character: 12,
        version: 0,
        name: "Zap",
        element: Element::Water,
    },
    Entry {
        character: 13,
        version: 0,
        name: "Wham-Shell",
        element: Element::Water,
    },
    Entry {
        character: 14,
        version: 0,
        name: "Gill Grunt",
        element: Element::Water,
    },
    Entry {
        character: 15,
        version: 0,
        name: "Slam Bam",
        element: Element::Water,
    },
    Entry {
        character: 16,
        version: 0,
        name: "Spyro",
        element: Element::Magic,
    },
    Entry {
        character: 17,
        version: 0,
        name: "Voodood",
        element: Element::Magic,
    },
    Entry {
        character: 18,
        version: 0,
        name: "Double Trouble",
        element: Element::Magic,
    },
    Entry {
        character: 19,
        version: 0,
        name: "Trigger Happy",
        element: Element::Tech,
    },
    Entry {
        character: 20,
        version: 0,
        name: "Drobot",
        element: Element::Tech,
    },
    Entry {
        character: 21,
        version: 0,
        name: "Drill Sergeant",
        element: Element::Tech,
    },
    Entry {
        character: 22,
        version: 0,
        name: "Boomer",
        element: Element::Tech,
    },
    Entry {
        character: 23,
        version: 0,
        name: "Wrecking Ball",
        element: Element::Magic,
    },
    Entry {
        character: 24,
        version: 0,
        name: "Camo",
        element: Element::Life,
    },
    Entry {
        character: 25,
        version: 0,
        name: "Zook",
        element: Element::Life,
    },
    Entry {
        character: 26,
        version: 0,
        name: "Stealth Elf",
        element: Element::Life,
    },
    Entry {
        character: 27,
        version: 0,
        name: "Stump Smash",
        element: Element::Life,
    },
    Entry {
        character: 28,
        version: 0,
        name: "Dark Spyro",
        element: Element::Magic,
    },
    Entry {
        character: 29,
        version: 0,
        name: "Hex",
        element: Element::Undead,
    },
    Entry {
        character: 30,
        version: 0,
        name: "Chop Chop",
        element: Element::Undead,
    },
    Entry {
        character: 31,
        version: 0,
        name: "Ghost Roaster",
        element: Element::Undead,
    },
    Entry {
        character: 32,
        version: 0,
        name: "Cynder",
        element: Element::Undead,
    },
    Entry {
        character: 404,
        version: 0,
        name: "Legendary Bash",
        element: Element::Earth,
    },
    Entry {
        character: 416,
        version: 0,
        name: "Legendary Spyro",
        element: Element::Magic,
    },
    Entry {
        character: 419,
        version: 0,
        name: "Legendary Trigger Happy",
        element: Element::Tech,
    },
    Entry {
        character: 430,
        version: 0,
        name: "Legendary Chop Chop",
        element: Element::Undead,
    },
];

/// The traps of Trap Team, which go into the slot of its portal.
pub const TRAPS: &[Entry] = &[
    trap(210, 0x3002, "Magic Log Holder Trap", Element::Magic),
    trap(210, 0x3008, "Magic Skull Trap", Element::Magic),
    trap(210, 0x300B, "Magic Axe Trap", Element::Magic),
    trap(210, 0x300E, "Magic Hourglass Trap", Element::Magic),
    trap(210, 0x3012, "Magic Totem Trap", Element::Magic),
    trap(210, 0x3015, "Magic Rocket Trap", Element::Magic),
    trap(211, 0x3001, "Water Tiki Trap", Element::Water),
    trap(211, 0x3002, "Water Log Holder Trap", Element::Water),
    trap(211, 0x3006, "Water Jughead Trap", Element::Water),
    trap(211, 0x3007, "Water Angel Trap", Element::Water),
    trap(211, 0x300B, "Water Axe Trap", Element::Water),
    trap(211, 0x3016, "Water Flying Helmet Trap", Element::Water),
    trap(211, 0x3406, "Legendary Water Jughead Trap", Element::Water),
    trap(212, 0x3003, "Air Toucan Trap", Element::Air),
    trap(212, 0x3006, "Air Jughead Trap", Element::Air),
    trap(212, 0x300E, "Air Hourglass Trap", Element::Air),
    trap(212, 0x3010, "Air Snake Trap", Element::Air),
    trap(212, 0x3011, "Air Screamer Trap", Element::Air),
    trap(212, 0x3018, "Air Sword Trap", Element::Air),
    trap(213, 0x3004, "Undead Orb Trap", Element::Undead),
    trap(213, 0x3008, "Undead Skull Trap", Element::Undead),
    trap(213, 0x300B, "Undead Axe Trap", Element::Undead),
    trap(213, 0x300C, "Undead Hand Trap", Element::Undead),
    trap(213, 0x3010, "Undead Snake Trap", Element::Undead),
    trap(213, 0x3017, "Undead Captain's Hat Trap", Element::Undead),
    trap(213, 0x3404, "Legendary Undead Orb Trap", Element::Undead),
    trap(213, 0x3408, "Legendary Undead Skull Trap", Element::Undead),
    trap(214, 0x3001, "Tech Tiki Trap", Element::Tech),
    trap(214, 0x3007, "Tech Angel Trap", Element::Tech),
    trap(214, 0x3009, "Tech Scepter Trap", Element::Tech),
    trap(214, 0x300C, "Tech Hand Trap", Element::Tech),
    trap(214, 0x3016, "Tech Flying Helmet Trap", Element::Tech),
    trap(214, 0x301A, "Tech Handstand Trap", Element::Tech),
    trap(215, 0x3005, "Fire Torch Trap", Element::Fire),
    trap(215, 0x3009, "Fire Scepter Trap", Element::Fire),
    trap(215, 0x3011, "Fire Screamer Trap", Element::Fire),
    trap(215, 0x3012, "Fire Totem Trap", Element::Fire),
    trap(215, 0x3017, "Fire Captain's Hat Trap", Element::Fire),
    trap(215, 0x301B, "Fire Yawn Trap", Element::Fire),
    trap(216, 0x3003, "Earth Toucan Trap", Element::Earth),
    trap(216, 0x3004, "Earth Orb Trap", Element::Earth),
    trap(216, 0x300A, "Earth Hammer Trap", Element::Earth),
    trap(216, 0x300E, "Earth Hourglass Trap", Element::Earth),
    trap(216, 0x3012, "Earth Totem Trap", Element::Earth),
    trap(216, 0x301A, "Earth Handstand Trap", Element::Earth),
    trap(217, 0x3003, "Life Toucan Trap", Element::Life),
    trap(217, 0x3005, "Life Torch Trap", Element::Life),
    trap(217, 0x300A, "Life Hammer Trap", Element::Life),
    trap(217, 0x3010, "Life Snake Trap", Element::Life),
    trap(217, 0x3018, "Life Sword Trap", Element::Life),
    trap(217, 0x301B, "Life Yawn Trap", Element::Life),
    trap(218, 0x3014, "Dark Spider Trap", Element::Dark),
    trap(218, 0x3018, "Dark Sword Trap", Element::Dark),
    trap(218, 0x301A, "Dark Handstand Trap", Element::Dark),
    trap(219, 0x300F, "Light Owl Trap", Element::Light),
    trap(219, 0x3015, "Light Rocket Trap", Element::Light),
    trap(219, 0x301B, "Light Yawn Trap", Element::Light),
    trap(220, 0x301E, "Kaos Trap", Element::Kaos),
    trap(220, 0x351F, "Ultimate Kaos Trap", Element::Kaos),
];

const fn trap(character: u16, version: u16, name: &'static str, element: Element) -> Entry {
    Entry {
        character,
        version,
        name,
        element,
    }
}

/// The figures come first, and then the traps.
pub fn all() -> Vec<CatalogFigure> {
    let sorted = |entries: &'static [Entry]| {
        let mut figures: Vec<_> = entries
            .iter()
            .map(|entry| CatalogFigure {
                character: entry.character,
                name: entry.name,
                element: entry.element,
                model: picture_name(entry.character, entry.version),
            })
            .collect();
        figures.sort_by_cached_key(|figure| figure.name.to_lowercase());
        figures
    };
    [sorted(SPYROS_ADVENTURE), sorted(TRAPS)].concat()
}

/// By the name of its picture, because several traps are the same character.
pub fn find(model: &str) -> Option<Entry> {
    SPYROS_ADVENTURE
        .iter()
        .chain(TRAPS)
        .copied()
        .find(|entry| picture_name(entry.character, entry.version) == model)
}

/// Builds a fresh, unplayed `.sky` figure with a random UID.
pub fn new_figure(entry: Entry) -> [u8; FIGURE_SIZE] {
    build_figure(entry.character, entry.version, random_uid())
}

/// Builds a fresh, unplayed 1024-byte MIFARE Classic 1K `.sky` figure with valid header
/// checksum and per-sector keys.
pub fn build_figure(character: u16, version: u16, uid: [u8; 4]) -> [u8; FIGURE_SIZE] {
    let mut data = [0u8; FIGURE_SIZE];

    // Block 0: UID, BCC (XOR of UID bytes), SAK and ATQA.
    data[..4].copy_from_slice(&uid);
    data[4] = uid[0] ^ uid[1] ^ uid[2] ^ uid[3];
    data[5..8].copy_from_slice(&CARD_HEADER);

    // Block 1: character ID, version ID, and Type 0 CRC-16 over the first 30 bytes.
    data[CHARACTER_AT..CHARACTER_AT + 2].copy_from_slice(&character.to_le_bytes());
    data[VERSION_AT..VERSION_AT + 2].copy_from_slice(&version.to_le_bytes());
    let crc = crc16(&data[..VERSION_AT + 2]);
    data[VERSION_AT + 2..VERSION_AT + 4].copy_from_slice(&crc.to_le_bytes());

    // Sector trailers (blocks 3, 7, 11, ..., 63).
    for sector in 0u8..16 {
        let at = (usize::from(sector) * 4 + 3) * BLOCK_SIZE;
        let (key, access) = if sector == 0 {
            (SECTOR_0_KEY_A, SECTOR_0_ACCESS)
        } else {
            (sector_key_a(uid, sector), DATA_SECTOR_ACCESS)
        };
        data[at..at + 6].copy_from_slice(&key);
        data[at + 6..at + 10].copy_from_slice(&access);
    }

    data
}

/// Four random bytes for a figure's UID, avoiding all-zeros and the ISO 14443A cascade tag.
fn random_uid() -> [u8; 4] {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    loop {
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
        let uid = (hasher.finish() as u32).to_le_bytes();
        if uid != [0; 4] && uid[0] != 0x88 {
            return uid;
        }
    }
}

/// CRC-16/CCITT-FALSE (polynomial 0x1021, initial value 0xFFFF).
fn crc16(bytes: &[u8]) -> u16 {
    let mut crc = 0xFFFFu16;
    for &byte in bytes {
        crc ^= u16::from(byte) << 8;
        for _ in 0..8 {
            if crc & 0x8000 != 0 {
                crc = (crc << 1) ^ 0x1021;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

/// Derives Key A for sectors 1..15 from the 4-byte UID and sector index using the 48-bit
/// CRC used by Skylanders toys.
fn sector_key_a(uid: [u8; 4], sector: u8) -> [u8; 6] {
    const INIT: u64 = 2 * 2 * 3 * 1103 * 12_868_356_821;
    const POLY: u64 = 0x42F0_E1EB_A9EA_3693;
    const MASK: u64 = (1 << 48) - 1;

    let mut crc = INIT;
    for byte in [uid[0], uid[1], uid[2], uid[3], sector] {
        crc ^= u64::from(byte) << 40;
        for _ in 0..8 {
            if crc & (1 << 47) != 0 {
                crc = ((crc << 1) ^ POLY) & MASK;
            } else {
                crc = (crc << 1) & MASK;
            }
        }
    }
    crc.to_le_bytes()[..6].try_into().unwrap()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::{models::Base, pictures};

    #[test]
    fn catalog_matches_all_spyros_adventure_portraits_and_bases() {
        assert_eq!(SPYROS_ADVENTURE.len(), 37);
        let ids: HashSet<u16> = SPYROS_ADVENTURE.iter().map(|e| e.character).collect();
        assert_eq!(ids.len(), SPYROS_ADVENTURE.len());
        let names: HashSet<&str> = SPYROS_ADVENTURE.iter().map(|e| e.name).collect();
        assert_eq!(names.len(), SPYROS_ADVENTURE.len());

        for entry in SPYROS_ADVENTURE {
            let base = Base::of_figure(entry.character, entry.version)
                .unwrap_or_else(|| panic!("no base for {}", entry.name));
            assert_eq!(base.element(), entry.element, "{}", entry.name);
        }
        assert_eq!(ids, pictures::CHARACTERS.into_iter().collect());
    }

    #[test]
    fn traps_come_after_the_figures_and_every_one_can_be_found() {
        assert_eq!(TRAPS.len(), 59);
        let all = all();
        assert_eq!(all.len(), SPYROS_ADVENTURE.len() + TRAPS.len());
        assert_eq!(all[0].name, "Bash");
        assert_eq!(all[SPYROS_ADVENTURE.len()].name, "Air Hourglass Trap");
        let names: HashSet<_> = all.iter().map(|it| it.name).collect();
        assert_eq!(names.len(), all.len());
        for figure in all {
            let entry = find(&figure.model).unwrap();
            assert_eq!(entry.name, figure.name);
            assert_eq!(entry.character, figure.character);
        }
        assert_eq!(find("211-6-legendary").unwrap().version, 0x3406);
        assert_eq!(find("211"), None);
    }

    #[test]
    fn a_trap_has_the_element_of_its_number() {
        for entry in TRAPS {
            let element = match entry.character {
                210 => Element::Magic,
                211 => Element::Water,
                212 => Element::Air,
                213 => Element::Undead,
                214 => Element::Tech,
                215 => Element::Fire,
                216 => Element::Earth,
                217 => Element::Life,
                218 => Element::Dark,
                219 => Element::Light,
                _ => Element::Kaos,
            };
            assert_eq!(entry.element, element, "{}", entry.name);
            assert!(Base::of_figure(entry.character, entry.version).is_none());
        }
    }

    #[test]
    fn generated_figure_has_valid_header_crc_and_sector_keys() {
        let uid = [0xD0, 0x57, 0xBF, 0x15];
        let data = build_figure(19, 0, uid);

        // Block 0: UID, BCC, SAK, ATQA.
        assert_eq!(
            &data[0..16],
            &[
                0xD0, 0x57, 0xBF, 0x15, 0x2D, 0x81, 0x01, 0x0F, 0, 0, 0, 0, 0, 0, 0, 0
            ]
        );
        // Block 1: Trigger Happy (0x0013), version 0, CRC-16 = 0xCAE2.
        assert_eq!(
            &data[16..32],
            &[
                0x13, 0x00, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x00, 0x00, 0xE2, 0xCA
            ]
        );
        // Sector 0 trailer.
        assert_eq!(
            &data[48..64],
            &[
                0x4B, 0x0B, 0x20, 0x10, 0x7C, 0xCB, 0x0F, 0x0F, 0x0F, 0x69, 0, 0, 0, 0, 0, 0
            ]
        );
        // Sector 1 and Sector 15 trailers.
        assert_eq!(
            &data[7 * 16..][..16],
            &[
                0x4D, 0x4A, 0x16, 0xB6, 0x6C, 0x45, 0x7F, 0x0F, 0x08, 0x69, 0, 0, 0, 0, 0, 0
            ]
        );
        assert_eq!(
            &data[63 * 16..][..16],
            &[
                0x46, 0xC8, 0xAD, 0x50, 0xDA, 0xAB, 0x7F, 0x0F, 0x08, 0x69, 0, 0, 0, 0, 0, 0
            ]
        );
        // All non-header, non-trailer blocks are zeroed.
        for block in 2..64 {
            if block % 4 == 3 {
                continue;
            }
            assert_eq!(&data[block * 16..][..16], &[0; 16], "block {block}");
        }
    }

    #[test]
    fn random_uids_are_valid_and_distinct() {
        let uids: HashSet<[u8; 4]> = (0..32).map(|_| random_uid()).collect();
        assert_eq!(uids.len(), 32);
        for uid in uids {
            assert_ne!(uid, [0; 4]);
            assert_ne!(uid[0], 0x88);
        }
    }
}
