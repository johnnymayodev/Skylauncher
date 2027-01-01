//! What the figures from the shops stand on: a sculpted part that shows their element, on
//! plastic in the color of the game they came with.

use serde::Serialize;

use super::Model;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Base {
    element: Element,
    plastic: Plastic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Element {
    Air,
    Earth,
    Fire,
    Water,
    Magic,
    Tech,
    Life,
    Undead,
    Light,
    Dark,
    /// Only his traps have this.
    Kaos,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Plastic {
    SpyrosAdventure,
    Giants,
    SwapForce,
    TrapTeam,
    /// Eon's Elite, which came out with Trap Team.
    Elite,
}

impl Base {
    #[cfg(test)]
    pub fn element(self) -> Element {
        self.element
    }

    /// From two numbers in a figure's memory: the character, and which version it is. Only
    /// knows the characters of Spyro's Adventure, whichever game the figure came with.
    pub fn of_figure(character: u16, version: u16) -> Option<Self> {
        let element = match Model::of_figure(character, version).character {
            0..=3 => Element::Air,
            4..=7 => Element::Earth,
            8..=11 => Element::Fire,
            12..=15 => Element::Water,
            16..=18 | 23 => Element::Magic,
            19..=22 => Element::Tech,
            24..=27 => Element::Life,
            29..=32 => Element::Undead,
            _ => return None,
        };
        // The highest digit counts the games.
        let plastic = match (version >> 12, version & 0xFF) {
            (1, _) => Plastic::Giants,
            (2, _) => Plastic::SwapForce,
            (3, 0x10) => Plastic::Elite,
            (3, _) => Plastic::TrapTeam,
            _ => Plastic::SpyrosAdventure,
        };
        Some(Self { element, plastic })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_base_has_the_figures_element_and_the_color_of_its_game() {
        for (character, version, element, plastic) in [
            (16, 0x0000, Element::Magic, Plastic::SpyrosAdventure),
            (28, 0x0000, Element::Magic, Plastic::SpyrosAdventure),
            (404, 0x0000, Element::Earth, Plastic::SpyrosAdventure),
            (430, 0x0000, Element::Undead, Plastic::SpyrosAdventure),
            (15, 0x1C03, Element::Water, Plastic::Giants),
            (16, 0x2C02, Element::Magic, Plastic::SwapForce),
            (19, 0x3000, Element::Tech, Plastic::TrapTeam),
            (16, 0x3810, Element::Magic, Plastic::Elite),
        ] {
            assert_eq!(
                Base::of_figure(character, version),
                Some(Base { element, plastic }),
                "{character} {version:04x}"
            );
        }
    }

    #[test]
    fn every_character_of_spyros_adventure_has_one_and_others_do_not() {
        assert!((0..=32).all(|character| Base::of_figure(character, 0).is_some()));
        for character in [33, 104, 211, 505, 1010, 3220] {
            assert_eq!(Base::of_figure(character, 0), None);
        }
    }
}
