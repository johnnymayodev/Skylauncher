use std::cell::{Cell, RefCell};

use super::*;
use crate::test_support::TempDir;

const VERSION: &str = "0.9.8.1";
const RECORDED_AT: u64 = 7;

/// A pretend computer whose programs do what the test says.
struct Pretend {
    dir: TempDir,
    supported: bool,
    installed: Cell<bool>,
    check: Result<(), Trouble>,
    started_at: Cell<u64>,
    download: Result<(), String>,
    genuine: bool,
    /// What running a program as administrator comes to.
    elevated: Result<u32, ElevationError>,
    /// Whether a program really does its job, whatever its exit code says.
    effective: bool,
    ran: RefCell<Vec<(PathBuf, String)>>,
}

impl Pretend {
    fn new() -> Self {
        Self {
            dir: TempDir::new(),
            supported: true,
            installed: Cell::new(false),
            check: Ok(()),
            started_at: Cell::new(1_000),
            download: Ok(()),
            genuine: true,
            elevated: Ok(0),
            effective: true,
            ran: RefCell::default(),
        }
    }

    fn with_driver() -> Self {
        let computer = Self::new();
        computer.installed.set(true);
        computer
    }

    /// Runs setup or removal, and returns its result with the steps it reported.
    fn change(&self, change: Change) -> (Result<PendingRestart, String>, Vec<Step>) {
        let steps = RefCell::new(Vec::new());
        let report = |step| steps.borrow_mut().push(step);
        let result = match change {
            Change::Install => install(self, &report),
            Change::Remove => remove(self, Some(RECORDED_AT), &report),
        };
        (result, steps.into_inner())
    }
}

impl Computer for Pretend {
    fn is_supported(&self) -> bool {
        self.supported
    }

    fn installed(&self) -> Option<Installed> {
        self.installed.get().then(|| Installed {
            version: VERSION.into(),
            uninstaller: "unins000.exe".into(),
            recorded_at: RECORDED_AT,
        })
    }

    fn check(&self) -> Result<(), Trouble> {
        self.check.clone()
    }

    fn started_at(&self) -> u64 {
        self.started_at.get()
    }

    fn now(&self) -> u64 {
        self.started_at.get() + 60
    }

    fn download_installer(&self) -> Result<PathBuf, String> {
        self.download.clone()?;
        let path = self.dir.path().join("installer.exe");
        fs::write(&path, "").unwrap();
        Ok(path)
    }

    fn verify_installer(&self, installer: &Path) -> Result<File, String> {
        if self.genuine {
            Ok(File::open(installer).unwrap())
        } else {
            Err("not genuine".into())
        }
    }

    fn run_elevated(
        &self,
        program: &Path,
        arguments: &str,
        started: &dyn Fn(),
    ) -> Result<u32, ElevationError> {
        self.ran
            .borrow_mut()
            .push((program.into(), arguments.into()));
        match &self.elevated {
            Ok(code) => {
                started();
                if self.effective {
                    self.installed.set(!self.installed.get());
                }
                Ok(*code)
            }
            Err(ElevationError::Refused) => Err(ElevationError::Refused),
            Err(ElevationError::Failed(error)) => Err(ElevationError::Failed(error.clone())),
        }
    }

    fn wait_until_removed(&self) -> bool {
        !self.installed.get()
    }
}

fn ready() -> DriverStatus {
    DriverStatus::Ready {
        version: VERSION.into(),
        removable: true,
    }
}

fn status_of(computer: &Pretend, pending: Option<&PendingRestart>) -> DriverStatus {
    status(computer, pending, Some(RECORDED_AT))
}

