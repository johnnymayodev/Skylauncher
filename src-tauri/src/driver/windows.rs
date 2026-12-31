//! Finding, installing, removing and using usbip-win2 on Windows.

use std::{
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{self, Read},
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        fs::OpenOptionsExt,
        io::AsRawHandle,
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    ptr, thread,
    time::{Duration, Instant, SystemTime},
};

use sha2::{Digest, Sha256};
use windows_sys::{
    Win32::{
        Devices::DeviceAndDriverInstallation::{
            CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CM_Get_Device_Interface_List_SizeW,
            CM_Get_Device_Interface_ListW, CR_SUCCESS,
        },
        Foundation::{
            CloseHandle, ERROR_ACCESS_DENIED, ERROR_CANCELLED, HANDLE, HWND, WAIT_OBJECT_0,
        },
        Security::WinTrust::{
            WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO,
            WTD_CHOICE_FILE, WTD_REVOKE_WHOLECHAIN, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY,
            WTD_UI_NONE, WinVerifyTrust,
        },
        Storage::FileSystem::FILE_SHARE_READ,
        System::{
            Com::{
                COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
            },
            SystemInformation::GetTickCount64,
            Threading::{
                CREATE_NO_WINDOW, GetExitCodeProcess, GetProcessId, INFINITE, WaitForSingleObject,
            },
        },
        UI::{
            Shell::{
                SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
                ShellExecuteExW,
            },
            WindowsAndMessaging::{SHOW_WINDOW_CMD, SW_HIDE, SW_SHOWNORMAL},
        },
    },
    core::GUID,
};
use winreg::{
    RegKey,
    enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY},
};

use super::{Computer, ElevationError, Installed, Trouble, installer};
use crate::{processes, windows::Window};

/// Where Windows lists usbip-win2 among the installed programs.
const UNINSTALL_KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{199505b0-b93d-4521-a8c7-897818e0205a}_is1";

/// What programs open to use the driver: `vhci::GUID_DEVINTERFACE_USB_HOST_CONTROLLER` in
/// its source.
const DRIVER_INTERFACE: GUID = GUID::from_u128(0xb4030c06_dc5f_4fcc_87eb_e5515a0935c0);

/// The portal's USB IDs, as the driver's tool prints them.
const USB_IDS: &str = "1430:0150";

/// The driver's tool normally answers in well under a second.
const TOOL_TIMEOUT: Duration = Duration::from_secs(20);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const REMOVAL_TIMEOUT: Duration = Duration::from_secs(10);
/// How long the processes that an installer or uninstaller leaves behind may take.
const CHILDREN_TIMEOUT: Duration = Duration::from_secs(5 * 60);
/// How long the portal of a Skylauncher that just closed may take to disappear.
const UNPLUG_TIMEOUT: Duration = Duration::from_secs(3);

/// The virtual USB port the portal is plugged into, unless the driver is locked: then only
/// administrators can find that out.
pub struct Attachment(Option<String>);

/// Plugs in the portal that is offered under `bus_id` on a local network port.
///
/// If the driver is locked, Windows asks for permission in front of `window`. Without a
/// window it's an error.
pub fn attach(port: u16, bus_id: &str, window: Option<isize>) -> Result<Attachment, String> {
    let port = port.to_string();
    let arguments = [
        "--tcp-port",
        &port,
        "attach",
        "--remote",
        "127.0.0.1",
        "--bus-id",
        bus_id,
        "--once",
        "--terse",
    ];
    if is_locked() {
        let window = window.ok_or("Windows has to ask for permission to plug in the portal.")?;
        // Only this one command runs as administrator. The driver keeps the connection after
        // it ends, and none of the arguments need quotes.
        let result = shell_execute(
            "runas",
            &usbip()?,
            &arguments.join(" "),
            window,
            SW_HIDE,
            &|| {},
        );
        // The hidden tool gets the focus after the prompt. When it ends, Windows gives the
        // focus to some other program and leaves Skylauncher behind.
        Window::from_handle(window).return_to_front();
        return attached_as_administrator(result).map(|()| Attachment(None));
    }

    let deadline = Instant::now() + UNPLUG_TIMEOUT;
    while tool(&["port"])?.contains(USB_IDS) {
        if Instant::now() > deadline {
            return Err(
                "Another Skylauncher portal is already plugged in. Close any other Skylauncher \
                 window, then try again."
                    .into(),
            );
        }
        thread::sleep(Duration::from_millis(200));
    }
    Ok(Attachment(Some(tool(&arguments)?)))
}

