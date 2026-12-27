//! Read one explicit selection on a worker thread. No simulated Copy, clipboard
//! access, or document-wide text fallback, even when a provider lacks TextPattern.
use windows::Win32::{
    System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_MULTITHREADED,
    },
    UI::Accessibility::{
        CUIAutomation8, IUIAutomation2, IUIAutomationElement, IUIAutomationTextPattern,
        UIA_TextPatternId,
    },
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetAncestor, GetForegroundWindow, GA_ROOT};

const UNSUPPORTED: &str = "此应用无法读取选区，请复制后手动粘贴翻译";
const CHANGED: &str = "焦点已切换，请重新选中文字后再试";
const EMPTY: &str = "请先选中要翻译的文字";
const MAX_UNITS: usize = 12_000;

struct Apartment;

impl Drop for Apartment {
    fn drop(&mut self) {
        // Created only after a successful CoInitializeEx on this worker.
        unsafe { CoUninitialize() };
    }
}

fn check_foreground(window: isize) -> Result<(), String> {
    if window == 0 || unsafe { GetForegroundWindow() } as isize != window {
        return Err(CHANGED.into());
    }
    Ok(())
}

// Some document viewers focus a child of the document exposing TextPattern.
// Walk up only to the enclosing foreground window. Keep the nearest pattern,
// including when its selection is empty, to avoid selecting unrelated content.
unsafe fn focused_pattern(
    uia: &IUIAutomation2,
    focus: &IUIAutomationElement,
    foreground: isize,
) -> Result<IUIAutomationTextPattern, String> {
    let walker = uia.RawViewWalker().map_err(|_| UNSUPPORTED)?;
    let mut element = focus.clone();
    let mut nearest = None;
    for _ in 0..20 {
        if element
            .CurrentIsPassword()
            .map_err(|_| UNSUPPORTED)?
            .as_bool()
        {
            return Err("密码框不支持划词翻译".into());
        }
        if nearest.is_none() {
            nearest = element
                .GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
                .ok();
        }
        let handle = element
            .CurrentNativeWindowHandle()
            .map_err(|_| UNSUPPORTED)?
            .0;
        if !handle.is_null() {
            if GetAncestor(handle, GA_ROOT) as isize != foreground {
                return Err(CHANGED.into());
            }
            if let Some(pattern) = nearest {
                return Ok(pattern);
            }
            if handle as isize == foreground {
                break;
            }
        }
        element = walker.GetParentElement(&element).map_err(|_| UNSUPPORTED)?;
    }
    Err(UNSUPPORTED.into())
}

fn validate(units: &[u16]) -> Result<String, String> {
    if units.len() > MAX_UNITS {
        return Err("选中的文字过长，请分段翻译".into());
    }
    if units.contains(&0) {
        return Err(UNSUPPORTED.into());
    }
    let value = String::from_utf16(units).map_err(|_| UNSUPPORTED)?;
    let value = value.trim();
    if value.is_empty() {
        return Err(EMPTY.into());
    }
    Ok(value.to_owned())
}

/// Pass the foreground HWND captured at the hotkey event, before showing our UI.
pub fn selected_text(foreground: isize) -> Result<String, String> {
    check_foreground(foreground)?;
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED)
            .ok()
            .map_err(|_| UNSUPPORTED)?;
        let _apartment = Apartment;
        let uia: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
            .map_err(|_| UNSUPPORTED)?;
        let _ = uia.SetConnectionTimeout(1500);
        let _ = uia.SetTransactionTimeout(2000);
        let focus = uia.GetFocusedElement().map_err(|_| UNSUPPORTED)?;
        let pattern = focused_pattern(&uia, &focus, foreground)?;
        let ranges = pattern.GetSelection().map_err(|_| UNSUPPORTED)?;
        match ranges.Length().map_err(|_| UNSUPPORTED)? {
            0 => return Err(EMPTY.into()),
            1 => (),
            _ => return Err("请只选择一段连续的文字".into()),
        }
        check_foreground(foreground)?;
        let range = ranges.GetElement(0).map_err(|_| UNSUPPORTED)?;
        // One extra code unit distinguishes an oversized selection from a valid one.
        let text = range
            .GetText((MAX_UNITS + 1) as i32)
            .map_err(|_| UNSUPPORTED)?;
        let current = uia.GetFocusedElement().map_err(|_| CHANGED)?;
        if !uia
            .CompareElements(&focus, &current)
            .map_err(|_| CHANGED)?
            .as_bool()
        {
            return Err(CHANGED.into());
        }
        check_foreground(foreground)?;
        validate(&text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_unicode_and_literal_prefixes() {
        let sample = "  g 早安 🌅\r\n第二行 \n";
        assert_eq!(
            validate(&sample.encode_utf16().collect::<Vec<_>>()).unwrap(),
            sample.trim()
        );
    }

    #[test]
    fn rejects_empty_invalid_and_oversized_selections() {
        for invalid in [&[][..], &[32, 9, 13], &[0xD800], &[65, 0, 66]] {
            assert!(validate(invalid).is_err());
        }
        assert!(validate(&vec![65; MAX_UNITS]).is_ok());
        assert!(validate(&vec![65; MAX_UNITS + 1]).is_err());
    }
}