#[test]
fn status_without_a_change_under_way() {
    assert_eq!(status_of(&Pretend::new(), None), DriverStatus::NotInstalled);
    assert_eq!(status_of(&Pretend::with_driver(), None), ready());
    let broken = Pretend {
        check: Err(Trouble::Failed("no answer".into())),
        ..Pretend::with_driver()
    };
    assert_eq!(
        status_of(&broken, None),
        DriverStatus::NotResponding {
            version: VERSION.into(),
            reason: "no answer".into(),
            removable: true,
        }
    );
    let elsewhere = Pretend {
        supported: false,
        ..Pretend::new()
    };
    assert_eq!(status_of(&elsewhere, None), DriverStatus::Unsupported);
}

#[test]
fn a_locked_driver_is_told_apart_from_a_broken_one() {
    let locked = Pretend {
        check: Err(Trouble::Locked),
        ..Pretend::with_driver()
    };
    assert_eq!(
        status_of(&locked, None),
        DriverStatus::Locked {
            version: VERSION.into()
        }
    );
}

#[test]
fn a_driver_that_others_may_need_is_never_removed() {
    let locked = Pretend {
        check: Err(Trouble::Locked),
        ..Pretend::with_driver()
    };
    assert!(remove(&locked, Some(RECORDED_AT), &|_| {}).is_err());
    assert!(locked.ran.borrow().is_empty());

    // Never installed by Skylauncher, or replaced by another program since.
    for own in [None, Some(RECORDED_AT - 1)] {
        let computer = Pretend::with_driver();
        assert_eq!(
            status(&computer, None, own),
            DriverStatus::Ready {
                version: VERSION.into(),
                removable: false,
            }
        );
        let error = remove(&computer, own, &|_| {}).unwrap_err();
        assert!(error.starts_with("Another program may need"), "{error}");
        assert!(computer.ran.borrow().is_empty());
        assert!(computer.installed.get());
    }
}

#[test]
fn setup_goes_from_nothing_to_ready_with_one_restart() {
    let computer = Pretend::new();
    let (result, steps) = computer.change(Change::Install);
    let pending = result.unwrap();
    assert_eq!(
        steps,
        [
            Step::Downloading,
            Step::Checking,
            Step::Approval,
            Step::Working
        ]
    );
    let installer = computer.dir.path().join("installer.exe");
    assert!(!installer.exists(), "the installer is cleaned up");
    assert_eq!(
        *computer.ran.borrow(),
        [(installer, installer::ARGUMENTS.into())]
    );

    let waiting = DriverStatus::RestartNeeded {
        change: Change::Install,
    };
    assert_eq!(status_of(&computer, Some(&pending)), waiting);
    // Even a restart right after setup counts.
    computer.started_at.set(computer.now() + 15);
    assert_eq!(status_of(&computer, Some(&pending)), ready());
}

#[test]
fn removal_goes_from_ready_to_nothing_with_one_restart() {
    let computer = Pretend::with_driver();
    let (result, steps) = computer.change(Change::Remove);
    let pending = result.unwrap();
    assert_eq!(steps, [Step::Approval, Step::Working]);
    assert_eq!(computer.ran.borrow()[0].0, Path::new("unins000.exe"));
    assert_eq!(
        status_of(&computer, Some(&pending)),
        DriverStatus::RestartNeeded {
            change: Change::Remove
        }
    );
    computer.started_at.set(5_000);
    assert_eq!(
        status_of(&computer, Some(&pending)),
        DriverStatus::NotInstalled
    );
}

#[test]
fn saying_no_to_the_permission_prompt_changes_nothing() {
    for (change, installed, message) in [
        (Change::Install, false, "Setup was cancelled"),
        (Change::Remove, true, "Removal was cancelled"),
    ] {
        let computer = Pretend {
            elevated: Err(ElevationError::Refused),
            installed: Cell::new(installed),
            ..Pretend::new()
        };
        let (result, steps) = computer.change(change);
        assert!(result.unwrap_err().starts_with(message));
        assert_eq!(steps.last(), Some(&Step::Approval));
        assert_eq!(computer.installed.get(), installed);
    }
}

