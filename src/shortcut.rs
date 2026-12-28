//! A global Windows key combination or a pair of short, unmodified key taps.
use std::{mem::size_of, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM},
    UI::{
        Input::{KeyboardAndMouse::*, *},
        WindowsAndMessaging::{GetMessageTime, RI_KEY_BREAK},
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    Double(u16),
    Chord(u32, u16),
}

impl Default for Shortcut {
    fn default() -> Self {
        Self::Double(VK_CONTROL)
    }
}

// Stable names independent of the user's keyboard layout. Plus is the chord
// separator, so the numpad + key gets an explicit name.
const MODIFIERS: &[(u32, u16, &str)] = &[
    (MOD_CONTROL, VK_CONTROL, "Ctrl"),
    (MOD_ALT, VK_MENU, "Alt"),
    (MOD_SHIFT, VK_SHIFT, "Shift"),
    (MOD_WIN, VK_LWIN, "Win"),
];

const KEYS: &[(u16, &str)] = &[
    (VK_TAB, "Tab"),
    (VK_RETURN, "Enter"),
    (VK_ESCAPE, "Esc"),
    (VK_SPACE, "Space"),
    (VK_BACK, "Backspace"),
    (VK_DELETE, "Delete"),
    (VK_INSERT, "Insert"),
    (VK_HOME, "Home"),
    (VK_END, "End"),
    (VK_PRIOR, "PageUp"),
    (VK_NEXT, "PageDown"),
    (VK_UP, "Up"),
    (VK_DOWN, "Down"),
    (VK_LEFT, "Left"),
    (VK_RIGHT, "Right"),
    (VK_CAPITAL, "CapsLock"),
    (VK_NUMLOCK, "NumLock"),
    (VK_SCROLL, "ScrollLock"),
    (VK_SNAPSHOT, "PrintScreen"),
    (VK_APPS, "Menu"),
    (VK_OEM_COMMA, ","),
    (VK_OEM_PERIOD, "."),
    (VK_OEM_MINUS, "-"),
    (VK_OEM_PLUS, "="),
    (VK_OEM_1, ";"),
    (VK_OEM_2, "/"),
    (VK_OEM_3, "`"),
    (VK_OEM_4, "["),
    (VK_OEM_5, "\\"),
    (VK_OEM_6, "]"),
    (VK_OEM_7, "'"),
    (VK_OEM_102, "OEM102"),
    (VK_ADD, "NumAdd"),
    (VK_SUBTRACT, "NumSub"),
    (VK_MULTIPLY, "NumMul"),
    (VK_DIVIDE, "NumDiv"),
    (VK_DECIMAL, "NumDot"),
];

fn canonical(vk: u16) -> u16 {
    match vk {
        VK_LCONTROL | VK_RCONTROL => VK_CONTROL,
        VK_LMENU | VK_RMENU => VK_MENU,
        VK_LSHIFT | VK_RSHIFT => VK_SHIFT,
        VK_RWIN => VK_LWIN,
        _ => vk,
    }
}

fn key_name(vk: u16) -> Option<String> {
    match vk {
        VK_A..=VK_Z | VK_0..=VK_9 => Some(char::from(vk as u8).to_string()),
        VK_F1..=VK_F24 => Some(format!("F{}", vk - VK_F1 + 1)),
        VK_NUMPAD0..=VK_NUMPAD9 => Some(format!("Num{}", vk - VK_NUMPAD0)),
        _ => MODIFIERS
            .iter()
            .map(|&(_, key, name)| (key, name))
            .chain(KEYS.iter().copied())
            .find_map(|(key, name)| (key == vk).then(|| name.to_owned())),
    }
}

fn parse_key(name: &str) -> Option<u16> {
    if name.len() == 1 && name.as_bytes()[0].is_ascii_alphanumeric() {
        return Some(name.as_bytes()[0].to_ascii_uppercase().into());
    }
    let upper = name.to_ascii_uppercase();
    if let Some(n) = upper
        .strip_prefix('F')
        .and_then(|s| s.parse::<u16>().ok())
        .filter(|n| (1..=24).contains(n))
    {
        return Some(VK_F1 + n - 1);
    }
    if let Some(n) = upper
        .strip_prefix("NUM")
        .and_then(|s| s.parse::<u16>().ok())
        .filter(|n| *n < 10)
    {
        return Some(VK_NUMPAD0 + n);
    }
    MODIFIERS
        .iter()
        .map(|&(_, key, name)| (key, name))
        .chain(KEYS.iter().copied())
        .find_map(|(key, label)| name.eq_ignore_ascii_case(label).then_some(key))
}

