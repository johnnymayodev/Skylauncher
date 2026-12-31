//! The USB driver that lets Skylauncher plug its portal into Windows: usbip-win2.
//!
//! The driver is optional and installed only when the user asks. This file decides what
//! state it's in and what setup and removal involve; `windows` does the real work.

// The rules are the same everywhere, but only Windows carries them out so far.
#![cfg_attr(not(windows), allow(dead_code))]

#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(not(windows), path = "unsupported.rs")]
mod platform;

use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    sync::Mutex,
};

use serde::{Deserialize, Serialize};

use crate::lock;
pub use platform::{Attachment, ThisComputer, attach, detach, restart};

/// The one version Skylauncher installs. The hash is the one GitHub publishes for it.
pub mod installer {
    pub const FILE_NAME: &str = "USBip-0.9.8.1-x64.exe";
    pub const URL: &str =
        "https://github.com/vadimgrn/usbip-win2/releases/download/v.0.9.8.1/USBip-0.9.8.1-x64.exe";
    pub const SHA256: &str = "38cad6d4432b52d5bb9409d9ad03b72fdffc4ada4cd3a48fbeca1a2752a8518a";
    /// Only the driver and its command-line tool, without a restart nobody asked for. The
    /// log goes to the temporary files folder, as `Setup Log <date> #<number>.txt`.
    pub const ARGUMENTS: &str = r#"/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /NOCLOSEAPPLICATIONS /COMPONENTS="main,client" /TASKS="" /LOG"#;
}

const UNINSTALLER_ARGUMENTS: &str = "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Change {
    Install,
    Remove,
}

/// A change that only takes full effect after a restart.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingRestart {
    change: Change,
    /// In seconds since 1970. The computer has restarted once it started later than this.
    changed_at: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    Downloading,
    Checking,
    /// Windows is asking for administrator permission.
    Approval,
    Working,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum DriverStatus {
    /// The portal only works on Windows for now.
    Unsupported,
    NotInstalled,
    Changing {
        change: Change,
        step: Step,
    },
    RestartNeeded {
        change: Change,
    },
    Ready {
        version: String,
        /// Whether Skylauncher may remove it, because it's the one that installed it.
        removable: bool,
    },
    /// Another program lets only administrators use the driver, so Windows has to ask for
    /// permission each time the portal is plugged in.
    Locked {
        version: String,
    },
    /// Installed, but it doesn't answer.
    NotResponding {
        version: String,
        /// What went wrong, written for the user.
        reason: String,
        removable: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub version: String,
    pub uninstaller: PathBuf,
    /// When Windows' list of installed programs got this copy, as Windows counts time. It
    /// tells a copy that Skylauncher installed from one that another program did.
    pub recorded_at: u64,
}

/// Why the driver can't be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Only administrators may use it.
    Locked,
    /// Anything else, written for the user.
    Failed(String),
}

impl Installed {
    /// Whether this is the copy that Skylauncher installed.
    fn is(&self, own: Option<u64>) -> bool {
        own == Some(self.recorded_at)
    }
}

/// Whether Windows may ask the user for administrator permission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prompt {
    Allowed,
    Never,
}

/// Why a program that needs administrator permission didn't finish.
#[derive(Debug, PartialEq, Eq)]
pub enum ElevationError {
    /// The user said no.
    Refused,
    Failed(String),
}

/// What setup needs from the computer. Tests use a pretend one, because the real thing
/// changes drivers.
pub trait Computer {
    fn is_supported(&self) -> bool;
    /// The driver as Windows' list of installed programs has it.
    fn installed(&self) -> Option<Installed>;
    /// Checks that the driver answers.
    fn check(&self) -> Result<(), Trouble>;
    /// When the computer last started, in seconds since 1970.
    fn started_at(&self) -> u64;
    fn now(&self) -> u64;
    /// Gets the installer. The next step checks it, so nothing is assumed about it here.
    fn download_installer(&self) -> Result<PathBuf, String>;
    /// Checks that a file is exactly the pinned installer and properly signed. The file
    /// can't be changed while the result is kept.
    fn verify_installer(&self, installer: &Path) -> Result<File, String>;
    /// Runs a program as administrator, waits for it and any processes it leaves behind,
    /// and returns its exit code. `started` is called once the user has given permission.
    fn run_elevated(
        &self,
        program: &Path,
        arguments: &str,
        started: &dyn Fn(),
    ) -> Result<u32, ElevationError>;
    /// Waits until the driver is gone from the list of installed programs, and returns
    /// whether it went.
    fn wait_until_removed(&self) -> bool;
}

