//! Keeps a minimised window cheap. On every refresh of the screen, 240 times a second on a fast one,
//! GPUI invalidates the window and then goes through a whole frame, seen or not. While the window is
//! minimised this answers those paint messages itself, which halves the work of the main thread;
//! motion and changes wait and are drawn when the window comes back.
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::ValidateRect;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{IsIconic, WM_NCDESTROY, WM_PAINT};

pub fn watch(hwnd: HWND) {
    // SAFETY: `filter` stays valid for the life of the process and removes itself with the window.
    unsafe { SetWindowSubclass(hwnd, Some(filter), 1, 0).ok().ok() };
}

unsafe extern "system" fn filter(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    // SAFETY: called by Windows on the window's own thread with its handle.
    unsafe {
        match message {
            WM_PAINT if IsIconic(hwnd).as_bool() => {
                ValidateRect(Some(hwnd), None).ok().ok();
                return LRESULT(0);
            }
            WM_NCDESTROY => RemoveWindowSubclass(hwnd, Some(filter), id).ok().unwrap_or_default(),
            _ => {}
        }
        DefSubclassProc(hwnd, message, wparam, lparam)
    }
}