impl Shortcut {
    pub fn from_press(vk: u16, mods: u32) -> Result<Self, String> {
        let key = canonical(vk);
        if key_name(key).is_none() || mods & !(MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_WIN) != 0 {
            return Err(tr!(
                "不支持这个按键，请换一个",
                "Unsupported key. Try another one.",
                "別のキーを選んでください"
            )
            .into());
        }
        if let Some(&(own, _, _)) = MODIFIERS.iter().find(|&&(_, k, _)| k == key) {
            if mods & !own != 0 {
                return Err(tr!(
                    "组合键还需要一个普通按键",
                    "Add a non-modifier key.",
                    "修飾キー以外のキーも押してください"
                )
                .into());
            }
            return Ok(Self::Double(key));
        }
        if mods == 0 {
            Ok(Self::Double(key))
        } else {
            Ok(Self::Chord(mods, key))
        }
    }

    pub fn parse(s: &str) -> Result<Self, String> {
        let invalid = tr!(
            "快捷键格式无效，请重新设置",
            "Invalid shortcut. Set it again.",
            "ショートカットが無効です。再設定してください"
        );
        let (prefix, name) = s.rsplit_once('+').ok_or(invalid)?;
        let key = parse_key(name.trim()).ok_or(invalid)?;
        if prefix.trim().eq_ignore_ascii_case("Double") {
            return Ok(Self::Double(key));
        }
        let mut mods = 0;
        for part in prefix.split('+') {
            let (mask, _, _) = *MODIFIERS
                .iter()
                .find(|(_, _, name)| part.trim().eq_ignore_ascii_case(name))
                .ok_or(invalid)?;
            if mods & mask != 0 {
                return Err(invalid.into());
            }
            mods |= mask;
        }
        match Self::from_press(key, mods)? {
            Self::Double(_) => Err(invalid.into()),
            chord => Ok(chord),
        }
    }

    pub fn serialize(self) -> String {
        match self {
            Self::Double(key) => format!("Double+{}", key_name(key).unwrap_or_default()),
            Self::Chord(mods, key) => {
                let mut s = String::new();
                for &(bit, _, name) in MODIFIERS {
                    if mods & bit != 0 {
                        s.push_str(name);
                        s.push('+');
                    }
                }
                s.push_str(&key_name(key).unwrap_or_default());
                s
            }
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::Double(key) => {
                let name = key_name(key).unwrap_or_default();
                trf!("双击 {name}", "Double-tap {name}", "{name} を 2 回押す")
            }
            Self::Chord(..) => self.serialize().replace('+', " + "),
        }
    }
}

const DOUBLE_MS: u32 = 360;

enum Event {
    Down,
    Up,
    Other,
    Chord { down: bool },
}

// Retain only the trigger key's state and timestamps. Other keys cancel the gesture.
#[derive(Default)]
pub struct Hotkey {
    down: bool,
    pressed_at: Option<u32>,
    last_tap: Option<u32>,
}

impl Hotkey {
    fn set_device(hwnd: HWND, flags: u32) -> bool {
        let device = RAWINPUTDEVICE {
            usUsagePage: 0x01, // Generic desktop
            usUsage: 0x06,     // Keyboard
            dwFlags: flags,
            hwndTarget: hwnd,
        };
        unsafe { RegisterRawInputDevices(&device, 1, size_of::<RAWINPUTDEVICE>() as u32) != 0 }
    }

    pub fn register(hwnd: HWND) -> Result<(), String> {
        if !Self::set_device(hwnd, RIDEV_INPUTSINK) {
            return Err(tr!(
                "双击快捷键注册失败，请从托盘打开翻译窗口",
                "Could not register the shortcut. Open the translator from the system tray.",
                "ショートカットを登録できません。通知領域から翻訳画面を開いてください"
            )
            .into());
        }
        Ok(())
    }

    pub fn unregister() {
        Self::set_device(null_mut(), RIDEV_REMOVE);
    }

    /// # Safety
    /// Pass the current WM_INPUT lParam before calling DefWindowProcW.
    pub unsafe fn input(&mut self, lparam: LPARAM, key: u16) -> bool {
        let mut raw = RAWINPUT::default();
        let mut len = size_of::<RAWINPUT>() as u32;
        let read = GetRawInputData(
            lparam as HRAWINPUT,
            RID_INPUT,
            (&mut raw as *mut RAWINPUT).cast(),
            &mut len,
            size_of::<RAWINPUTHEADER>() as u32,
        );
        if read == u32::MAX || raw.header.dwType != RIM_TYPEKEYBOARD {
            return false;
        }
        let keyboard = raw.data.keyboard;
        if canonical(keyboard.VKey) != key {
            return self.event(Event::Other, 0);
        }
        // A modifier may have been held since before the first tap.
        let chord = [
            VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN, VK_LBUTTON, VK_RBUTTON, VK_MBUTTON,
        ]
        .iter()
        .any(|&vk| canonical(vk) != key && GetAsyncKeyState(vk.into()) < 0);
        let down = keyboard.Flags & RI_KEY_BREAK as u16 == 0;
        let event = if chord {
            Event::Chord { down }
        } else if down {
            Event::Down
        } else {
            Event::Up
        };
        self.event(event, GetMessageTime() as u32)
    }

