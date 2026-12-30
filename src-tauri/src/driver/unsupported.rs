//! macOS and Linux, where the portal isn't available yet.

use std::{
    fs::File,
    path::{Path, PathBuf},
};

use super::{Computer, ElevationError, Installed, Trouble};

const UNSUPPORTED: &str = "The Skylauncher portal only works on Windows for now.";

pub struct Attachment;

pub fn attach(_port: u16, _bus_id: &str, _window: Option<isize>) -> Result<Attachment, String> {
    Err(UNSUPPORTED.into())
}

pub fn detach(_attachment: &Attachment) {}

pub struct ThisComputer {
    pub downloads: PathBuf,
    pub window: isize,
}

impl Computer for ThisComputer {
    fn is_supported(&self) -> bool {
        false
    }

    fn installed(&self) -> Option<Installed> {
        None
    }

    fn check(&self) -> Result<(), Trouble> {
        Err(Trouble::Failed(UNSUPPORTED.into()))
    }

    fn started_at(&self) -> u64 {
        0
    }

    fn now(&self) -> u64 {
        0
    }

    fn download_installer(&self) -> Result<PathBuf, String> {
        Err(UNSUPPORTED.into())
    }

    fn verify_installer(&self, _installer: &Path) -> Result<File, String> {
        Err(UNSUPPORTED.into())
    }

    fn run_elevated(
        &self,
        _program: &Path,
        _arguments: &str,
        _started: &dyn Fn(),
    ) -> Result<u32, ElevationError> {
        Err(ElevationError::Failed(UNSUPPORTED.into()))
    }

    fn wait_until_removed(&self) -> bool {
        false
    }
}

pub fn restart() -> Result<(), String> {
    Err(UNSUPPORTED.into())
}
