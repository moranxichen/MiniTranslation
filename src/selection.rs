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

const MAX_UNITS: usize = 12_000;

fn unsupported() -> &'static str {
    tr!(
        "此应用无法读取选区，请复制后手动粘贴翻译",
        "Can't read the selection here. Copy and paste the text.",
        "選択範囲を読み取れません。コピーして貼り付けてください"
    )
}

fn changed() -> &'static str {
    tr!(
        "焦点已切换，请重新选中文字后再试",
        "Focus changed. Select the text again.",
        "フォーカスが移動しました。もう一度選択してください"
    )
}

fn empty() -> &'static str {
    tr!(
        "请先选中要翻译的文字",
        "Select the text to translate first.",
        "翻訳するテキストを選択してください"
    )
}

struct Apartment;

impl Drop for Apartment {
    fn drop(&mut self) {
        // Created only after a successful CoInitializeEx on this worker.
        unsafe { CoUninitialize() };
    }
}

fn check_foreground(window: isize) -> Result<(), String> {
    if window == 0 || unsafe { GetForegroundWindow() } as isize != window {
        return Err(changed().into());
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
    let walker = uia.RawViewWalker().map_err(|_| unsupported())?;
    let mut element = focus.clone();
    let mut nearest = None;
    for _ in 0..20 {
        if element
            .CurrentIsPassword()
            .map_err(|_| unsupported())?
            .as_bool()
        {
            return Err(tr!(
                "密码框不支持划词翻译",
                "Password fields can't be translated.",
                "パスワード欄の内容は翻訳できません"
            )
            .into());
        }
        if nearest.is_none() {
            nearest = element
                .GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
                .ok();
        }
        let handle = element
            .CurrentNativeWindowHandle()
            .map_err(|_| unsupported())?
            .0;
        if !handle.is_null() {
            if GetAncestor(handle, GA_ROOT) as isize != foreground {
                return Err(changed().into());
            }
            if let Some(pattern) = nearest {
                return Ok(pattern);
            }
            if handle as isize == foreground {
                break;
            }
        }
        element = walker
            .GetParentElement(&element)
            .map_err(|_| unsupported())?;
    }
    Err(unsupported().into())
}

fn validate(units: &[u16]) -> Result<String, String> {
    if units.len() > MAX_UNITS {
        return Err(tr!(
            "选中的文字过长，请分段翻译",
            "Selection too long. Translate a shorter section.",
            "選択範囲が長すぎます。分割して翻訳してください"
        )
        .into());
    }
    if units.contains(&0) {
        return Err(unsupported().into());
    }
    let value = String::from_utf16(units).map_err(|_| unsupported())?;
    let value = value.trim();
    if value.is_empty() {
        return Err(empty().into());
    }
    Ok(value.to_owned())
}

/// Pass the foreground HWND captured at the hotkey event, before showing our UI.
pub fn selected_text(foreground: isize) -> Result<String, String> {
    check_foreground(foreground)?;
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED)
            .ok()
            .map_err(|_| unsupported())?;
        let _apartment = Apartment;
        let uia: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
            .map_err(|_| unsupported())?;
        let _ = uia.SetConnectionTimeout(1500);
        let _ = uia.SetTransactionTimeout(2000);
        let focus = uia.GetFocusedElement().map_err(|_| unsupported())?;
        let pattern = focused_pattern(&uia, &focus, foreground)?;
        let ranges = pattern.GetSelection().map_err(|_| unsupported())?;
        match ranges.Length().map_err(|_| unsupported())? {
            0 => return Err(empty().into()),
            1 => (),
            _ => {
                return Err(tr!(
                    "请只选择一段连续的文字",
                    "Select a single continuous passage.",
                    "連続したテキストを 1 か所だけ選択してください"
                )
                .into())
            }
        }
        check_foreground(foreground)?;
        let range = ranges.GetElement(0).map_err(|_| unsupported())?;
        // One extra code unit distinguishes an oversized selection from a valid one.
        let text = range
            .GetText((MAX_UNITS + 1) as i32)
            .map_err(|_| unsupported())?;
        let current = uia.GetFocusedElement().map_err(|_| changed())?;
        if !uia
            .CompareElements(&focus, &current)
            .map_err(|_| changed())?
            .as_bool()
        {
            return Err(changed().into());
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