fn attached_as_administrator(result: Result<u32, ElevationError>) -> Result<(), String> {
    match result {
        Ok(0) => Ok(()),
        // What it printed can't be read across the permission prompt.
        Ok(code) => Err(format!(
            "The portal's driver couldn't plug in the portal (exit code: {code}). Try again."
        )),
        Err(ElevationError::Refused) => Err(
            "Plugging in was cancelled at the Windows permission prompt. The portal is still \
             unplugged."
                .into(),
        ),
        Err(ElevationError::Failed(error)) => {
            Err(format!("The portal's driver couldn't be used: {error}"))
        }
    }
}

pub fn detach(attachment: &Attachment) {
    // Without this, or if it fails, closing the connection unplugs the portal anyway.
    if let Some(port) = &attachment.0 {
        let _ = tool(&["detach", "--port", port]);
    }
}

/// Whether only administrators may use the driver. Some programs set it up that way for
/// themselves, and their lock is left alone.
fn is_locked() -> bool {
    // Opened the way the driver's tool does it. The tool only says what went wrong in the
    // user's language.
    let result = driver_interface()
        .map(|interface| OpenOptions::new().read(true).write(true).open(interface));
    matches!(result, Some(Err(error)) if error.raw_os_error() == Some(ERROR_ACCESS_DENIED as i32))
}

/// The path that opens the driver, if it's running.
fn driver_interface() -> Option<OsString> {
    let mut length = 0;
    // SAFETY: both pointers are to values that outlive the call.
    let result = unsafe {
        CM_Get_Device_Interface_List_SizeW(
            &mut length,
            &DRIVER_INTERFACE,
            ptr::null(),
            CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
        )
    };
    if result != CR_SUCCESS {
        return None;
    }
    let mut paths = vec![0; length as usize];
    // SAFETY: `paths` has room for `length` characters.
    let result = unsafe {
        CM_Get_Device_Interface_ListW(
            &DRIVER_INTERFACE,
            ptr::null(),
            paths.as_mut_ptr(),
            length,
            CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
        )
    };
    // Each path ends in zero, and an empty one ends the list.
    let first = paths.split(|&character| character == 0).next()?;
    (result == CR_SUCCESS && !first.is_empty()).then(|| OsString::from_wide(first))
}

/// The driver's command-line tool.
fn usbip() -> Result<PathBuf, String> {
    let folder = install_folder().ok_or("The portal's driver isn't installed.")?;
    Ok(folder.join("usbip.exe"))
}

/// Runs the driver's command-line tool and returns what it printed.
fn tool(arguments: &[&str]) -> Result<String, String> {
    let mut command = Command::new(usbip()?);
    command.args(arguments);
    let output = run(command, TOOL_TIMEOUT)
        .map_err(|error| format!("The portal's driver couldn't be used: {error}"))?;
    answer(&output)
}

/// What the driver's tool printed, or why it failed.
fn answer(output: &Output) -> Result<String, String> {
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_owned();
    if output.status.success() {
        return Ok(text(&output.stdout));
    }
    // Windows ends a program that can't start without printing anything, so the exit
    // code may be the only clue.
    let details = [text(&output.stderr), text(&output.stdout)].join(" ");
    Err(match details.trim() {
        "" => format!("The portal's driver failed ({}).", output.status),
        details => format!(
            "The portal's driver reported a problem ({}): {details}",
            output.status
        ),
    })
}

