//! Looking for files in the user's folders.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// Adds the files in `folder` with one of these extensions, and those up to `depth`
/// folders further down.
pub fn find(
    folder: &Path,
    depth: usize,
    extensions: &[&str],
    found: &mut Vec<PathBuf>,
) -> io::Result<()> {
    for entry in fs::read_dir(folder)?.flatten() {
        let path = entry.path();
        // Links to folders are not followed, so a loop can't trap the search.
        let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if is_folder && depth > 0 {
            // One unreadable folder shouldn't hide the files in the others.
            let _ = find(&path, depth - 1, extensions, found);
        } else if !is_folder
            && path.extension().is_some_and(|its| {
                extensions
                    .iter()
                    .any(|wanted| its.eq_ignore_ascii_case(wanted))
            })
        {
            found.push(path);
        }
    }
    Ok(())
}

/// How many bytes the user can still save on the drive of `folder`, which doesn't have to
/// exist yet. `None` if that can't be told.
pub fn free_space(folder: &Path) -> Option<u64> {
    let folder = folder.ancestors().find(|folder| folder.is_dir())?;
    #[cfg(windows)]
    {
        use std::{os::windows::ffi::OsStrExt, ptr};
        let folder: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
        let mut free = 0;
        // SAFETY: `folder` ends in a zero, `free` outlives the call, and the others may be
        // null.
        let known = unsafe {
            windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
                folder.as_ptr(),
                &mut free,
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        (known != 0).then_some(free)
    }
    // Only making pictures needs to know, and that isn't available elsewhere yet.
    #[cfg(not(windows))]
    {
        let _ = folder;
        None
    }
}

/// The file's name without its extension.
pub fn stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    #[cfg(windows)]
    #[test]
    fn free_space_is_known_for_folders_that_do_not_exist_yet() {
        let dir = TempDir::new();
        assert!(free_space(dir.path()).unwrap() > 0);
        assert!(free_space(&dir.path().join("not/yet")).unwrap() > 0);
    }
}
