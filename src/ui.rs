use super::*;
use std::mem::size_of;
use windows_sys::Win32::{Graphics::Dwm::*, UI::HiDpi::*};

mod paint;
use paint::*;

pub const INPUT: u32 = 101;
pub const OUTPUT: u32 = 102;
pub const OPTIONS: u32 = 103;
pub const COPY: u32 = 104;
pub const VARIANTS: u32 = 105;
pub const GENERAL: u32 = 106;
pub const KEYWORDS: u32 = 107;
pub const HOTKEY: u32 = 108;
pub const STARTUP: u32 = 109;
pub const SELECT_ENABLE: u32 = 110;
pub const SELECT_KEY: u32 = 111;
pub const THEME_0: u32 = 112;
pub const THEME_3: u32 = THEME_0 + 3;
pub const SERVICE: u32 = 116;
pub const TARGET: u32 = 117;
pub const SECRET: u32 = 118;
pub const RULES: u32 = 119;
pub const RESET: u32 = 120;
pub const CANCEL: u32 = 121;
pub const SAVE: u32 = 122;

const WIDTH: i32 = 460;
const BASE: i32 = 54;
const SETTINGS_WIDTH: i32 = 560;
const SETTINGS_HEIGHT: i32 = 426;
const FOOTER: i32 = 373;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn crlf(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\n', "\r\n")
}

pub struct Ui {
    pub hwnd: HWND,
    pub icon: HICON,
    pub settings: Cell<bool>,
    pub expanded: Cell<bool>,
    alternatives: RefCell<Vec<String>>,
    pub api: Cell<usize>,
    pub dpi: Cell<i32>,
    fonts: Cell<Fonts>,
    message: RefCell<(String, bool)>,
    pub theme: Cell<usize>,
    pub keyword_page: Cell<bool>,
    pub recording: Cell<u32>,
    input_rows: Cell<i32>,
    result_rows: Cell<i32>,
}

impl Drop for Ui {
    fn drop(&mut self) {
        unsafe {
            self.fonts.get().dispose();
        }
    }
}

