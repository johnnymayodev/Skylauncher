//! A figure's memory, kept in a `.sky` file that the game reads and writes.

use std::{
    ffi::OsString,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

pub const BLOCK_SIZE: usize = 16;
pub const BLOCK_COUNT: usize = 64;
pub const FIGURE_SIZE: usize = BLOCK_SIZE * BLOCK_COUNT;
/// Where the number of the character is, in two bytes with the lowest first.
pub const CHARACTER_AT: usize = BLOCK_SIZE;
/// Where the number of the character's version is, in the same way.
pub const VERSION_AT: usize = BLOCK_SIZE + 12;

pub type Block = [u8; BLOCK_SIZE];

#[derive(Debug)]
pub struct Figure {
    path: PathBuf,
    data: [u8; FIGURE_SIZE],
}

impl Figure {
    pub fn load(path: PathBuf) -> Result<Self, String> {
        let bytes =
            fs::read(&path).map_err(|error| format!("That figure couldn't be read: {error}"))?;
        let data = bytes
            .try_into()
            .map_err(|_| "That figure's file is damaged: it's the wrong size.")?;
        Ok(Self { path, data })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn character(&self) -> u16 {
        self.number(CHARACTER_AT)
    }

    pub fn version(&self) -> u16 {
        self.number(VERSION_AT)
    }

    fn number(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.data[at], self.data[at + 1]])
    }

    pub fn block(&self, number: usize) -> &[u8] {
        &self.data[number * BLOCK_SIZE..][..BLOCK_SIZE]
    }

    /// Saves to disk first, so the game is only told about saves that really happened.
    pub fn write_block(&mut self, number: usize, block: &Block) -> io::Result<()> {
        let mut data = self.data;
        data[number * BLOCK_SIZE..][..BLOCK_SIZE].copy_from_slice(block);
        replace_file(&self.path, &data)?;
        self.data = data;
        Ok(())
    }
}

/// Writes a complete copy beside the file and swaps it in, so that a crash or power cut
/// leaves either the old figure or the new one, never half of each.
pub fn replace_file(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut temporary = OsString::from(path);
    temporary.push(".tmp");
    let result = (|| {
        let mut file = File::create(&temporary)?;
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        // On Windows a virus scanner or backup can hold the file open for a moment.
        let mut attempts = 0;
        loop {
            match fs::rename(&temporary, path) {
                Err(error) if error.kind() == io::ErrorKind::PermissionDenied && attempts < 5 => {
                    attempts += 1;
                    thread::sleep(Duration::from_millis(20));
                }
                result => return result,
            }
        }
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{TempDir, write_figure};

    #[test]
    fn a_write_changes_only_its_block_and_leaves_no_temporary_file() {
        let dir = TempDir::new();
        let path = write_figure(dir.path(), "Spyro", 0x10);
        let mut expected = fs::read(&path).unwrap();
        let mut figure = Figure::load(path.clone()).unwrap();

        figure.write_block(9, b"SKYLAUNCHER-SAVE").unwrap();

        expected[144..160].copy_from_slice(b"SKYLAUNCHER-SAVE");
        assert_eq!(fs::read(&path).unwrap(), expected);
        assert_eq!(figure.block(9), b"SKYLAUNCHER-SAVE");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_failed_write_keeps_what_was_there() {
        let dir = TempDir::new();
        let path = write_figure(dir.path(), "Spyro", 0x10);
        let mut figure = Figure::load(path.clone()).unwrap();
        let before = figure.block(9).to_vec();
        // A folder in the way of the temporary file makes the save fail.
        fs::create_dir(dir.path().join("Spyro.sky.tmp")).unwrap();

        assert!(figure.write_block(9, b"SKYLAUNCHER-SAVE").is_err());

        assert_eq!(figure.block(9), before);
        assert_eq!(fs::read(&path).unwrap()[144..160], before);
    }

    #[test]
    fn files_of_the_wrong_size_are_refused() {
        let dir = TempDir::new();
        for size in [0, 9, FIGURE_SIZE - 1, FIGURE_SIZE + 1] {
            let path = dir.path().join("Broken.sky");
            fs::write(&path, vec![0; size]).unwrap();
            assert!(Figure::load(path).is_err(), "{size}");
        }
    }
}