#[test]
fn an_installer_that_fails_its_checks_never_runs() {
    let offline = Pretend {
        download: Err("offline".into()),
        ..Pretend::new()
    };
    assert_eq!(offline.change(Change::Install).0, Err("offline".into()));
    let fake = Pretend {
        genuine: false,
        ..Pretend::new()
    };
    let (result, steps) = fake.change(Change::Install);
    assert_eq!(result, Err("not genuine".into()));
    assert_eq!(steps, [Step::Downloading, Step::Checking]);
    for computer in [offline, fake] {
        assert!(computer.ran.borrow().is_empty());
    }
}

#[test]
fn programs_that_fail_or_do_nothing_are_reported() {
    let outcomes = [
        (Ok(4), false),
        (Ok(0), false),
        (Err(ElevationError::Failed("blocked".into())), true),
    ];
    for (elevated, effective) in outcomes {
        let computer = Pretend {
            elevated,
            effective,
            ..Pretend::new()
        };
        assert!(computer.change(Change::Install).0.is_err());
        computer.installed.set(true);
        assert!(computer.change(Change::Remove).0.is_err());
    }
}

/// Seen with the real installer: it crashed after its last step, with the driver installed.
#[test]
fn a_crash_after_the_job_is_done_still_leads_to_a_restart() {
    const HEAP_CORRUPTION: u32 = 0xc000_0374;
    for (change, installed) in [(Change::Install, false), (Change::Remove, true)] {
        let computer = Pretend {
            elevated: Ok(HEAP_CORRUPTION),
            installed: Cell::new(installed),
            ..Pretend::new()
        };
        let pending = computer.change(change).0.unwrap();
        assert_eq!(
            status_of(&computer, Some(&pending)),
            DriverStatus::RestartNeeded { change }
        );
    }
}

#[test]
fn nothing_runs_when_there_is_nothing_to_change() {
    let installed = Pretend::with_driver();
    assert!(installed.change(Change::Install).0.is_err());
    let absent = Pretend::new();
    assert!(absent.change(Change::Remove).0.is_err());
    for computer in [installed, absent] {
        assert!(computer.ran.borrow().is_empty());
    }
}

#[test]
fn only_one_change_runs_at_a_time_and_its_steps_are_visible() {
    let changing = DriverChange::default();
    let seen = RefCell::new(Vec::new());
    let notify = || seen.borrow_mut().push(changing.status());
    let result = changing.run(Change::Install, Step::Downloading, notify, |report| {
        let second = changing.run(Change::Remove, Step::Approval, || {}, |_| Ok(()));
        assert!(second.is_err());
        report(Step::Working);
        Err::<(), _>("failed".into())
    });
    assert_eq!(result, Err("failed".into()));
    let at = |step| {
        Some(DriverStatus::Changing {
            change: Change::Install,
            step,
        })
    };
    assert_eq!(*seen.borrow(), [at(Step::Downloading), at(Step::Working)]);
    assert_eq!(changing.status(), None);
}

#[test]
fn status_matches_the_shape_the_frontend_expects() {
    let changing = DriverStatus::Changing {
        change: Change::Install,
        step: Step::Approval,
    };
    assert_eq!(
        serde_json::to_value(changing).unwrap(),
        serde_json::json!({ "state": "changing", "change": "install", "step": "approval" })
    );
    assert_eq!(
        serde_json::to_value(DriverStatus::NotInstalled).unwrap(),
        serde_json::json!({ "state": "notInstalled" })
    );
    assert_eq!(
        serde_json::to_value(ready()).unwrap(),
        serde_json::json!({ "state": "ready", "version": VERSION, "removable": true })
    );
    let locked = DriverStatus::Locked {
        version: VERSION.into(),
    };
    assert_eq!(
        serde_json::to_value(locked).unwrap(),
        serde_json::json!({ "state": "locked", "version": VERSION })
    );
}
