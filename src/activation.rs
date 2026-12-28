//! Window activation for an explicit launcher gesture.
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::HWND,
    System::Threading::{AttachThreadInput, GetCurrentThreadId},
    UI::{
        Controls::EM_SETSEL,
        Input::KeyboardAndMouse::{SetActiveWindow, SetFocus},
        WindowsAndMessaging::*,
    },
};

/// Call on the window thread after laying out the controls. Pass a null input
/// when returning to settings so the current page keeps its own focus.
pub unsafe fn show(hwnd: HWND, input: HWND) {
    let previous = GetForegroundWindow();
    if IsIconic(hwnd) != 0 {
        ShowWindow(hwnd, SW_RESTORE);
    } else if IsWindowVisible(hwnd) == 0 {
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }

    // A double tap received via RIDEV_INPUTSINK can leave the old application
    // in the foreground even though the topmost popup is already visible.
    if GetForegroundWindow() != hwnd {
        SetForegroundWindow(hwnd);
        if GetForegroundWindow() != hwnd {
            activate_from(hwnd, previous);
        }
    }
    if !input.is_null() && GetForegroundWindow() == hwnd && IsWindowVisible(input) != 0 {
        SetFocus(input);
        SendMessageW(input, EM_SETSEL, 0, -1);
    }
}

unsafe fn activate_from(hwnd: HWND, previous: HWND) {
    if previous.is_null() || previous == hwnd || previous != GetForegroundWindow() {
        return;
    }
    let current = GetCurrentThreadId();
    let other = GetWindowThreadProcessId(previous, null_mut());
    if other == 0 || other == current {
        return;
    }
    // Avoid sharing an input queue with an unresponsive window. If the
    // user has switched away in the meantime, leave their new window alone.
    let responsive = SendMessageTimeoutW(
        previous,
        WM_NULL,
        0,
        0,
        SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT | SMTO_BLOCK,
        50,
        null_mut(),
    );
    if responsive == 0 || previous != GetForegroundWindow() {
        return;
    }

    // Only share the queues for a single activation. No synthetic key presses
    // or delayed retries that could interrupt the user's next action.
    if AttachThreadInput(current, other, 1) != 0 {
        if previous == GetForegroundWindow() {
            SetActiveWindow(hwnd);
            SetForegroundWindow(hwnd);
        }
        AttachThreadInput(current, other, 0);
    }
}