/// Runs a console program out of sight, and ends it if it takes too long.
fn run(mut command: Command, timeout: Duration) -> io::Result<Output> {
    let mut child = command
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let deadline = Instant::now() + timeout;
    // These programs print a few lines at most, so the pipes can't fill up.
    while child.try_wait()?.is_none() {
        if Instant::now() > deadline {
            child.kill()?;
            child.wait()?;
            return Err(io::Error::new(io::ErrorKind::TimedOut, "it didn't respond"));
        }
        thread::sleep(Duration::from_millis(10));
    }
    child.wait_with_output()
}

fn uninstall_entry() -> io::Result<RegKey> {
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(UNINSTALL_KEY, KEY_READ | KEY_WOW64_64KEY)
}

/// When a registry key was last written. Windows sets it, and an installed program's entry
/// is written once.
fn recorded_at(entry: &RegKey) -> io::Result<u64> {
    let time = entry.query_info()?.last_write_time;
    Ok(u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime))
}

fn install_folder() -> Option<PathBuf> {
    let folder: String = uninstall_entry().ok()?.get_value("InstallLocation").ok()?;
    let folder = PathBuf::from(folder);
    folder.join("usbip.exe").is_file().then_some(folder)
}

/// The program in a command line such as `"C:\Folder\unins000.exe" /LOG`.
fn program_in(command_line: &str) -> PathBuf {
    let command_line = command_line.trim();
    match command_line.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next().unwrap_or_default().into(),
        None => command_line.into(),
    }
}

pub struct ThisComputer {
    /// Where to keep the installer while it's needed.
    pub downloads: PathBuf,
    /// The window that Windows' permission prompt belongs to.
    pub window: isize,
}

impl Computer for ThisComputer {
    fn is_supported(&self) -> bool {
        // There is a driver for ARM too, but it's another installer and it's untested.
        cfg!(target_arch = "x86_64")
    }

    fn installed(&self) -> Option<Installed> {
        install_folder()?;
        let entry = uninstall_entry().ok()?;
        let uninstaller: String = entry.get_value("UninstallString").ok()?;
        Some(Installed {
            version: entry.get_value("DisplayVersion").unwrap_or_default(),
            uninstaller: program_in(&uninstaller),
            recorded_at: recorded_at(&entry).ok()?,
        })
    }

    fn check(&self) -> Result<(), Trouble> {
        tool(&["port"]).map(drop).map_err(|reason| {
            if is_locked() {
                Trouble::Locked
            } else {
                Trouble::Failed(reason)
            }
        })
    }

    fn started_at(&self) -> u64 {
        // SAFETY: it takes nothing and can't fail.
        let running_for = Duration::from_millis(unsafe { GetTickCount64() });
        self.now().saturating_sub(running_for.as_secs())
    }

    fn now(&self) -> u64 {
        SystemTime::UNIX_EPOCH
            .elapsed()
            .map_or(0, |time| time.as_secs())
    }

    fn download_installer(&self) -> Result<PathBuf, String> {
        let installer = self.downloads.join(installer::FILE_NAME);
        // Still here if the user said no to the permission prompt last time.
        if has_pinned_hash(&installer).unwrap_or(false) {
            return Ok(installer);
        }
        let explain = |error: String| format!("The driver couldn't be downloaded: {error}");
        fs::create_dir_all(&self.downloads).map_err(|error| explain(error.to_string()))?;
        // Every supported version of Windows comes with curl.
        let mut command = Command::new(system_program("curl.exe"));
        command
            .args(["--fail", "--location", "--silent", "--show-error"])
            .args(["--proto", "=https", "--connect-timeout", "20", "--output"])
            .arg(&installer)
            .arg(installer::URL);
        let output = run(command, DOWNLOAD_TIMEOUT).map_err(|error| explain(error.to_string()))?;
        if output.status.success() {
            Ok(installer)
        } else {
            let _ = fs::remove_file(&installer);
            let details = String::from_utf8_lossy(&output.stderr);
            Err(explain(format!(
                "{}. Check your internet connection, then try again.",
                details.trim()
            )))
        }
    }

