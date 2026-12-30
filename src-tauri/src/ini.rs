//! Reading and changing Dolphin's settings files.

use std::{fs, io, path::Path};

/// A section and a key in it.
pub type Setting<'a> = (&'a str, &'a str);

/// One of Dolphin's settings files. Everything Skylauncher doesn't change stays exactly
/// as it was: users write these files by hand too, with comments and cheat codes.
#[derive(Default)]
pub struct Ini {
    original: Vec<u8>,
    /// Each with its line ending. Bytes, because old files aren't always UTF-8.
    lines: Vec<Vec<u8>>,
}

enum Line {
    Section(String),
    Value { key: String, value: String },
    Other,
}

impl Ini {
    /// A missing file is the same as an empty one.
    pub fn load(path: &Path) -> Result<Self, String> {
        match fs::read(path) {
            Ok(bytes) => Ok(Self::parse(bytes)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(cant_read(path, &error)),
        }
    }

    fn parse(original: Vec<u8>) -> Self {
        let lines = original
            .split_inclusive(|&byte| byte == b'\n')
            .map(<[u8]>::to_vec)
            .collect();
        Self { original, lines }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let bytes = self.lines.concat();
        if bytes == self.original {
            return Ok(());
        }
        let write = || {
            if bytes.trim_ascii().is_empty() {
                return fs::remove_file(path);
            }
            if let Some(folder) = path.parent() {
                fs::create_dir_all(folder)?;
            }
            // Write beside the real file and swap it in, so a crash can't leave half a file.
            let temporary = path.with_extension("ini.skylauncher-tmp");
            fs::write(&temporary, &bytes)?;
            fs::rename(&temporary, path).inspect_err(|_| {
                let _ = fs::remove_file(&temporary);
            })
        };
        write().map_err(|error| {
            format!(
                "Dolphin's settings in {} couldn't be changed: {error}",
                path.display()
            )
        })
    }

    /// Reads a line the way Dolphin does.
    fn read(line: &[u8]) -> Line {
        let text = String::from_utf8_lossy(line);
        let text = text.trim_start_matches('\u{feff}').trim_end();
        if let Some(section) = text.strip_prefix('[') {
            return match section.split_once(']') {
                Some((name, _)) => Line::Section(name.into()),
                None => Line::Other,
            };
        }
        // Comments, and the names and lines of patches and cheat codes.
        if text.starts_with(['#', '$', '+', '*']) {
            return Line::Other;
        }
        match text.split_once('=') {
            Some((key, value)) => {
                let value = value.trim();
                let unquoted = value
                    .strip_prefix('"')
                    .and_then(|value| value.strip_suffix('"'));
                Line::Value {
                    key: key.trim().into(),
                    value: unquoted.unwrap_or(value).into(),
                }
            }
            None => Line::Other,
        }
    }

    /// The lines with this setting, and its value on each. Dolphin uses the last one.
    fn find(&self, (section, key): Setting) -> Vec<(usize, String)> {
        let mut inside = false;
        let mut found = Vec::new();
        for (at, line) in self.lines.iter().enumerate() {
            match Self::read(line) {
                Line::Section(name) => inside = name.eq_ignore_ascii_case(section),
                Line::Value { key: name, value } if inside && name.eq_ignore_ascii_case(key) => {
                    found.push((at, value));
                }
                _ => {}
            }
        }
        found
    }

    pub fn get(&self, setting: Setting) -> Option<String> {
        self.find(setting).pop().map(|(_, value)| value)
    }

    pub fn set(&mut self, setting: Setting, value: &str) {
        let (section, key) = setting;
        // What Dolphin itself writes on Windows, unless the file does it differently.
        let ending = match self.lines.first() {
            Some(line) if line.ends_with(b"\n") && !line.ends_with(b"\r\n") => "\n",
            _ => "\r\n",
        };
        let line = format!("{key} = {value}{ending}").into_bytes();
        if let Some((at, current)) = self.find(setting).pop() {
            if current != value {
                self.lines[at] = line;
            }
            return;
        }
        if let Some(last) = self.lines.last_mut()
            && !last.ends_with(b"\n")
        {
            last.extend_from_slice(ending.as_bytes());
        }
        let header = self.lines.iter().position(
            |line| matches!(Self::read(line), Line::Section(name) if name.eq_ignore_ascii_case(section)),
        );
        match header {
            Some(header) => self.lines.insert(header + 1, line),
            None => {
                let header = format!("[{section}]{ending}").into_bytes();
                self.lines.extend([header, line]);
            }
        }
    }

    /// Also removes the section if nothing else is in it.
    pub fn remove(&mut self, setting: Setting) {
        for (at, _) in self.find(setting).into_iter().rev() {
            self.lines.remove(at);
            let is_header = |line: &Vec<u8>| matches!(Self::read(line), Line::Section(_));
            let is_last = self.lines.get(at).is_none_or(is_header);
            if is_last && at > 0 && is_header(&self.lines[at - 1]) {
                self.lines.remove(at - 1);
            }
        }
    }
}

pub fn cant_read(path: &Path, error: &io::Error) -> String {
    format!(
        "Dolphin's settings in {} couldn't be read: {error}",
        path.display()
    )
}