    fn event(&mut self, event: Event, now: u32) -> bool {
        match event {
            Event::Down if !self.down => {
                self.down = true;
                self.pressed_at = Some(now);
                return false;
            }
            Event::Up => self.down = false,
            _ => {
                // A held key must be released before we can accept a fresh press.
                if let Event::Chord { down } = event {
                    self.down = down;
                }
                self.pressed_at = None;
                self.last_tap = None;
                return false;
            }
        }
        // The 32-bit millisecond message clock wraps every 49.7 days.
        if self
            .pressed_at
            .take()
            .is_none_or(|start| now.wrapping_sub(start) > 300)
        {
            self.last_tap = None;
            return false;
        }
        if self
            .last_tap
            .take()
            .is_some_and(|last| now.wrapping_sub(last) <= DOUBLE_MS)
        {
            return true;
        }
        self.last_tap = Some(now);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Shortcut::*;

    #[test]
    fn configurable_triggers() {
        assert_eq!(Shortcut::default().label(), "双击 Ctrl");
        assert_eq!(
            Shortcut::from_press(VK_RCONTROL, MOD_CONTROL),
            Ok(Shortcut::default())
        );
        assert_eq!(Shortcut::from_press(VK_LSHIFT, 0), Ok(Double(VK_SHIFT)));
        assert_eq!(Shortcut::from_press(VK_A, 0), Ok(Double(VK_A)));
        assert_eq!(Shortcut::parse("Double+t"), Ok(Double(VK_T)));
        assert_eq!(
            Shortcut::parse("Ctrl+Alt+T"),
            Ok(Chord(MOD_CONTROL | MOD_ALT, VK_T))
        );
        assert_eq!(
            Shortcut::parse("Win + shift + F8"),
            Ok(Chord(MOD_WIN | MOD_SHIFT, VK_F8))
        );
        assert_eq!(
            Shortcut::from_press(VK_T, MOD_ALT).unwrap().label(),
            "Alt + T"
        );
        assert_eq!(
            Shortcut::from_press(VK_A, 0).unwrap().serialize(),
            "Double+A"
        );
    }

    #[test]
    fn all_recordable_keys_round_trip() {
        for key in 0..=255 {
            for mods in [0, MOD_CONTROL, MOD_ALT | MOD_WIN | MOD_SHIFT] {
                if let Ok(binding) = Shortcut::from_press(key, mods) {
                    assert_eq!(Shortcut::parse(&binding.serialize()), Ok(binding));
                }
            }
        }
    }

    #[test]
    fn rejects_malformed_or_incomplete_bindings() {
        for bad in [
            "",
            "T",
            "Double",
            "Ctrl+Shift",
            "Ctrl+Ctrl",
            "Ctrl+Ctrl+A",
            "Double+Ctrl+A",
            "Double+F0",
            "Alt+F25",
            "Alt+Num10",
            "Double+Mouse1",
            "Ctrl+",
            "Ctrl++A",
            "xyz+Alt+A",
        ] {
            assert!(Shortcut::parse(bad).is_err(), "{bad}");
        }
        assert!(Shortcut::from_press(VK_SHIFT, MOD_ALT | MOD_SHIFT).is_err());
        assert!(Shortcut::from_press(VK_A, MOD_NOREPEAT).is_err());
    }

    fn tap(key: &mut Hotkey, t: u32) -> bool {
        assert!(!key.event(Event::Down, t));
        key.event(Event::Up, t.wrapping_add(30))
    }

    #[test]
    fn triggers_on_second_release_then_resets() {
        let mut key = Hotkey::default();
        assert!(!tap(&mut key, 0));
        assert!(tap(&mut key, 200));
        assert!(!tap(&mut key, 300));
        assert!(!tap(&mut key, 700));
        assert!(tap(&mut key, 850));
    }

    #[test]
    fn shortcuts_other_keys_and_autorepeat_cancel_a_pending_tap() {
        for interruption in [Event::Other, Event::Down, Event::Chord { down: true }] {
            let mut key = Hotkey::default();
            assert!(!tap(&mut key, 0));
            assert!(!key.event(Event::Down, 100));
            assert!(!key.event(interruption, 120));
            assert!(!key.event(Event::Up, 150));
            assert!(!tap(&mut key, 200));
        }
        let mut key = Hotkey::default();
        assert!(!tap(&mut key, 0));
        assert!(!key.event(Event::Chord { down: true }, 100));
        assert!(!key.event(Event::Chord { down: false }, 140));
        assert!(!tap(&mut key, 200));
    }

    #[test]
    fn ignores_long_holds_and_unpaired_releases() {
        let mut key = Hotkey::default();
        assert!(!key.event(Event::Down, 10));
        assert!(!key.event(Event::Up, 520));
        assert!(!tap(&mut key, 600));
        assert!(!key.event(Event::Up, 720));
    }

    #[test]
    fn handles_wrapping_message_timestamps() {
        let mut key = Hotkey::default();
        assert!(!tap(&mut key, u32::MAX - 100));
        assert!(tap(&mut key, 0));
    }
}