    fn verify_installer(&self, installer: &Path) -> Result<File, String> {
        let result = verify(installer);
        if result.is_err() {
            let _ = fs::remove_file(installer);
        }
        result
    }

    fn run_elevated(
        &self,
        program: &Path,
        arguments: &str,
        started: &dyn Fn(),
    ) -> Result<u32, ElevationError> {
        shell_execute(
            "runas",
            program,
            arguments,
            self.window,
            SW_SHOWNORMAL,
            started,
        )
    }

    fn wait_until_removed(&self) -> bool {
        let deadline = Instant::now() + REMOVAL_TIMEOUT;
        while uninstall_entry().is_ok() {
            if Instant::now() > deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(200));
        }
        true
    }
}

pub fn restart() -> Result<(), String> {
    // Without a delay, Windows lets programs with unsaved work hold up the restart.
    let mut command = Command::new(system_program("shutdown.exe"));
    command.args(["/r", "/t", "0"]);
    match run(command, TOOL_TIMEOUT) {
        Ok(output) if output.status.success() => Ok(()),
        _ => Err("Windows couldn't be restarted. Restart it from the Start menu.".into()),
    }
}

fn system_program(name: &str) -> PathBuf {
    std::env::var_os("SystemRoot")
        .map_or_else(|| r"C:\Windows".into(), PathBuf::from)
        .join("System32")
        .join(name)
}

fn verify(installer: &Path) -> Result<File, String> {
    let unreadable = |error| format!("The driver's installer couldn't be checked: {error}");
    let mut file = open_locked(installer).map_err(unreadable)?;
    if sha256(&mut file).map_err(unreadable)? != installer::SHA256 {
        return Err(
            "The downloaded installer isn't the one Skylauncher expects, so it wasn't run. Try \
             again."
                .into(),
        );
    }
    verify_signature(installer, &file).map_err(|code| {
        format!(
            "Windows couldn't confirm the signature on the driver's installer ({code:#x}), so it \
             wasn't run. Check your internet connection, then try again."
        )
    })?;
    Ok(file)
}

/// Opens a file so that nothing can change, replace or delete it until it's closed.
fn open_locked(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
}

fn has_pinned_hash(path: &Path) -> io::Result<bool> {
    Ok(sha256(&mut open_locked(path)?)? == installer::SHA256)
}

fn sha256(file: &mut File) -> io::Result<String> {
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let length = file.read(&mut buffer)?;
        if length == 0 {
            break;
        }
        hasher.update(&buffer[..length]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn wide(text: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

/// Checks the file's signature and that none of its certificates were revoked. Fails
/// with the Windows error code.
fn verify_signature(path: &Path, file: &File) -> Result<(), i32> {
    let path = wide(path);
    let mut file_info = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: path.as_ptr(),
        hFile: file.as_raw_handle(),
        pgKnownSubject: ptr::null_mut(),
    };
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_WHOLECHAIN,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 {
            pFile: &mut file_info,
        },
        dwStateAction: WTD_STATEACTION_VERIFY,
        ..Default::default()
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let mut call = |data: &mut WINTRUST_DATA| {
        // SAFETY: every pointer in `data` is to a local that outlives this call.
        unsafe { WinVerifyTrust(ptr::null_mut(), &mut action, ptr::from_mut(data).cast()) }
    };
    let result = call(&mut data);
    data.dwStateAction = WTD_STATEACTION_CLOSE;
    call(&mut data);
    if result == 0 { Ok(()) } else { Err(result) }
}

/// Starts a program the way Explorer does and waits for it. This is the only way to get
/// the Windows permission prompt, with the verb `runas`.
fn shell_execute(
    verb: &str,
    program: &Path,
    arguments: &str,
    window: isize,
    show: SHOW_WINDOW_CMD,
    started: &dyn Fn(),
) -> Result<u32, ElevationError> {
    let _com = Com::start();
    let verb = wide(verb);
    let file = wide(program);
    let parameters = wide(arguments);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        // Without `NO_UI`, Windows shows a dialog of its own when a program is missing, and
        // waits for it. The permission prompt isn't affected.
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        hwnd: window as HWND,
        lpVerb: verb.as_ptr(),
        lpFile: file.as_ptr(),
        lpParameters: parameters.as_ptr(),
        nShow: show,
        ..Default::default()
    };
    // SAFETY: the strings end in zero and outlive the call.
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        let error = io::Error::last_os_error();
        return Err(if error.raw_os_error() == Some(ERROR_CANCELLED as i32) {
            ElevationError::Refused
        } else {
            ElevationError::Failed(error.to_string())
        });
    }
    let process = Process(info.hProcess);
    started();
    process
        .wait()
        .and_then(|code| {
            process.wait_for_children(CHILDREN_TIMEOUT)?;
            Ok(code)
        })
        .map_err(|error| ElevationError::Failed(error.to_string()))
}

