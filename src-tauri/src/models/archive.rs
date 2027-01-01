//! The games' archives. Each has the file that matters, and smaller ones with texts.

use crate::lzma;

const BLOCK: usize = 0x8000;
const SECTOR: usize = 0x800;
/// Marks a file that isn't packed.
const STORED: u32 = u32::MAX;
/// Marks a block that is.
const PACKED: u16 = 0x8000;
/// How a file is packed if it's so small that the list of its blocks has one byte for each.
const SHORT_LIST: u32 = 2;

/// What differs between the games.
struct Layout {
    header: usize,
    /// How long the description of each file is, and where its parts are.
    entry: usize,
    size: usize,
    kind: usize,
    /// Whether a block's length has its highest byte first.
    big_lengths: bool,
}

impl Layout {
    fn of(archive: &[u8]) -> Option<Self> {
        let [b'I', b'G', b'A', 0x1A, version, 0, 0, 0] = archive.first_chunk()? else {
            return None;
        };
        let layout = |header, entry, size, kind| Self {
            header,
            entry,
            size,
            kind,
            big_lengths: *version == 4,
        };
        match version {
            // Spyro's Adventure.
            4 => Some(layout(0x30, 12, 4, 8)),
            // Giants.
            8 => Some(layout(0x34, 12, 4, 8)),
            // Trap Team.
            11 => Some(layout(0x38, 16, 8, 12)),
            _ => None,
        }
    }
}

/// The biggest file in an archive. `None` if it's damaged or from another game.
pub fn unpack_largest(archive: &[u8]) -> Option<Vec<u8>> {
    let layout = Layout::of(archive)?;
    let number = |at: usize| Some(u32::from_le_bytes(*archive.get(at..)?.first_chunk()?));
    let count = number(0x0C)? as usize;
    // A hash of each name comes first, and then where each file is.
    let entries = layout.header.checked_add(count.checked_mul(4)?)?;
    let blocks = entries.checked_add(count.checked_mul(layout.entry)?)?;
    let (start, size, kind) = archive
        .get(entries..blocks)?
        .chunks_exact(layout.entry)
        .filter_map(|entry| {
            let part = |at: usize| Some(u32::from_le_bytes(*entry.get(at..)?.first_chunk()?));
            Some((
                part(0)? as usize,
                part(layout.size)? as usize,
                part(layout.kind)?,
            ))
        })
        .max_by_key(|(_, size, _)| *size)?;
    if kind == STORED {
        return Some(archive.get(start..)?.get(..size)?.to_vec());
    }

    // The top four bits say how it's packed, and the rest where its list of blocks starts.
    let is_short = kind >> 28 == SHORT_LIST;
    let length = if is_short { 1 } else { 2 };
    let blocks = blocks + (kind & 0x0FFF_FFFF) as usize * length;
    let mut file = Vec::new();
    for block in 0..size.div_ceil(BLOCK) {
        let sector = archive.get(blocks + block * length..)?;
        let sector = if is_short {
            let sector = u16::from(*sector.first()?);
            sector & 0x7F | (sector & 0x80) << 8
        } else {
            u16::from_le_bytes(*sector.first_chunk()?)
        };
        let data = archive.get(start + usize::from(sector & !PACKED) * SECTOR..)?;
        let want = BLOCK.min(size - file.len());
        if sector & PACKED == 0 {
            file.extend_from_slice(data.get(..want)?);
        } else {
            let length = *data.first_chunk()?;
            let length = if layout.big_lengths {
                u16::from_be_bytes(length)
            } else {
                u16::from_le_bytes(length)
            };
            let (properties, data) = data.get(2..)?.split_at_checked(5)?;
            file.extend(lzma::unpack(properties, data.get(..length.into())?, want)?);
        }
    }
    Some(file)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// An archive with a small file first, as in the games. Nothing in it is packed,
    /// because that's for `lzma` to test.
    pub fn archive(version: u8, file: &[u8]) -> Vec<u8> {
        let blocks: Vec<_> = (0..blocks(file))
            .flat_map(|block| (block * 16).to_le_bytes())
            .collect();
        // The list starts after that of another file.
        archive_with(
            version,
            file,
            0x1000_0001,
            &[&[0xFF, 0xFF], &blocks[..]].concat(),
        )
    }

    fn blocks(file: &[u8]) -> u16 {
        file.len().div_ceil(BLOCK) as u16
    }

    fn archive_with(version: u8, file: &[u8], kind: u32, blocks: &[u8]) -> Vec<u8> {
        let mut archive = vec![b'I', b'G', b'A', 0x1A, version, 0, 0, 0];
        let layout = Layout::of(&archive).unwrap();
        archive.extend(0u32.to_le_bytes());
        archive.extend(2u32.to_le_bytes());
        archive.resize(layout.header + 2 * 4, 0);
        for (start, size, kind) in [(0x800, 5, STORED), (0x1000, file.len() as u32, kind)] {
            let mut entry = vec![0; layout.entry];
            for (at, part) in [(0, start), (layout.size, size), (layout.kind, kind)] {
                entry[at..at + 4].copy_from_slice(&u32::to_le_bytes(part));
            }
            archive.extend(entry);
        }
        archive.extend(blocks);
        archive.resize(0x800, 0);
        archive.extend(b"texts");
        archive.resize(0x1000, 0);
        archive.extend(file);
        archive
    }

    #[test]
    fn finds_the_biggest_file_in_the_archives_of_every_supported_game() {
        let file: Vec<u8> = (0..0x18000u32).map(|at| (at / 7) as u8).collect();
        for version in [4, 8, 11] {
            let whole = archive(version, &file);
            assert_eq!(unpack_largest(&whole).unwrap(), file, "{version}");
            for size in [0, 7, 8, 0x30, 0x40, 0x54, 0x900, 0x9000, whole.len() - 1] {
                assert!(
                    unpack_largest(&whole[..size]).is_none(),
                    "{version} {size:#x}"
                );
            }
            // Numbers that point outside the file.
            for at in 0x0C..0x70 {
                let mut damaged = whole.clone();
                damaged[at] = 0xFF;
                let _ = unpack_largest(&damaged);
            }
        }
        // A short list of blocks, as small files have.
        let list: Vec<_> = (0..blocks(&file)).map(|block| block as u8 * 16).collect();
        let small = archive_with(11, &file, 0x2000_0001, &[&[0xFF], &list[..]].concat());
        assert_eq!(unpack_largest(&small).unwrap(), file);

        let mut other = archive(4, &file);
        other[4] = 10;
        assert!(unpack_largest(&other).is_none());
        assert!(unpack_largest(b"not an archive").is_none());
    }
}
