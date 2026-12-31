//! The windows that programs have open.

use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM},
        UI::WindowsAndMessaging::{
            EnumWindows, GWL_EXSTYLE, GetWindowLongW, GetWindowTextW, GetWindowThreadProcessId,
            HWND_NOTOPMOST, HWND_TOPMOST, IsIconic, IsWindowVisible, SW_RESTORE, SWP_NOACTIVATE,
            SWP_NOMOVE, SWP_NOSIZE, SetForegroundWindow, SetWindowPos, ShowWindowAsync,
            WNDENUMPROC, WS_EX_TOOLWINDOW,
        },
    },
    core::BOOL,
};

#[derive(Debug, PartialEq, Eq)]
pub struct Window(HWND);

impl Window {
    pub fn from_handle(handle: isize) -> Self {
        Self(handle as HWND)
    }

    /// Puts the window back in front after a program that ran as administrator. Windows may
    /// not allow giving it the focus then, but it can still go above the other windows.
    pub fn return_to_front(&self) {
        if !self.bring_to_front() {
            self.raise();
        }
    }

    /// Puts the window above the others without giving it the focus.
    fn raise(&self) {
        // Windows ignores a plain request for the top from a program in the background, but
        // not this. The second call keeps the window from staying on top for good.
        for position in [HWND_TOPMOST, HWND_NOTOPMOST] {
            // SAFETY: this takes no pointers, and a window that has closed is only an error.
            unsafe {
                SetWindowPos(
                    self.0,
                    position,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                )
            };
        }
    }

    /// Returns whether Windows allowed it. It does while the user is using Skylauncher.
    pub fn bring_to_front(&self) -> bool {
        // SAFETY: these take no pointers, and a window that has closed is only an error.
        unsafe {
            if IsIconic(self.0) != 0 {
                ShowWindowAsync(self.0, SW_RESTORE);
            }
            SetForegroundWindow(self.0) != 0
        }
    }
}

/// The frontmost window of these processes, which is the one the user used last.
pub fn frontmost(processes: &[u32]) -> Option<Window> {
    find(processes, |window| Some(Window(window)))
}

/// The frontmost window of these processes whose title matches `matches`.
pub fn find_by_title(processes: &[u32], mut matches: impl FnMut(&str) -> bool) -> Option<Window> {
    find(processes, |window| {
        matches(&title(window)).then_some(Window(window))
    })
}

/// The first answer that `look` gives for the title of a window of these processes.
pub fn find_title<T>(processes: &[u32], mut look: impl FnMut(&str) -> Option<T>) -> Option<T> {
    find(processes, |window| look(&title(window)))
}

/// A longer title is cut off, but no real one is.
fn title(window: HWND) -> String {
    let mut text = [0; 1024];
    // Windows keeps other programs' titles itself, so one that hangs doesn't matter.
    // SAFETY: the length is that of `text`, and a window that has closed is only an error.
    let length = unsafe { GetWindowTextW(window, text.as_mut_ptr(), text.len() as i32) };
    String::from_utf16_lossy(&text[..usize::try_from(length).unwrap_or(0)])
}

/// Goes through the windows of these processes from front to back, until `look` has an
/// answer.
fn find<T>(processes: &[u32], look: impl FnMut(HWND) -> Option<T>) -> Option<T> {
    struct Search<'a, T, F> {
        processes: &'a [u32],
        look: F,
        found: Option<T>,
    }

    /// Windows calls this for each window, from front to back, until it returns 0.
    unsafe extern "system" fn visit<T, F: FnMut(HWND) -> Option<T>>(
        window: HWND,
        search: LPARAM,
    ) -> BOOL {
        // SAFETY: this is the `Search` below, which nothing else uses meanwhile.
        let search = unsafe { &mut *(search as *mut Search<T, F>) };
        let mut process = 0;
        // SAFETY: `process` outlives the call, and the others take no pointers.
        let is_match = unsafe {
            GetWindowThreadProcessId(window, &mut process);
            search.processes.contains(&process)
                && IsWindowVisible(window) != 0
                // Tooltips and similar helpers.
                && GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW == 0
        };
        if is_match {
            search.found = (search.look)(window);
        }
        BOOL::from(search.found.is_none())
    }

    fn visitor<T, F: FnMut(HWND) -> Option<T>>(_: &Search<T, F>) -> WNDENUMPROC {
        Some(visit::<T, F>)
    }

    let mut search = Search {
        processes,
        look,
        found: None,
    };
    let visit = visitor(&search);
    // Its result says nothing useful: stopping early counts as a failure too.
    // SAFETY: `visit` gets the `Search` it expects, which outlives the call.
    unsafe { EnumWindows(visit, &raw mut search as LPARAM) };
    search.found
}

#[cfg(test)]
mod tests {
    use std::ptr;

    use windows_sys::{
        Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, SW_SHOWNA, ShowWindow, WS_EX_TOPMOST, WS_POPUP,
        },
        w,
    };

    use super::*;

    /// Makes an empty window that never takes the focus.
    fn window(style: u32, visible: bool) -> HWND {
        // SAFETY: the strings are constants and the other pointers may be null.
        unsafe {
            let window = CreateWindowExW(
                style,
                w!("STATIC"),
                w!("Skylauncher test"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null(),
            );
            assert!(!window.is_null());
            if visible {
                ShowWindow(window, SW_SHOWNA);
            }
            window
        }
    }

    #[test]
    fn finds_the_frontmost_real_window() {
        let own = [std::process::id()];
        let back = window(0, true);
        let front = window(0, true);
        let others = [window(0, false), window(WS_EX_TOOLWINDOW, true)];

        assert_eq!(frontmost(&own), Some(Window(front)));
        assert_eq!(
            find_by_title(&own, |title| title == "Skylauncher test"),
            Some(Window(front))
        );
        assert_eq!(find_by_title(&own, |title| title == "Something else"), None);
        let mut titles = Vec::new();
        let answer = find_title(&own, |title| {
            titles.push(title.to_owned());
            (titles.len() == 2).then_some("found")
        });
        assert_eq!(answer, Some("found"));
        assert_eq!(titles, ["Skylauncher test"; 2]);
        assert_eq!(find_title(&own, |_| None::<()>), None);
        assert_eq!(frontmost(&[]), None);

        Window(back).raise();
        assert_eq!(frontmost(&own), Some(Window(back)));
        // SAFETY: this thread made the window.
        let style = unsafe { GetWindowLongW(back, GWL_EXSTYLE) } as u32;
        assert_eq!(style & WS_EX_TOPMOST, 0, "it stays on top for good");

        // SAFETY: this thread made the windows.
        unsafe { DestroyWindow(front) };
        assert_eq!(frontmost(&own), Some(Window(back)));
        unsafe { DestroyWindow(back) };
        assert_eq!(frontmost(&own), None);
        for other in others {
            unsafe { DestroyWindow(other) };
        }
    }
}