/// A process. Closes the handle when dropped.
struct Process(HANDLE);

impl Process {
    fn wait(&self) -> io::Result<u32> {
        let mut code = 0;
        // SAFETY: the handle stays open until `self` is dropped.
        let succeeded = unsafe {
            WaitForSingleObject(self.0, INFINITE) == WAIT_OBJECT_0
                && GetExitCodeProcess(self.0, &mut code) != 0
        };
        if succeeded {
            Ok(code)
        } else {
            Err(io::Error::last_os_error())
        }
    }

    /// Waits for the processes this one started. The driver's uninstaller hands over to a
    /// copy of itself, which still deletes the driver after the first process has ended
    /// and the driver has gone from the list of installed programs.
    fn wait_for_children(&self, timeout: Duration) -> io::Result<()> {
        // SAFETY: the handle stays open until `self` is dropped, so Windows can't give the
        // ID to another process in the meantime.
        let id = unsafe { GetProcessId(self.0) };
        if id == 0 {
            return Err(io::Error::last_os_error());
        }
        let deadline = Instant::now() + timeout;
        while has_children(id)? {
            if Instant::now() > deadline {
                return Err(io::Error::new(io::ErrorKind::TimedOut, "it didn't finish"));
            }
            thread::sleep(Duration::from_millis(100));
        }
        Ok(())
    }
}

/// Whether any running process was started by the one with this ID.
fn has_children(id: u32) -> io::Result<bool> {
    Ok(processes::running()?.iter().any(|it| it.parent == id))
}

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: this is the only owner of the handle.
        unsafe { CloseHandle(self.0) };
    }
}

/// `ShellExecuteExW` may need COM on the thread that calls it.
struct Com(bool);

