use std::{
    fs,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU32, Ordering},
};

/// Writes a made-up figure file with every block different, and returns its path.
pub fn write_figure(folder: &Path, name: &str, character: u16) -> PathBuf {
    let mut data: Vec<u8> = (0..1024u32).map(|at| (at / 16 * 7 + at) as u8).collect();
    data[16..18].copy_from_slice(&character.to_le_bytes());
    let path = folder.join(format!("{name}.sky"));
    fs::write(&path, data).unwrap();
    path
}

/// A folder that is deleted when the test ends.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("skylauncher-test-{}-{id}", process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
