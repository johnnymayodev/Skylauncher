//! Reading which Wii game a file has.
//!
//! Only the first few bytes are read, so this is quick even for a folder full of games.
//! The formats are the ones Dolphin opens, as its source describes them in `DiscIO`.

use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

use flate2::read::ZlibDecoder;

/// The extensions of the files that can be read here.
pub const EXTENSIONS: [&str; 8] = ["iso", "gcm", "bin", "ciso", "gcz", "wbfs", "wia", "rvz"];

/// Every disc starts with its ID, and has this number a bit further on if it's for Wii.
const HEADER_SIZE: usize = 0x20;
const ID_SIZE: usize = 6;
const MAGIC_AT: usize = 0x18;
const MAGIC: [u8; 4] = [0x5D, 0x1C, 0x9E, 0xA3];

/// The ID of the game in a file, such as `SSPE52`. `None` if it isn't a Wii game, or if it
/// can't be read.
pub fn wii_game_id(path: &Path) -> Option<String> {
    read_id(&mut File::open(path).ok()?).ok()?
}

fn read_id(file: &mut (impl Read + Seek)) -> io::Result<Option<String>> {
    let start: [u8; 0x28] = read_at(file, 0)?;
    let header: [u8; HEADER_SIZE] = match &start[..4] {
        // A sector with details of the file itself comes first.
        b"WBFS" => read_at(file, 1u64.checked_shl(start[8].into()).unwrap_or(0))?,
        b"CISO" => read_at(file, 0x8000)?,
        // These keep a copy that isn't compressed.
        b"WIA\x01" | b"RVZ\x01" => read_at(file, 0x58)?,
        b"\x01\xC0\x0B\xB1" => gcz_header(file, &start)?,
        _ => read_at(file, 0)?,
    };
    let is_wii = header[MAGIC_AT..].starts_with(&MAGIC);
    Ok(is_wii.then(|| String::from_utf8_lossy(&header[..ID_SIZE]).into_owned()))
}

/// GCZ files are compressed in blocks, and the header is at the start of the first one.
fn gcz_header(file: &mut (impl Read + Seek), start: &[u8]) -> io::Result<[u8; HEADER_SIZE]> {
    const STORED: u64 = 1 << 63;
    let blocks = u32::from_le_bytes(start[28..32].try_into().expect("four bytes"));
    let first = u64::from_le_bytes(start[32..40].try_into().expect("eight bytes"));
    // An offset and a checksum for each block come before the first one.
    let at = 32 + u64::from(blocks) * 12 + (first & !STORED);
    if first & STORED != 0 {
        return read_at(file, at);
    }
    file.seek(SeekFrom::Start(at))?;
    let mut header = [0; HEADER_SIZE];
    ZlibDecoder::new(file).read_exact(&mut header)?;
    Ok(header)
}

fn read_at<const SIZE: usize>(file: &mut (impl Read + Seek), at: u64) -> io::Result<[u8; SIZE]> {
    let mut bytes = [0; SIZE];
    file.seek(SeekFrom::Start(at))?;
    file.read_exact(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
pub mod tests {
    use std::io::{Cursor, Write};

    use flate2::{Compression, write::ZlibEncoder};

    use super::*;

    /// The start of a made-up disc.
    pub fn wii_disc(id: &str) -> Vec<u8> {
        let mut bytes = vec![0; 0x100];
        bytes[..ID_SIZE].copy_from_slice(id.as_bytes());
        bytes[MAGIC_AT..MAGIC_AT + 4].copy_from_slice(&MAGIC);
        bytes
    }

    fn read(bytes: Vec<u8>) -> Option<String> {
        read_id(&mut Cursor::new(bytes)).ok()?
    }

    /// `disc` at an offset, after the start of a file in some format.
    fn inside(start: &[u8], at: usize, disc: &[u8]) -> Vec<u8> {
        let mut bytes = start.to_vec();
        bytes.resize(at, 0);
        bytes.extend_from_slice(disc);
        bytes
    }

    #[test]
    fn reads_discs_in_every_format() {
        let disc = wii_disc("SSPE52");
        let id = Some("SSPE52".to_owned());
        assert_eq!(read(disc.clone()), id, "plain");
        let wbfs = b"WBFS\x00\x80\x00\x00\x09\x15";
        assert_eq!(read(inside(wbfs, 0x200, &disc)), id, "WBFS");
        assert_eq!(read(inside(b"CISO", 0x8000, &disc)), id, "CISO");
        assert_eq!(read(inside(b"WIA\x01", 0x58, &disc)), id, "WIA");
        assert_eq!(read(inside(b"RVZ\x01", 0x58, &disc)), id, "RVZ");

        for (first, block) in [(0, compressed(&disc)), (1u64 << 63, disc.clone())] {
            let mut gcz = b"\x01\xC0\x0B\xB1".to_vec();
            gcz.resize(28, 0);
            gcz.extend(2u32.to_le_bytes());
            gcz.extend(first.to_le_bytes());
            assert_eq!(read(inside(&gcz, 32 + 2 * 12, &block)), id, "GCZ");
        }
    }

    fn compressed(bytes: &[u8]) -> Vec<u8> {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(bytes).unwrap();
        encoder.finish().unwrap()
    }

    #[test]
    fn other_and_damaged_files_are_not_wii_games() {
        assert_eq!(read(Vec::new()), None);
        assert_eq!(read(vec![0xFF; 0x1000]), None);
        assert_eq!(read(b"WBFS\0\0\0\0\xFF".repeat(20)), None);
        let whole = wii_disc("SSPE52");
        assert_eq!(read(whole[..0x1A].to_vec()), None);
        assert_eq!(read(inside(b"RVZ\x01", 0x58, &whole[..0x10])), None);

        let mut gamecube = vec![0; 0x100];
        gamecube[..ID_SIZE].copy_from_slice(b"GZWE01");
        gamecube[0x1C..0x20].copy_from_slice(&[0xC2, 0x33, 0x9F, 0x3D]);
        assert_eq!(read(gamecube), None);
    }
}
