//! Keeps widget windows on the desktop layer (behind your normal apps), like macOS widgets.
//!
//! How it works: Windows draws the desktop wallpaper and icons in a window called
//! "Progman". We make each widget an "owned" window of Progman. Owned windows always sit
//! just above their owner, so the widgets stay right above the wallpaper, every normal
//! app window covers them, and they stay put when you press Win+D ("show desktop").
//! If anything goes wrong, the widgets still work; they just behave like normal windows.

use tauri::WebviewWindow;

#[cfg(windows)]
mod win {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWLP_HWNDPARENT,
        GWL_EXSTYLE, HWND_BOTTOM, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_SHOWNOACTIVATE, WS_EX_APPWINDOW,
        WS_EX_TOOLWINDOW,
    };

    pub fn hwnd(w: &tauri::WebviewWindow) -> Option<HWND> {
        w.hwnd().ok().map(|h| h.0 as HWND)
    }

    pub fn pin(h: HWND) -> bool {
        let class: Vec<u16> = "Progman".encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: plain Win32 calls on a window handle owned by this process; the class
        // name buffer is NUL-terminated and outlives the call.
        unsafe {
            // Hide from Alt+Tab and the taskbar.
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
            SetWindowLongPtrW(h, GWL_EXSTYLE, (ex | WS_EX_TOOLWINDOW as isize) & !(WS_EX_APPWINDOW as isize));
            let progman = FindWindowW(class.as_ptr(), std::ptr::null());
            if !progman.is_null() {
                SetWindowLongPtrW(h, GWLP_HWNDPARENT, progman as isize);
            }
            SetWindowPos(h, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE);
            !progman.is_null()
        }
    }

    pub fn to_bottom(h: HWND) {
        // SAFETY: see above.
        unsafe {
            SetWindowPos(h, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE);
        }
    }

    pub fn show_no_activate(h: HWND) {
        // SAFETY: see above.
        unsafe {
            ShowWindow(h, SW_SHOWNOACTIVATE);
            SetWindowPos(h, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE);
        }
    }
}

/// Puts the widget on the desktop layer. Returns false if that wasn't possible.
pub fn pin(w: &WebviewWindow) -> bool {
    #[cfg(windows)]
    {
        if let Some(h) = win::hwnd(w) {
            return win::pin(h);
        }
        false
    }
    #[cfg(not(windows))]
    {
        let _ = w;
        false
    }
}

/// Sends a widget back behind the other windows (after you've clicked or typed in it).
pub fn to_bottom(w: &WebviewWindow) {
    #[cfg(windows)]
    {
        if let Some(h) = win::hwnd(w) {
            win::to_bottom(h);
        }
    }
    #[cfg(not(windows))]
    let _ = w;
}

/// Shows a widget without taking the keyboard focus away from what you're doing.
pub fn show_no_activate(w: &WebviewWindow) {
    #[cfg(windows)]
    {
        if let Some(h) = win::hwnd(w) {
            win::show_no_activate(h);
            return;
        }
    }
    let _ = w.show();
}
