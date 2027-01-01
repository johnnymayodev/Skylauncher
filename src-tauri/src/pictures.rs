//! Pictures of the figures, from the user's own copy of Spyro's Adventure.
//!
//! The game shows a portrait of every character it knows on its collection screen.
//! Skylauncher reads them from there, so it doesn't have to come with any. Dolphin's own
//! tool takes the file off the disc, because it can open every kind of disc file.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

use base64::{Engine, engine::general_purpose::STANDARD};

use crate::{
    dolphin_tool, files, lock,
    models::{each_pixel, png, unpack_largest},
};

/// The game with the pictures, as in `GAMES`.
pub const GAME: &str = "SSP";
/// The collection screen, on the disc.
const SCREEN: &str = "misc/UI_Collection_Champions.bld";
/// Whose portraits it has, by the number in their figures. They're in this order.
pub const CHARACTERS: [u16; 37] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
    26, 27, 29, 30, 31, 32, // The rest are special versions.
    404, 28, 416, 419, 430,
];

/// What every picture's `data:` URL starts with.
const DATA_URL: &str = "data:image/png;base64,";

/// By character number, as `data:` URLs.
pub type Pictures = HashMap<u16, String>;

/// Keeps the pictures while the app is open, so the disc is only read once.
#[derive(Default)]
pub struct FigurePictures(Mutex<Option<(PathBuf, Pictures)>>);

impl FigurePictures {
    /// Empty if they can't be read. Figures without a picture are normal, since games
    /// only know the ones from their own time, so that's no reason to bother the user.
    pub fn of_disc(&self, disc: PathBuf, dolphin: &Path, temporary: &Path) -> Pictures {
        let mut read = lock(&self.0);
        if let Some((known, pictures)) = &*read
            && *known == disc
        {
            return pictures.clone();
        }
        let pictures: Pictures = take_screen(&disc, dolphin, temporary)
            .and_then(|screen| portraits(&screen))
            .map(|portraits| {
                CHARACTERS
                    .into_iter()
                    .zip(portraits)
                    .filter_map(|(character, portrait)| Some((character, portrait.data_url()?)))
                    .collect()
            })
            .unwrap_or_default();
        *read = Some((disc, pictures.clone()));
        pictures
    }

    /// A character's portrait as a PNG file, if the disc has been read and has one.
    pub fn portrait(&self, character: u16) -> Option<Vec<u8>> {
        let read = lock(&self.0);
        let (_, pictures) = read.as_ref()?;
        let encoded = pictures.get(&character)?.strip_prefix(DATA_URL)?;
        STANDARD.decode(encoded).ok()
    }
}

fn take_screen(disc: &Path, dolphin: &Path, temporary: &Path) -> Option<Vec<u8>> {
    let tool = dolphin_tool::beside(dolphin)?;
    dolphin_tool::with_files(&tool, disc, SCREEN, temporary, |files| {
        let mut found = Vec::new();
        files::find(files, 5, &["bld"], &mut found).ok()?;
        fs::read(found.first()?).ok()
    })
}

fn portraits(archive: &[u8]) -> Option<Vec<Portrait>> {
    Portrait::all(&unpack_largest(archive)?)
}

/// A square picture, as red, green, blue and opacity.
struct Portrait(Vec<u8>);

impl Portrait {
    const SIDE: usize = 128;
    /// The Wii's compressed pictures take half a byte for each pixel.
    const BYTES: usize = Self::SIDE * Self::SIDE / 2;

    fn all(screen: &[u8]) -> Option<Vec<Self>> {
        /// Part of every picture's description, right after its width and height.
        const DESCRIPTION: [u8; 12] = [0, 1, 0, 1, 0, 1, 0, 0, 0x80, 0, 0, 0];
        /// Where the file's list of parts says the pictures are.
        const PICTURES: usize = 0x10 + 3 * 0x10;
        const PADDING: usize = 0x20;

        if !screen.starts_with(b"IGZ\x01\0\0\0\x05") {
            return None;
        }
        // Each portrait is two pictures: its colors, and then its opacity as shades of
        // gray. They come before all others, so check that it's really them.
        let mut sizes = screen
            .windows(4 + DESCRIPTION.len())
            .filter(|bytes| bytes[4..] == DESCRIPTION)
            .map(|bytes| [bytes[1], bytes[3]]);
        let side = Self::SIDE as u8;
        if !(0..CHARACTERS.len() * 2).all(|_| sizes.next() == Some([side, side])) {
            return None;
        }
        let start = u32::from_be_bytes(*screen.get(PICTURES..)?.first_chunk()?) as usize;
        let pictures = screen.get(start.checked_add(PADDING)?..)?;
        let pictures = pictures.get(..CHARACTERS.len() * 2 * Self::BYTES)?;
        Some(
            pictures
                .as_chunks::<{ 2 * Self::BYTES }>()
                .0
                .iter()
                .map(|pair| Self::new(&pair[..Self::BYTES], &pair[Self::BYTES..]))
                .collect(),
        )
    }