/// Works out the state from what the computer says. `Changing` is not among the results.
/// `own` is when the copy that Skylauncher installed was recorded, if it installed one.
pub fn status(
    computer: &dyn Computer,
    pending: Option<&PendingRestart>,
    own: Option<u64>,
) -> DriverStatus {
    if !computer.is_supported() {
        return DriverStatus::Unsupported;
    }
    if let Some(pending) = pending
        && computer.started_at() <= pending.changed_at
    {
        return DriverStatus::RestartNeeded {
            change: pending.change,
        };
    }
    match computer.installed() {
        None => DriverStatus::NotInstalled,
        Some(installed) => {
            let removable = installed.is(own);
            let version = installed.version;
            match computer.check() {
                Ok(()) => DriverStatus::Ready { version, removable },
                Err(Trouble::Locked) => DriverStatus::Locked { version },
                Err(Trouble::Failed(reason)) => DriverStatus::NotResponding {
                    version,
                    reason,
                    removable,
                },
            }
        }
    }
}

pub fn install(computer: &dyn Computer, report: &dyn Fn(Step)) -> Result<PendingRestart, String> {
    if computer.installed().is_some() {
        return Err("The driver is already installed.".into());
    }
    report(Step::Downloading);
    let installer = computer.download_installer()?;
    report(Step::Checking);
    // Kept until the end, so the checked file is the one that runs.
    let checked = computer.verify_installer(&installer)?;
    report(Step::Approval);
    let result = computer.run_elevated(&installer, installer::ARGUMENTS, &|| {
        report(Step::Working);
    });
    drop(checked);
    if result.is_ok() {
        let _ = fs::remove_file(&installer);
    }
    let code = result.map_err(|error| match error {
        ElevationError::Refused => {
            "Setup was cancelled at the Windows permission prompt. Nothing was installed.".into()
        }
        ElevationError::Failed(error) => format!("The driver's installer couldn't run: {error}"),
    })?;
    // The code alone doesn't tell: this installer can crash after it has installed the
    // driver, and it ends with 0 even if Windows refused the driver. The status after the
    // restart shows whether the driver works.
    if computer.installed().is_none() {
        return Err(format!(
            "The driver couldn't be installed (code {code}). Restart your PC, then try again."
        ));
    }
    Ok(restart_after(computer, Change::Install))
}

/// Removes the copy that Skylauncher installed. The PC has only one copy, shared by every
/// program, so one that came from elsewhere or that another program has locked stays.
pub fn remove(
    computer: &dyn Computer,
    own: Option<u64>,
    report: &dyn Fn(Step),
) -> Result<PendingRestart, String> {
    let installed = computer
        .installed()
        .ok_or("The driver is already gone from this PC.")?;
    if !installed.is(own) || computer.check() == Err(Trouble::Locked) {
        return Err(
            "Another program may need this driver, so Skylauncher won't remove it. You can \
             remove USBip in Windows Settings under Installed apps."
                .into(),
        );
    }
    report(Step::Approval);
    let code = computer
        .run_elevated(&installed.uninstaller, UNINSTALLER_ARGUMENTS, &|| {
            report(Step::Working);
        })
        .map_err(|error| match error {
            ElevationError::Refused => {
                "Removal was cancelled at the Windows permission prompt. The driver is still \
                 installed."
                    .into()
            }
            ElevationError::Failed(error) => {
                format!("The driver's uninstaller couldn't run: {error}")
            }
        })?;
    if !computer.wait_until_removed() {
        return Err(format!(
            "The driver couldn't be removed (code {code}). Restart your PC, then try again, or \
             remove USBip in Windows Settings under Installed apps."
        ));
    }
    Ok(restart_after(computer, Change::Remove))
}

fn restart_after(computer: &dyn Computer, change: Change) -> PendingRestart {
    PendingRestart {
        change,
        changed_at: computer.now(),
    }
}

/// Keeps track of a change under way, so that only one runs at a time and every part of
/// the app sees it.
#[derive(Default)]
pub struct DriverChange(Mutex<Option<(Change, Step)>>);

impl DriverChange {
    pub fn status(&self) -> Option<DriverStatus> {
        lock(&self.0).map(|(change, step)| DriverStatus::Changing { change, step })
    }

    /// Runs `work`, unless another change is already running. `work` is given a function
    /// that says which step it has reached.
    pub fn run<T>(
        &self,
        change: Change,
        first: Step,
        notify: impl Fn(),
        work: impl FnOnce(&dyn Fn(Step)) -> Result<T, String>,
    ) -> Result<T, String> {
        {
            let mut current = lock(&self.0);
            if current.is_some() {
                return Err("The driver is already being changed.".into());
            }
            *current = Some((change, first));
        }
        let _clear = Clear(&self.0);
        notify();
        work(&|step| {
            *lock(&self.0) = Some((change, step));
            notify();
        })
    }
}

/// Marks a change as over however it ends.
struct Clear<'a>(&'a Mutex<Option<(Change, Step)>>);

impl Drop for Clear<'_> {
    fn drop(&mut self) {
        *lock(self.0) = None;
    }
}

#[cfg(test)]
mod tests;
