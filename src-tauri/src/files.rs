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

/// The file's name without its extension.
pub fn stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