impl Com {
    fn start() -> Self {
        let mode = (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32;
        // SAFETY: a success is paired with `CoUninitialize` on the same thread.
        Self(unsafe { CoInitializeEx(ptr::null(), mode) } >= 0)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: see `start`.
            unsafe { CoUninitialize() };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    fn this_computer(dir: &TempDir) -> ThisComputer {
        ThisComputer {
            downloads: dir.path().into(),
            window: 0,
        }
    }

    #[test]
    fn a_changed_installer_is_refused_and_deleted() {
        let dir = TempDir::new();
        let installer = dir.path().join(installer::FILE_NAME);
        fs::write(&installer, "not the installer").unwrap();
        let error = this_computer(&dir)
            .verify_installer(&installer)
            .unwrap_err();
        assert!(error.contains("isn't the one"), "{error}");
        assert!(!installer.exists());
    }

    #[test]
    fn a_checked_file_cannot_be_swapped() {
        let dir = TempDir::new();
        let path = dir.path().join("installer.exe");
        fs::write(&path, "checked").unwrap();
        let file = open_locked(&path).unwrap();
        assert!(fs::write(&path, "swapped").is_err());
        assert!(fs::remove_file(&path).is_err());
        assert!(fs::rename(&path, dir.path().join("moved.exe")).is_err());
        drop(file);
        assert!(fs::remove_file(&path).is_ok());
    }

    #[test]
    fn signatures_are_checked() {
        let dir = TempDir::new();
        let unsigned = dir.path().join("unsigned.exe");
        fs::write(&unsigned, "MZ").unwrap();
        assert!(verify_signature(&unsigned, &File::open(&unsigned).unwrap()).is_err());
    }

    /// Needs the real installer, which isn't part of the repo:
    /// `SKYLAUNCHER_DRIVER_INSTALLER=<file> cargo test -- --ignored`
    #[test]
    #[ignore = "needs the real installer"]
    fn the_real_installer_passes_both_checks() {
        let installer = std::env::var_os("SKYLAUNCHER_DRIVER_INSTALLER").unwrap();
        verify(Path::new(&installer)).unwrap();
    }

    #[test]
    fn a_failing_tool_is_explained() {
        let answer_to = |arguments: &[&str]| {
            let mut command = Command::new(system_program("cmd.exe"));
            command.arg("/c").args(arguments);
            answer(&run(command, Duration::from_secs(60)).unwrap())
        };
        assert_eq!(answer_to(&["echo", "fine"]), Ok("fine".into()));
        assert_eq!(
            answer_to(&["exit", "3"]),
            Err("The portal's driver failed (exit code: 3).".into())
        );
        let error = answer_to(&["echo", "broken", "&", "exit", "3"]).unwrap_err();
        assert!(
            error.contains("exit code: 3") && error.contains("broken"),
            "{error}"
        );
    }

    #[test]
    fn plugging_in_as_administrator_is_explained_when_it_fails() {
        assert_eq!(attached_as_administrator(Ok(0)), Ok(()));
        for (result, expected) in [
            (Ok(1), "exit code: 1"),
            (Err(ElevationError::Refused), "was cancelled"),
            (Err(ElevationError::Failed("blocked".into())), "blocked"),
        ] {
            let error = attached_as_administrator(result).unwrap_err();
            assert!(error.contains(expected), "{error}");
        }
    }

    #[test]
    fn a_registry_entry_keeps_its_time() {
        let entry = || {
            RegKey::predef(HKEY_LOCAL_MACHINE)
                .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
                .unwrap()
        };
        let time = recorded_at(&entry()).unwrap();
        assert!(time > 0);
        assert_eq!(recorded_at(&entry()).unwrap(), time);
    }

    #[test]
    fn programs_are_waited_for_and_their_exit_code_is_returned() {
        let run = |program: &Path, arguments| {
            let started = std::cell::Cell::new(false);
            let result = shell_execute("open", program, arguments, 0, SW_HIDE, &|| {
                started.set(true);
            });
            (result, started.get())
        };
        let cmd = system_program("cmd.exe");
        assert_eq!(run(&cmd, "/c exit 5"), (Ok(5), true));
        let (result, started) = run(Path::new(r"C:\not\here.exe"), "");
        assert!(matches!(result, Err(ElevationError::Failed(_))));
        assert!(!started);
    }

    /// The driver's uninstaller works this way.
    #[test]
    fn processes_that_outlive_the_program_are_waited_for() {
        let dir = TempDir::new();
        let done = dir.path().join("done");
        let arguments = format!(
            r#"/c start "" /b cmd /c "ping -n 3 127.0.0.1 >nul & echo done> "{}"" & exit 5"#,
            done.display()
        );
        let cmd = system_program("cmd.exe");
        let result = shell_execute("open", &cmd, &arguments, 0, SW_HIDE, &|| {
            assert!(!done.exists());
        });
        assert_eq!(result, Ok(5));
        assert!(done.exists(), "the second process was still busy");
    }

    #[test]
    fn a_program_that_hangs_is_ended() {
        let mut command = Command::new(system_program("ping.exe"));
        command.args(["-n", "30", "127.0.0.1"]);
        let error = run(command, Duration::from_millis(200)).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    }

    #[test]
    fn finds_the_program_in_an_uninstall_command() {
        let expected = Path::new(r"C:\Program Files\USBip\unins000.exe");
        for command in [
            r#""C:\Program Files\USBip\unins000.exe" /LOG"#,
            r"C:\Program Files\USBip\unins000.exe",
        ] {
            assert_eq!(program_in(command), expected);
        }
    }
}
