use super::*;
use std::mem::size_of;
use windows_sys::Win32::{Graphics::Dwm::*, UI::HiDpi::*};

mod paint;
use paint::*;

pub const INPUT: u32 = 101;
pub const OUTPUT: u32 = 102;
pub const OPTIONS: u32 = 103;
pub const COPY: u32 = 104;
pub const DICTIONARIES: u32 = 105;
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
pub const OPEN_FOLDER: u32 = 123;
pub const RESCAN: u32 = 124;
pub const TRANSLATION: u32 = 125;
pub const UI_LANGUAGE: u32 = 126;
pub const ENDPOINT: u32 = 127;
pub const TEMPLATE: u32 = 128;
pub const RESPONSE_PATH: u32 = 129;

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

// Native EDIT positions use UTF-16, including two units for a CRLF.
// Keep the display numbering out of the text copied to the clipboard.
struct Choice {
    start: usize,
    end: usize,
    text: String,
}

#[derive(Default)]
struct Results {
    origin: &'static str,
    choices: Vec<Choice>,
    active: usize,
}

pub struct Ui {
    pub hwnd: HWND,
    pub icon: HICON,
    pub settings: Cell<bool>,
    pub expanded: Cell<bool>,
    results: RefCell<Results>,
    pub api: Cell<usize>,
    pub dpi: Cell<i32>,
    fonts: Cell<Fonts>,
    message: RefCell<(String, bool)>,
    pub theme: Cell<usize>,
    pub page: Cell<u32>,
    pub dictionary_counts: Cell<(u32, u32)>,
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
            results: RefCell::default(),
            api: Cell::new(0),
            dpi: Cell::new(GetDpiForWindow(hwnd) as i32),
            fonts: Cell::default(),
            message: RefCell::default(),
            page: Cell::new(GENERAL),
            dictionary_counts: Cell::default(),
            recording: Cell::default(),
            theme: Cell::default(),
            input_rows: Cell::new(1),
            result_rows: Cell::new(1),
        };
        // Creation order is also the native Tab order on each settings page.
        for id in [
            INPUT,
            OPTIONS,
            OUTPUT,
            COPY,
            GENERAL,
            TRANSLATION,
            KEYWORDS,
            DICTIONARIES,
            UI_LANGUAGE,
            STARTUP,
            THEME_0,
            THEME_0 + 1,
            THEME_0 + 2,
            THEME_3,
            HOTKEY,
            SELECT_ENABLE,
            SELECT_KEY,
            SERVICE,
            TARGET,
            ENDPOINT,
            SECRET,
            TEMPLATE,
            RESPONSE_PATH,
            RESET,
            RULES,
            OPEN_FOLDER,
            RESCAN,
            CANCEL,
            SAVE,
        ] {
            let multi = ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN;
            let (class, style) = match id {
                INPUT => (w!("EDIT"), multi as u32),
                OUTPUT => (w!("EDIT"), (multi | ES_READONLY) as u32 | WS_VSCROLL),
                SECRET => (w!("EDIT"), (ES_PASSWORD | ES_AUTOHSCROLL) as u32),
                ENDPOINT | RESPONSE_PATH => (w!("EDIT"), ES_AUTOHSCROLL as u32),
                TEMPLATE => (w!("EDIT"), multi as u32 | WS_VSCROLL),
                RULES => (
                    w!("EDIT"),
                    (multi | ES_AUTOHSCROLL) as u32 | WS_VSCROLL | WS_HSCROLL,
                ),
                _ => (w!("BUTTON"), BS_OWNERDRAW as u32),
            };
            let item = CreateWindowExW(
                0,
                class,
                w!(""),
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
                return Err(tr!(
                    "无法初始化窗口控件",
                    "Cannot initialize controls.",
                    "コントロールを初期化できません"
                )
                .into());
            }
            if id == INPUT {
                SetWindowSubclass(item, Some(input_proc), 1, 0);
                SendMessageW(item, EM_SETLIMITTEXT, 24000, 0);
            } else if id == OUTPUT {
                SetWindowSubclass(item, Some(result_proc), 1, 0);
            } else if matches!(id, SECRET | ENDPOINT | RESPONSE_PATH) {
                SendMessageW(item, EM_SETLIMITTEXT, 2048, 0);
            } else if matches!(id, RULES | TEMPLATE) {
                SendMessageW(item, EM_SETLIMITTEXT, 32000, 0);
            } else {
                SetWindowSubclass(item, Some(button_proc), 1, 0);
            }
        }
        ui.localize();
        Ok(ui)
    }

    pub unsafe fn localize(&self) {
        // Pick the matching Windows UI font on the next layout.
        let mut fonts = self.fonts.get();
        fonts.dpi = 0;
        self.fonts.set(fonts);
        for (id, caption) in [
            (OPTIONS, tr!("设置", "Settings", "設定")),
            (GENERAL, tr!("常规", "General", "一般")),
            (TRANSLATION, tr!("翻译", "Translation", "翻訳")),
            (KEYWORDS, tr!("关键词", "Keywords", "キーワード")),
            (DICTIONARIES, tr!("词库", "Dictionary", "辞書")),
            (UI_LANGUAGE, i18n::current().name()),
            (RESET, tr!("恢复默认", "Reset", "初期値に戻す")),
            (
                OPEN_FOLDER,
                tr!("打开词库目录", "Open folder", "フォルダーを開く"),
            ),
            (RESCAN, tr!("刷新", "Refresh", "更新")),
            (CANCEL, tr!("取消", "Cancel", "キャンセル")),
            (SAVE, tr!("保存", "Save", "保存")),
        ] {
            self.set(id, caption);
        }
        for (i, theme) in config::THEMES.iter().enumerate() {
            self.set(THEME_0 + i as u32, label(config::THEMES, theme.0));
        }
        for (id, cue) in [
            (ENDPOINT, "https://example.com/translate"),
            (
                RESPONSE_PATH,
                tr!(
                    "留空自动识别，例如 data.0.text",
                    "Auto if blank, e.g. data.0.text",
                    "空欄で自動判別（例 data.0.text）"
                ),
            ),
        ] {
            SendMessageW(
                self.item(id),
                EM_SETCUEBANNER,
                0,
                wide(cue).as_ptr() as isize,
            );
        }
    }

    pub unsafe fn item(&self, id: u32) -> HWND {
        GetDlgItem(self.hwnd, id as i32)
    }

    pub unsafe fn set(&self, id: u32, value: &str) {
        let item = self.item(id);
        SetWindowTextW(item, wide(value).as_ptr());
        if !matches!(
            id,
            INPUT | OUTPUT | SECRET | RULES | ENDPOINT | TEMPLATE | RESPONSE_PATH
        ) {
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
        if !self.settings.get() && !self.expanded.get() && previous.0.is_empty() != text.is_empty()
        {
            self.layout(false);
        }
        InvalidateRect(self.hwnd, null(), 0);
    }

    pub unsafe fn clear_results(&self) -> bool {
        if !self.expanded.replace(false) {
            return false;
        }
        self.set(OUTPUT, "");
        self.results.replace(Results::default());
        true
    }

    pub unsafe fn display_results(&self, origin: &'static str, options: Vec<String>) {
        let numbered = options.len() > 1;
        let mut choices = Vec::with_capacity(options.len());
        let mut display = String::new();
        let mut pos = 0;
        for (i, text) in options.into_iter().enumerate() {
            if i > 0 {
                display.push_str("\r\n");
                pos += 2;
            }
            if numbered {
                let label = format!("{}.  ", i + 1);
                pos += label.len();
                display.push_str(&label);
            }
            let text = crlf(&text);
            display.push_str(&text);
            let end = pos + text.encode_utf16().count();
            choices.push(Choice {
                start: pos,
                end,
                text,
            });
            pos = end;
        }
        self.results.replace(Results {
            origin,
            choices,
            active: 0,
        });
        self.set(OUTPUT, &display);
        self.expanded.set(true);
        self.result_hint(false);
        self.layout(false);
    }

    pub unsafe fn result_hint(&self, copied: bool) {
        let (origin, count, active) = {
            let r = self.results.borrow();
            (r.origin, r.choices.len(), r.active + 1)
        };
        let hint = if count > 1 {
            self.set(
                COPY,
                &trf!(
                    "复制第 {active} 条",
                    "Copy #{active}",
                    "{active} 件目をコピー"
                ),
            );
            if copied {
                trf!(
                    "已复制第 {active} 条",
                    "Copied #{active}",
                    "{active} 件目をコピーしました"
                )
            } else {
                trf!(
                    "共 {count} 条，单击任一条复制",
                    "{count} results · Click one to copy",
                    "{count} 件・クリックでコピー"
                )
            }
        } else {
            self.set(COPY, tr!("复制译文", "Copy", "コピー"));
            if copied {
                tr!("已复制译文", "Copied", "コピーしました").into()
            } else {
                tr!(
                    "单击译文或按 Ctrl + Enter 复制",
                    "Click or Ctrl + Enter to copy",
                    "クリックか Ctrl + Enter でコピー"
                )
                .into()
            }
        };
        self.message(&format!("{origin}    ·    {hint}"), false);
    }

    pub fn chosen_text(&self) -> Option<String> {
        let r = self.results.borrow();
        r.choices.get(r.active).map(|c| c.text.clone())
    }

    unsafe fn select_at_caret(&self) -> bool {
        let output = self.item(OUTPUT);
        let (mut from, mut to) = (0u32, 0u32);
        SendMessageW(
            output,
            EM_GETSEL,
            std::ptr::from_mut(&mut from) as usize,
            std::ptr::from_mut(&mut to) as isize,
        );
        // Preserve drag selection for Ctrl+C.
        if from != to {
            return false;
        }
        let (start, end) = {
            let mut results = self.results.borrow_mut();
            let Some(i) = results
                .choices
                .iter()
                .position(|choice| choice.end >= from as usize)
            else {
                return false;
            };
            results.active = i;
            let choice = &results.choices[i];
            (choice.start, choice.end)
        };
        SendMessageW(output, EM_SETSEL, start, end as isize);
        true
    }

    pub fn custom(&self) -> bool {
        PROVIDERS[self.api.get()].0 == "custom"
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
        let page = self.page.get();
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
            for id in INPUT..=RESPONSE_PATH {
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
            (COPY, WIDTH - 112, bottom, 100, 32),
            (GENERAL, 188, 14, 76, 32),
            (TRANSLATION, 267, 14, 94, 32),
            (KEYWORDS, 364, 14, 84, 32),
            (DICTIONARIES, 451, 14, 89, 32),
            (UI_LANGUAGE, 128, 72, 176, 32),
            (STARTUP, 454, 72, 86, 32),
            (THEME_0, 128, 120, 97, 34),
            (THEME_0 + 1, 233, 120, 97, 34),
            (THEME_0 + 2, 338, 120, 97, 34),
            (THEME_3, 443, 120, 97, 34),
            (HOTKEY, 128, 188, 194, 32),
            (SELECT_ENABLE, 128, 260, 86, 32),
            (SELECT_KEY, 346, 260, 194, 32),
            (SERVICE, 128, 70, 170, 32),
            (TARGET, 378, 70, 162, 32),
            (ENDPOINT, 137, 120, 392, 23),
            (SECRET, 137, if self.custom() { 162 } else { 120 }, 392, 23),
            (TEMPLATE, 137, 204, 395, 60),
            (RESPONSE_PATH, 137, 284, 392, 23),
            (RESET, 444, 64, 96, 31),
            (RULES, 30, 141, 500, 204),
            (OPEN_FOLDER, 20, 306, 132, 34),
            (RESCAN, 162, 306, 80, 34),
            (CANCEL, 366, FOOTER, 78, 34),
            (SAVE, 452, FOOTER, 88, 34),
        ] {
            let show = match id {
                INPUT | OPTIONS => !settings,
                OUTPUT | COPY => !settings && self.expanded.get(),
                CANCEL | SAVE | GENERAL | TRANSLATION | KEYWORDS | DICTIONARIES => settings,
                SERVICE | TARGET => settings && page == TRANSLATION,
                SECRET => settings && page == TRANSLATION && self.api.get() != 0,
                ENDPOINT | TEMPLATE | RESPONSE_PATH => {
                    settings && page == TRANSLATION && self.custom()
                }
                RULES | RESET => settings && page == KEYWORDS,
                OPEN_FOLDER | RESCAN => settings && page == DICTIONARIES,
                _ => settings && page == GENERAL,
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
                    let max_rows = if self.results.borrow().choices.len() > 1 {
                        10
                    } else {
                        5
                    };
                    ShowScrollBar(item, SB_VERT, (lines > max_rows) as i32);
                    let rows = lines.clamp(1, max_rows) as i32;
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

unsafe extern "system" fn result_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    let result = DefSubclassProc(hwnd, msg, wp, lp);
    if msg == WM_LBUTTONUP {
        APP.with(|slot| {
            if let Some(app) = slot.get() {
                if app.ui.select_at_caret() {
                    app.copy();
                }
            }
        });
    }
    result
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