    fn new(colors: &[u8], opacity: &[u8]) -> Self {
        let mut pixels = vec![0; Self::SIDE * Self::SIDE * 4];
        // The game keeps its pictures upside down.
        let place = |x: usize, y: usize| ((Self::SIDE - 1 - y) * Self::SIDE + x) * 4;
        each_pixel(colors, Self::SIDE, |x, y, color| {
            pixels[place(x, y)..][..3].copy_from_slice(&color);
        });
        each_pixel(opacity, Self::SIDE, |x, y, [_, green, _]| {
            pixels[place(x, y) + 3] = green;
        });
        Self(pixels)
    }

    fn data_url(&self) -> Option<String> {
        let file = png(Self::SIDE, Self::SIDE, &self.0)?;
        Some(format!("{DATA_URL}{}", STANDARD.encode(file)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{models::archive_of, test_support::TempDir};

    const RED: u16 = 0xF800;
    const BLUE: u16 = 0x001F;

    /// A made-up collection screen. Its portraits are red with one blue corner at the
    /// top left, and see-through on the left half.
    fn screen() -> Vec<u8> {
        let mut screen = b"IGZ\x01\0\0\0\x05".to_vec();
        screen.resize(0x100, 0);
        for _ in 0..CHARACTERS.len() * 2 {
            screen.extend([0, 128, 0, 128, 0, 1, 0, 1, 0, 1, 0, 0, 0x80, 0, 0, 0]);
        }
        let start = screen.len() as u32 + 1;
        screen[0x40..0x44].copy_from_slice(&start.to_be_bytes());
        screen.resize(start as usize + 0x20, 0);
        let part = |color: u16| [&color.to_be_bytes()[..], &[0; 6]].concat();
        let squares = Portrait::BYTES / 32;
        for _ in CHARACTERS {
            for square in 0..squares {
                // The last row in the file is the first one on screen.
                let corner = square == squares - 16;
                for quarter in 0..4 {
                    screen.extend(part(if corner && quarter == 2 { BLUE } else { RED }));
                }
            }
            for square in 0..squares {
                let shade = if square % 16 < 8 { 0 } else { 0xFFFF };
                screen.extend(part(shade).repeat(4));
            }
        }
        screen
    }

    fn archive(file: &[u8]) -> Vec<u8> {
        archive_of(4, file)
    }

    #[test]
    fn finds_an_upright_portrait_for_every_character() {
        let portraits = portraits(&archive(&screen())).unwrap();
        assert_eq!(portraits.len(), CHARACTERS.len());
        for Portrait(pixels) in &portraits {
            let pixel = |x: usize, y: usize| &pixels[(y * 128 + x) * 4..][..4];
            assert_eq!(pixel(0, 0), [0, 0, 255, 0]);
            assert_eq!(pixel(3, 3), [0, 0, 255, 0]);
            assert_eq!(pixel(4, 0), [255, 0, 0, 0]);
            assert_eq!(pixel(0, 4), [255, 0, 0, 0]);
            assert_eq!(pixel(0, 127), [255, 0, 0, 0]);
            assert_eq!(pixel(63, 60), [255, 0, 0, 0]);
            assert_eq!(pixel(64, 60), [255, 0, 0, 255]);
        }
        assert!(
            portraits[0]
                .data_url()
                .unwrap()
                .starts_with("data:image/png;base64,iVBORw0KGgo")
        );
    }

    #[test]
    fn anything_else_has_no_portraits() {
        let whole = archive(&screen());
        assert!(portraits(b"").is_none());
        assert!(portraits(b"not an archive").is_none());
        for size in [0x10, 0x30, 0x40, 0x54, 0x900, 0x9000, whole.len() - 1] {
            assert!(portraits(&whole[..size]).is_none(), "{size:#x}");
        }
        let mut other = screen();
        other[0x101] = 64;
        assert!(portraits(&archive(&other)).is_none());
        // Numbers that point outside the file.
        for at in 0x0C..0x58 {
            let mut damaged = whole.clone();
            damaged[at] = 0xFF;
            let _ = portraits(&damaged);
        }
    }

    #[test]
    fn a_dolphin_without_its_tool_has_no_pictures() {
        let dir = TempDir::new();
        let pictures = FigurePictures::default().of_disc(
            dir.path().join("game.iso"),
            &dir.path().join("Dolphin.exe"),
            &dir.path().join("temporary"),
        );
        assert!(pictures.is_empty());
        assert!(!dir.path().join("temporary").exists());
    }

    /// Set `SKYLAUNCHER_GAME` to a copy of Spyro's Adventure and `SKYLAUNCHER_DOLPHIN` to
    /// `Dolphin.exe`.
    #[test]
    #[ignore = "needs the real game"]
    fn reads_every_portrait_from_the_real_game() {
        let path = |name| PathBuf::from(std::env::var_os(name).expect(name));
        let dir = TempDir::new();
        let temporary = dir.path().join("temporary");
        let pictures = FigurePictures::default().of_disc(
            path("SKYLAUNCHER_GAME"),
            &path("SKYLAUNCHER_DOLPHIN"),
            &temporary,
        );
        assert_eq!(pictures.len(), CHARACTERS.len());
        assert!(!temporary.exists());
        if let Some(folder) = std::env::var_os("SKYLAUNCHER_PICTURES") {
            for (character, url) in pictures.iter() {
                let png = STANDARD.decode(url.split_once(',').unwrap().1).unwrap();
                fs::write(Path::new(&folder).join(format!("{character}.png")), png).unwrap();
            }
        }
    }
}
