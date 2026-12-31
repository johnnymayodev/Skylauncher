//! Taking files off the user's game discs. Dolphin comes with a tool for that, which can
//! open every kind of disc file.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// It's beside `dolphin`, the program. `None` for copies of Dolphin without it.
pub fn beside(dolphin: &Path) -> Option<PathBuf> {
    let tool = dolphin.with_file_name("DolphinTool.exe");
    tool.is_file().then_some(tool)
}

/// Copies a file or a folder from a disc into `temporary`, which is emptied first and
/// afterwards. How deep it ends up in there depends on the disc.
pub fn with_files<T>(
    tool: &Path,
    disc: &Path,
    file: &str,
    temporary: &Path,
    use_files: impl FnOnce(&Path) -> Option<T>,
) -> Option<T> {
    let _ = fs::remove_dir_all(temporary);
    fs::create_dir_all(temporary).ok()?;
    let mut command = Command::new(tool);
    command
        .args(["extract", "--quiet", "--gameonly", "--single", file])
        .arg("--input")
        .arg(disc)
        .arg("--output")
        .arg(temporary)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }
    let result = command.status().ok().and_then(|_| use_files(temporary));
    let _ = fs::remove_dir_all(temporary);
    result
}
