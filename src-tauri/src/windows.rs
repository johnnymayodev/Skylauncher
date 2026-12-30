//! The windows that programs have open.

use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM},
        UI::WindowsAndMessaging::{
            EnumWindows, GWL_EXSTYLE, GetWindowLongW, GetWindowThreadProcessId, IsIconic,
            IsWindowVisible, SW_RESTORE, SetForegroundWindow, ShowWindowAsync, WS_EX_TOOLWINDOW,
        },
    },
    core::BOOL,
};

#[derive(Debug, PartialEq, Eq)]
pub struct Window(HWND);

impl Window {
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
    struct Search<'a> {
        processes: &'a [u32],
        found: Option<Window>,
    }

    /// Windows calls this for each window, from front to back, until it returns 0.
    unsafe extern "system" fn look(window: HWND, search: LPARAM) -> BOOL {
        // SAFETY: this is the `Search` below, which nothing else uses meanwhile.
        let search = unsafe { &mut *(search as *mut Search) };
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
            search.found = Some(Window(window));
        }
        BOOL::from(!is_match)
    }

    let mut search = Search {
        processes,
        found: None,
    };
    // Its result says nothing useful: stopping early counts as a failure too.
    // SAFETY: `look` gets the `Search` it expects, which outlives the call.
    unsafe { EnumWindows(Some(look), &raw mut search as LPARAM) };
    search.found
}

#[cfg(test)]
mod tests {
    use std::ptr;

    use windows_sys::{
        Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, SW_SHOWNA, ShowWindow, WS_POPUP,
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
        assert_eq!(frontmost(&[]), None);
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
