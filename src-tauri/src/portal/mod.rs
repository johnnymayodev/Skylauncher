//! The Skylauncher portal: a Portal of Power made of software.
//!
//! Games can't tell it from the real thing, because it's plugged in as a USB device.
//! `usbip` offers the device on this computer, and the driver plugs it into Windows.

mod device;
mod figure;
mod usb;
mod usbip;

use std::{
    path::Path,
    sync::{
        Arc, Condvar, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use serde::Serialize;

pub use device::Light;
use device::Portal;
use figure::Figure;
pub use figure::{BLOCK_SIZE, CHARACTER_AT, FIGURE_SIZE, VERSION_AT};

use crate::{
    driver::{self, Attachment},
    figures::figure_id,
    files, lock,
    models::{Base, picture_name},
};

/// Light can fade through many colours a second, so the app is told at most this often.
const NEWS_INTERVAL: Duration = Duration::from_millis(100);
/// How often to check whether the game has gone quiet.
const QUIET_CHECK_INTERVAL: Duration = Duration::from_secs(1);

/// The portal, shared between the app and the game's connection.
#[derive(Default)]
struct SharedPortal {
    portal: Mutex<Portal>,
    attached: AtomicBool,
    has_news: Mutex<bool>,
    news: Condvar,
}

impl SharedPortal {
    fn lock(&self) -> MutexGuard<'_, Portal> {
        lock(&self.portal)
    }

    fn changed(&self) {
        *lock(&self.has_news) = true;
        self.news.notify_all();
    }

    fn set_attached(&self, attached: bool) {
        self.attached.store(attached, Ordering::SeqCst);
        if !attached {
            self.lock().unplugged();
        }
        self.changed();
    }

    /// Also returns now and then while the portal is switched on, because a game that
    /// closes just goes quiet.
    fn wait_for_news(&self) {
        let is_active = self.lock().is_active();
        let has_news = lock(&self.has_news);
        let is_old = |has_news: &mut bool| !*has_news;
        let mut has_news = if is_active {
            self.news
                .wait_timeout_while(has_news, QUIET_CHECK_INTERVAL, is_old)
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .0
        } else {
            self.news
                .wait_while(has_news, is_old)
                .unwrap_or_else(|poisoned| poisoned.into_inner())
        };
        *has_news = false;
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacedFigure {
    slot: usize,
    id: String,
    name: String,
    character: u16,
    /// The name of its picture in `models`, if one was made.
    model: String,
    /// What the real figure stands on, if that's known.
    base: Option<Base>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Connection {
    #[default]
    Unplugged,
    Connecting,
    Connected,
}

/// What the app shows about the portal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalState {
    connection: Connection,
    /// Why it couldn't be plugged in, if that failed.
    problem: Option<String>,
    /// Whether a game is using it.
    in_game: bool,
    /// The colour the game has set, or `None` while it's dark.
    light: Option<Light>,
    figures: Vec<PlacedFigure>,
    save_error: Option<String>,
}

struct Plug {
    attachment: Attachment,
    /// Dropping this cuts the connection.
    _server: usbip::Server,
}

#[derive(Default)]
pub struct PortalService {
    shared: Arc<SharedPortal>,
    plug: Mutex<Option<Plug>>,
    connecting: AtomicBool,
    problem: Mutex<Option<String>>,
}

impl PortalService {
    pub fn state(&self) -> PortalState {
        let connection = if self.connecting.load(Ordering::SeqCst) {
            Connection::Connecting
        } else if self.is_attached() {
            Connection::Connected
        } else {
            Connection::Unplugged
        };
        let problem = lock(&self.problem).clone();
        let portal = self.shared.lock();
        let in_game = portal.is_in_use();
        PortalState {
            connection,
            problem,
            in_game,
            light: Some(portal.light()).filter(|light| in_game && *light != Light::default()),
            figures: portal
                .figures()
                .map(|(slot, figure)| PlacedFigure {
                    slot,
                    id: figure_id(figure.path()),
                    name: files::stem(figure.path()),
                    character: figure.character(),
                    model: picture_name(figure.character(), figure.version()),
                    base: Base::of_figure(figure.character(), figure.version()),
                })
                .collect(),
            save_error: portal.save_error().map(str::to_owned),
        }
    }

    /// Calls `report` whenever what the app shows has changed. Never returns.
    pub fn watch(&self, report: impl Fn(PortalState)) {
        let mut last = None;
        loop {
            self.shared.wait_for_news();
            let state = self.state();
            if last.as_ref() != Some(&state) {
                report(state.clone());
                last = Some(state);
            }
            thread::sleep(NEWS_INTERVAL);
        }
    }

    pub fn place(&self, figure: &Path) -> Result<(), String> {
        self.change(|portal| portal.place(Figure::load(figure.into())?).map(drop))
    }

    pub fn swap(&self, slot: usize, figure: &Path) -> Result<(), String> {
        self.change(|portal| portal.swap(slot, Figure::load(figure.into())?).map(drop))
    }

    pub fn remove(&self, slot: usize) -> Result<(), String> {
        self.change(|portal| portal.remove(slot))
    }

    pub fn has_figure(&self, path: &Path) -> bool {
        self.shared.lock().has_figure(path)
    }

    fn change(&self, change: impl FnOnce(&mut Portal) -> Result<(), String>) -> Result<(), String> {
        let result = change(&mut self.shared.lock());
        self.shared.changed();
        result
    }

    /// Plugs the portal into the computer. Does nothing if it already is. A failure is
    /// also stored as part of the state.
    ///
    /// If the driver is locked, Windows asks for permission in front of `window`. Without
    /// one, plugging in fails instead of surprising the user with a prompt.
    pub fn connect(&self, window: Option<isize>) -> Result<(), String> {
        let mut plug = lock(&self.plug);
        if self.is_attached() {
            return Ok(());
        }
        // Clears away a connection that was cut from the other side.
        *plug = None;
        self.connecting.store(true, Ordering::SeqCst);
        self.shared.changed();
        let result = self.plug_in(window);
        let error = result.as_ref().err().cloned();
        *lock(&self.problem) = error.clone();
        *plug = result.ok();
        self.connecting.store(false, Ordering::SeqCst);
        self.shared.changed();
        match error {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    fn plug_in(&self, window: Option<isize>) -> Result<Plug, String> {
        let server = usbip::Server::start(self.shared.clone())
            .map_err(|error| format!("The portal couldn't be started: {error}"))?;
        Ok(Plug {
            attachment: driver::attach(server.port(), usbip::BUS_ID, window)?,
            _server: server,
        })
    }

    /// Unplugs the portal. Figures stay on it.
    pub fn disconnect(&self) {
        if let Some(plug) = lock(&self.plug).take() {
            driver::detach(&plug.attachment);
        }
        *lock(&self.problem) = None;
        self.shared.changed();
    }

    /// Whether the portal is plugged in, after waiting for any plugging in under way.
    pub fn is_connected(&self) -> bool {
        lock(&self.plug).is_some() && self.is_attached()
    }

    fn is_attached(&self) -> bool {
        self.shared.attached.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests;