impl Ui {
    pub unsafe fn new(hwnd: HWND, icon: HICON) -> Result<Self, String> {
        let corner = DWMWCP_ROUND;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            std::ptr::from_ref(&corner).cast(),
            size_of::<i32>() as u32,
        );
        let ui = Self {
            hwnd,
            icon,
            settings: Cell::new(false),
            expanded: Cell::new(false),
            alternatives: RefCell::default(),
            api: Cell::new(0),
            dpi: Cell::new(GetDpiForWindow(hwnd) as i32),
            fonts: Cell::default(),
            message: RefCell::default(),
            keyword_page: Cell::default(),
            recording: Cell::default(),
            theme: Cell::default(),
            input_rows: Cell::new(1),
            result_rows: Cell::new(1),
        };
        let themes = config::THEMES;
        for (id, name) in [
            (INPUT, ""),
            (OPTIONS, "设置"),
            (OUTPUT, ""),
            (VARIANTS, "候选译文"),
            (COPY, "复制译文"),
            (GENERAL, "常规"),
            (KEYWORDS, "关键词"),
            (HOTKEY, ""),
            (STARTUP, ""),
            (SELECT_ENABLE, ""),
            (SELECT_KEY, ""),
            (THEME_0, themes[0].1),
            (THEME_0 + 1, themes[1].1),
            (THEME_0 + 2, themes[2].1),
            (THEME_3, themes[3].1),
            (SERVICE, ""),
            (TARGET, ""),
            (SECRET, ""),
            (RESET, "恢复默认"),
            (RULES, ""),
            (CANCEL, "取消"),
            (SAVE, "保存"),
        ] {
            let multi = ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN;
            let (class, style) = match id {
                INPUT => (w!("EDIT"), multi as u32),
                OUTPUT => (w!("EDIT"), (multi | ES_READONLY) as u32 | WS_VSCROLL),
                SECRET => (w!("EDIT"), (ES_PASSWORD | ES_AUTOHSCROLL) as u32),
                RULES => (
                    w!("EDIT"),
                    (multi | ES_AUTOHSCROLL) as u32 | WS_VSCROLL | WS_HSCROLL,
                ),
                _ => (w!("BUTTON"), BS_OWNERDRAW as u32),
            };
            let item = CreateWindowExW(
                0,
                class,
                wide(name).as_ptr(),
                WS_CHILD | WS_TABSTOP | style,
                0,
                0,
                0,
                0,
                hwnd,
                id as _,
                GetModuleHandleW(null()),
                null(),
            );
            if item.is_null() {
                return Err("无法初始化窗口控件".into());
            }
            if id == INPUT {
                SetWindowSubclass(item, Some(input_proc), 1, 0);
                SendMessageW(item, EM_SETLIMITTEXT, 24000, 0);
            } else if id == SECRET {
                SendMessageW(item, EM_SETLIMITTEXT, 2048, 0);
            } else if id == RULES {
                SendMessageW(item, EM_SETLIMITTEXT, 32000, 0);
            } else if id != OUTPUT {
                SetWindowSubclass(item, Some(button_proc), 1, 0);
            }
        }
        Ok(ui)
    }

    pub unsafe fn item(&self, id: u32) -> HWND {
        GetDlgItem(self.hwnd, id as i32)
    }

    pub unsafe fn set(&self, id: u32, value: &str) {
        let item = self.item(id);
        SetWindowTextW(item, wide(value).as_ptr());
        if !matches!(id, INPUT | OUTPUT | SECRET | RULES) {
            InvalidateRect(item, null(), 0);
        }
    }

    pub unsafe fn text(&self, id: u32) -> String {
        let item = self.item(id);
        let n = GetWindowTextLengthW(item);
        if n <= 0 {
            return String::new();
        }
        let mut buf = vec![0; n as usize + 1];
        let len = GetWindowTextW(item, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..len as usize])
    }

    pub unsafe fn message(&self, text: &str, error: bool) {
        let previous = self.message.replace((text.into(), error));
        if !self.settings.get() && previous.0.is_empty() != text.is_empty() {
            self.layout(false);
        }
        InvalidateRect(self.hwnd, null(), 0);
    }

    pub unsafe fn clear_results(&self) -> bool {
        if !self.expanded.replace(false) {
            return false;
        }
        self.set(OUTPUT, "");
        self.alternatives.borrow_mut().clear();
        true
    }

    pub unsafe fn display_results(&self, options: Vec<String>) {
        self.set(OUTPUT, &crlf(&options[0]));
        if options.len() > 1 {
            self.alternatives.replace(options);
        }
        self.expanded.set(true);
        self.layout(false);
    }

    pub unsafe fn choose_result(&self) {
        let current = self.text(OUTPUT);
        let (selected, labels) = {
            let choices = self.alternatives.borrow();
            let selected = choices.iter().position(|s| crlf(s) == current).unwrap_or(0);
            let labels = choices
                .iter()
                .map(|s| {
                    let mut title: String = s
                        .chars()
                        .take(56)
                        .map(|c| if c.is_control() { ' ' } else { c })
                        .collect();
                    if title.len() < s.len() {
                        title.push('…');
                    }
                    title.replace('&', "&&")
                })
                .collect::<Vec<_>>();
            (selected, labels)
        };
        let items = labels.iter().map(String::as_str).collect::<Vec<_>>();
        if let Some(i) = self.dropdown(VARIANTS, &items, selected) {
            let chosen = self.alternatives.borrow().get(i).map(|s| crlf(s));
            if let Some(text) = chosen {
                self.set(OUTPUT, &text);
                self.layout(false);
                self.message(COPY_HINT, false);
            }
        }
        SetFocus(self.item(INPUT));
    }

    fn px(&self, n: i32) -> i32 {
        (n * self.dpi.get() + 48) / 96
    }
    fn rect(&self, x: i32, y: i32, w: i32, h: i32) -> RECT {
        RECT {
            left: self.px(x),
            top: self.px(y),
            right: self.px(x + w),
            bottom: self.px(y + h),
        }
    }
    fn input_height(&self) -> i32 {
        BASE + (self.input_rows.get() - 1) * 26
    }

    fn result_height(&self) -> i32 {
        24 * self.result_rows.get() + 20
    }

    fn main_height(&self) -> i32 {
        self.input_height()
            + if self.expanded.get() {
                self.result_height() + 46
            } else if !self.message.borrow().0.is_empty() {
                32
            } else {
                0
            }
    }

    pub unsafe fn resize_input(&self) {
        let rows = (SendMessageW(self.item(INPUT), EM_GETLINECOUNT, 0, 0) as i32).clamp(1, 4);
        if self.input_rows.replace(rows) != rows {
            self.layout(false);
        }
    }

    pub unsafe fn layout(&self, center: bool) {
        let mut rect = RECT::default();
        GetWindowRect(self.hwnd, &mut rect);
        let monitor = if center {
            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST)
        } else {
            MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST)
        };
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        GetMonitorInfoW(monitor, &mut info);
        let work = info.rcWork;
        if center {
            let (mut x, mut y) = (0, 0);
            if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) == S_OK && x != 0 {
                self.dpi.set(x as i32);
            }
        }
        let settings = self.settings.get();
        let keyword_page = self.keyword_page.get();
        let width = self.px(if settings { SETTINGS_WIDTH } else { WIDTH });
        let height = self.px(if settings {
            SETTINGS_HEIGHT
        } else {
            self.main_height()
        });
        let (x, y) = if center {
            (
                work.left + (work.right - work.left - width) / 2,
                work.top + (work.bottom - work.top - self.px(184)) / 3,
            )
        } else {
            (rect.left + (rect.right - rect.left - width) / 2, rect.top)
        };
        let x = x.min(work.right - width).max(work.left);
        let y = y.min(work.bottom - height).max(work.top);
        SetWindowPos(self.hwnd, HWND_TOPMOST, x, y, width, height, SWP_NOACTIVATE);
        let old = self.fonts.get();
        if self.dpi.get() != old.dpi {
            let fonts = Fonts::new(self);
            for id in INPUT..=SAVE {
                let font = match id {
                    INPUT => fonts.input,
                    OUTPUT => fonts.output,
                    _ => fonts.body,
                };
                SendMessageW(self.item(id), WM_SETFONT, font as usize, 0);
            }
            self.fonts.set(fonts);
            old.dispose();
        }
        let entry = self.input_height();
        let bottom = entry + self.result_height() + 6;
        for (id, x, y, w, h) in [
            (INPUT, 16, 14, WIDTH - 77, entry - 26),
            (OPTIONS, WIDTH - 46, 9, 36, 36),
            (
                OUTPUT,
                16,
                entry + 10,
                WIDTH - 29,
                self.result_height() - 16,
            ),
            (VARIANTS, WIDTH - 200, bottom, 95, 32),
            (COPY, WIDTH - 96, bottom, 84, 32),
            (GENERAL, 366, 14, 82, 32),
            (KEYWORDS, 454, 14, 86, 32),
            (HOTKEY, 120, 70, 186, 32),
            (STARTUP, 448, 70, 86, 32),
            (SELECT_ENABLE, 120, 115, 86, 32),
            (SELECT_KEY, 347, 115, 187, 32),
            (THEME_0, 120, 194, 94, 34),
            (THEME_0 + 1, 226, 194, 94, 34),
            (THEME_0 + 2, 332, 194, 94, 34),
            (THEME_3, 438, 194, 96, 34),
            (SERVICE, 120, 252, 166, 32),
            (TARGET, 368, 252, 166, 32),
            (SECRET, 130, 299, 392, 23),
            (RESET, 444, 64, 96, 31),
            (RULES, 30, 141, 500, 204),
            (CANCEL, 366, FOOTER, 78, 34),
            (SAVE, 452, FOOTER, 88, 34),
        ] {
            let show = match id {
                INPUT | OPTIONS => !settings,
                VARIANTS => !settings && !self.alternatives.borrow().is_empty(),
                OUTPUT | COPY => !settings && self.expanded.get(),
                CANCEL | SAVE | GENERAL | KEYWORDS => settings,
                SECRET => settings && !keyword_page && self.api.get() != 0,
                RULES | RESET => settings && keyword_page,
                _ => settings && !keyword_page,
            };
            let item = self.item(id);
            if show {
                let r = self.rect(x, y, w, h);
                SetWindowPos(
                    item,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                if id == OUTPUT {
                    let lines = SendMessageW(item, EM_GETLINECOUNT, 0, 0);
                    ShowScrollBar(item, SB_VERT, (lines > 5) as i32);
                    let rows = (lines as i32).clamp(1, 5);
                    if self.result_rows.replace(rows) != rows {
                        return self.layout(false);
                    }
                }
            } else {
                ShowWindow(item, SW_HIDE);
            }
        }
        RedrawWindow(
            self.hwnd,
            null(),
            null_mut(),
            RDW_INVALIDATE | RDW_ALLCHILDREN,
        );
    }

    pub unsafe fn dropdown(&self, id: u32, items: &[&str], selected: usize) -> Option<usize> {
        let mut r = RECT::default();
        GetWindowRect(self.item(id), &mut r);
        popup(
            self.hwnd,
            POINT {
                x: r.left,
                y: r.bottom + self.px(4),
            },
            items,
            selected,
        )
    }
}

