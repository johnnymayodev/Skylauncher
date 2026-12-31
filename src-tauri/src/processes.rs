//! The programs running on this computer.

use std::{
    ffi::OsString,
    io,
    os::windows::{
        ffi::OsStringExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::PathBuf,
};

use windows_sys::Win32::{
    Foundation::{ERROR_NO_MORE_FILES, INVALID_HANDLE_VALUE},
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
        Threading::{
            OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        },
    },
};

pub struct RunningProcess {
    pub id: u32,
    /// The process that started it, which may have ended since.
    pub parent: u32,
    /// The program's file name, such as `Dolphin.exe`.
    pub name: String,
}

pub fn running() -> io::Result<Vec<RunningProcess>> {
    // SAFETY: it takes no pointers.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle is open and nothing else closes it.
    let snapshot = unsafe { OwnedHandle::from_raw_handle(snapshot) };
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut processes = Vec::new();
    // SAFETY: the snapshot is open, and `entry` has its size filled in.
    let mut found = unsafe { Process32FirstW(snapshot.as_raw_handle(), &mut entry) } != 0;
    while found {
        let name = entry.szExeFile.split(|&character| character == 0).next();
        processes.push(RunningProcess {
            id: entry.th32ProcessID,
            parent: entry.th32ParentProcessID,
            name: String::from_utf16_lossy(name.unwrap_or_default()),
        });
        // SAFETY: as above.
        found = unsafe { Process32NextW(snapshot.as_raw_handle(), &mut entry) } != 0;
    }
    match io::Error::last_os_error() {
        end if end.raw_os_error() == Some(ERROR_NO_MORE_FILES as i32) => Ok(processes),
        error => Err(error),
    }
}

/// The file a running program was started from.
pub fn path(id: u32) -> io::Result<PathBuf> {
    // SAFETY: it takes no pointers.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id) };
    if process.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle is open and nothing else closes it.
    let process = unsafe { OwnedHandle::from_raw_handle(process) };
    // The longest path Windows allows.
    let mut path = vec![0; 32_768];
    let mut length = path.len() as u32;
    // SAFETY: the process is open, and `length` is the size of `path`.
    let found = unsafe {
        QueryFullProcessImageNameW(
            process.as_raw_handle(),
            PROCESS_NAME_WIN32,
            path.as_mut_ptr(),
            &mut length,
        )
    };
    if found == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(OsString::from_wide(&path[..length as usize]).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_program_is_running() {
        let own = std::env::current_exe().unwrap();
        let name = own.file_name().unwrap().to_str().unwrap();
        let processes = running().unwrap();
        let this = processes.iter().find(|it| it.id == std::process::id());
        assert_eq!(this.unwrap().name, name);
        assert_eq!(
            path(std::process::id()).unwrap().canonicalize().unwrap(),
            own.canonicalize().unwrap()
        );
    }
}