pub unsafe fn popup(hwnd: HWND, point: POINT, items: &[&str], selected: usize) -> Option<usize> {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return None;
    }
    for (i, title) in items.iter().enumerate() {
        let flags = if title.is_empty() {
            MF_SEPARATOR
        } else if i == selected {
            MF_CHECKED
        } else {
            MF_STRING
        };
        AppendMenuW(menu, flags, i + 1, wide(title).as_ptr());
    }
    let choice = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
        point.x,
        point.y,
        0,
        hwnd,
        null(),
    );
    DestroyMenu(menu);
    (choice > 0).then(|| choice as usize - 1)
}

unsafe extern "system" fn input_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    // The edit control still reports zero text while the IME draws pre-edit
    // text. Erase the placeholder before composition begins, not on commit.
    if msg == WM_IME_STARTCOMPOSITION {
        SetPropW(hwnd, w!("composing"), hwnd);
        RedrawWindow(
            hwnd,
            null(),
            null_mut(),
            RDW_INVALIDATE | RDW_ERASE | RDW_UPDATENOW,
        );
    }
    let result = DefSubclassProc(hwnd, msg, wp, lp);
    if matches!(msg, WM_IME_ENDCOMPOSITION | WM_KILLFOCUS) {
        RemovePropW(hwnd, w!("composing"));
        InvalidateRect(hwnd, null(), 1);
    }
    if msg == WM_PAINT
        && GetPropW(hwnd, w!("composing")).is_null()
        && GetWindowTextLengthW(hwnd) == 0
    {
        APP.with(|app| {
            if let Some(app) = app.get() {
                app.ui.placeholder(hwnd);
            }
        });
    }
    result
}

unsafe extern "system" fn button_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    match msg {
        WM_MOUSEMOVE if GetPropW(hwnd, w!("hover")).is_null() => {
            SetPropW(hwnd, w!("hover"), hwnd);
            let mut track = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut track);
            InvalidateRect(hwnd, null(), 0);
        }
        0x02a3 => {
            // WM_MOUSELEAVE
            RemovePropW(hwnd, w!("hover"));
            InvalidateRect(hwnd, null(), 0);
        }
        WM_SETCURSOR => {
            SetCursor(LoadCursorW(null_mut(), IDC_HAND));
            return 1;
        }
        _ => (),
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}
