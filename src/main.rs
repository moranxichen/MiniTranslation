#![windows_subsystem = "windows"]

#[macro_use]
mod i18n;
mod activation;
mod config;
mod dictionary;
mod query;
mod selection;
mod settings;
mod shortcut;
mod system;
mod translate;
mod ui;

use config::{label, Config};
use query::{Action, LANGUAGES, PROVIDERS};
use shortcut::Shortcut;
use std::{
    cell::{Cell, OnceCell, RefCell},
    ptr::{null, null_mut},
    sync::mpsc::{self, Receiver, Sender},
};
use ui::*;
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
        UI::{
            Controls::*,
            Input::{Ime::*, KeyboardAndMouse::*},
            Shell::*,
            WindowsAndMessaging::*,
        },
    },
};

const KIND: *const u16 = w!("MiniTranslation.Main.v1");
const TRAY: u32 = WM_APP + 1;
const SHOW: u32 = WM_APP + 2;
const READY: u32 = WM_APP + 3;
const TOGGLE: u32 = WM_APP + 4;
const LAUNCH_ID: i32 = 1;
const SELECTION_ID: i32 = 2;
enum Reply {
    Online(u64, &'static str),
    Translated(u64, &'static str, Result<Vec<String>, String>),
    Selection(u64, isize, Result<String, String>),
}

// Only the GUI thread touches windows. Network workers send owned data back through
// a channel, never through a pointer supplied by an external window message.
thread_local! {
    static APP: OnceCell<App> = const { OnceCell::new() };
}

struct App {
    ui: Ui,
    cfg: RefCell<Config>,
    draft: RefCell<Option<settings::Draft>>,
    hotkey: RefCell<shortcut::Hotkey>,
    pending_modifier: Cell<u16>,
    binding_failed: Cell<bool>,
    selecting: Cell<bool>,
    literal: Cell<bool>,
    explorer: u32,
    generation: Cell<u64>,
    loading: Cell<bool>,
    outstanding: Cell<usize>,
    sender: Sender<Reply>,
    receiver: Receiver<Reply>,
}

impl App {
    unsafe fn tray(&self, operation: u32) -> bool {
        let mut icon = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.ui.hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: TRAY,
            hIcon: self.ui.icon,
            ..Default::default()
        };
        let tip = format!(
            "MiniTranslation  ·  {}",
            self.cfg.borrow().keys.launcher.label()
        );
        // NOTIFYICONDATAW is packed on x86. Fill the text in aligned storage.
        let mut buffer = [0u16; 128];
        for (dst, src) in buffer.iter_mut().take(127).zip(tip.encode_utf16()) {
            *dst = src;
        }
        icon.szTip = buffer;
        Shell_NotifyIconW(operation, &icon) != 0
    }

    unsafe fn tray_menu(&self) {
        let mut point = POINT::default();
        GetCursorPos(&mut point);
        let hwnd = self.ui.hwnd;
        SetForegroundWindow(hwnd);
        let startup = system::startup_enabled();
        let selected = if startup { 2 } else { usize::MAX };
        let choice = popup(
            hwnd,
            point,
            &[
                tr!("打开翻译", "Open translator", "翻訳を開く"),
                tr!("设置与关键词", "Settings", "設定"),
                tr!("开机自启动", "Start at sign-in", "ログイン時に起動"),
                "",
                tr!("退出", "Quit", "終了"),
            ],
            selected,
        );
        PostMessageW(hwnd, WM_NULL, 0, 0);
        match choice {
            Some(0) => self.show(),
            Some(1) => {
                self.show();
                self.open_settings();
            }
            Some(2) => match system::set_startup(!startup) {
                Ok(()) => self.sync_startup(!startup),
                Err(e) => alert(&e),
            },
            Some(4) => {
                DestroyWindow(hwnd);
            }
            _ => (),
        }
    }

    unsafe fn show(&self) {
        let ui = &self.ui;
        ui.layout(IsWindowVisible(ui.hwnd) == 0);
        let input = if ui.settings.get() {
            null_mut()
        } else {
            ui.item(INPUT)
        };
        activation::show(ui.hwnd, input);
    }

    unsafe fn hide(&self) {
        self.cancel_recording();
        ShowWindow(self.ui.hwnd, SW_HIDE);
        if !self.ui.settings.get() {
            self.refresh();
        }
    }

    unsafe fn action(&self) -> Action {
        let text = self.ui.text(INPUT);
        let cfg = self.cfg.borrow();
        let provider = PROVIDERS[cfg.provider].0;
        if self.literal.get() {
            query::literal(&text, provider, cfg.target_code())
        } else {
            cfg.rules.resolve(&text, provider, cfg.target_code())
        }
    }

    fn invalidate_requests(&self) {
        self.generation.set(self.generation.get().wrapping_add(1));
        self.loading.set(false);
    }

    unsafe fn refresh(&self) {
        let ui = &self.ui;
        self.invalidate_requests();
        let (hint, error) = match self.action() {
            Action::Web { keyword, url } => {
                let host = url
                    .trim_start_matches("https://")
                    .split(['/', '?', '#'])
                    .next()
                    .unwrap_or("");
                (
                    trf!(
                        "{keyword}    ·    按 Enter 在浏览器中打开 {host}",
                        "{keyword}    ·    Press Enter to open {host}",
                        "{keyword}    ·    Enter で {host} を開く"
                    ),
                    false,
                )
            }
            Action::Translate {
                provider,
                source,
                target,
                text,
            } => {
                if provider == "mymemory" && text.len() > 500 {
                    (
                        trf!(
                            "MyMemory 限 500 字节，当前 {} 字节",
                            "MyMemory limit is 500 bytes. Current size is {} bytes.",
                            "MyMemory は 500 バイトまでです（現在 {} バイト）",
                            text.len()
                        ),
                        true,
                    )
                } else if !self.literal.get() && ui.text(INPUT).trim() != text {
                    (
                        format!(
                            "{}  →  {}     ·     {}",
                            label(LANGUAGES, &source),
                            label(LANGUAGES, &target),
                            label(PROVIDERS, &provider)
                        ),
                        false,
                    )
                } else {
                    (String::new(), false)
                }
            }
            Action::Empty => (String::new(), false),
        };
        let collapsed = ui.clear_results();
        ui.message(&hint, error);
        ui.resize_input();
        if collapsed {
            ui.layout(false);
        }
    }

    unsafe fn request_selection(&self) {
        if !self.cfg.borrow().keys.enabled || self.ui.settings.get() || self.selecting.get() {
            return;
        }
        let foreground = GetForegroundWindow();
        if foreground.is_null() || foreground == self.ui.hwnd {
            return;
        }
        self.invalidate_requests();
        let id = self.generation.get();
        let tx = self.sender.clone();
        let hwnd = self.ui.hwnd as usize;
        let source = foreground as isize;
        // Keep the source application in front until MS UI Automation has read its selection.
        let worker = std::thread::Builder::new().spawn(move || {
            let result = selection::selected_text(source);
            if tx.send(Reply::Selection(id, source, result)).is_ok() {
                PostMessageW(hwnd as HWND, READY, 0, 0);
            }
        });
        self.selecting.set(worker.is_ok());
        if worker.is_err() {
            self.show();
            self.ui.message(
                tr!(
                    "无法启动划词翻译，请重试",
                    "Cannot start selection translation. Try again.",
                    "選択翻訳を開始できません。もう一度お試しください"
                ),
                true,
            );
        }
    }

    unsafe fn selected(&self, id: u64, source: isize, result: Result<String, String>) {
        self.selecting.set(false);
        if id != self.generation.get()
            || self.ui.settings.get()
            || !self.cfg.borrow().keys.enabled
            || GetForegroundWindow() as isize != source
        {
            return;
        }
        self.show();
        match result {
            Ok(text) => {
                self.ui.set(INPUT, &crlf(&text));
                self.literal.set(true);
                self.ui.resize_input();
                SendMessageW(self.ui.item(INPUT), EM_SETSEL, 0, -1);
                self.submit();
            }
            Err(e) => {
                self.ui.set(INPUT, "");
                self.refresh();
                self.ui.message(&e, true);
            }
        }
    }

    unsafe fn submit(&self) {
        if self.loading.get() {
            return;
        }
        let ui = &self.ui;
        let hwnd = ui.hwnd;
        SetFocus(ui.item(INPUT));
        match self.action() {
            Action::Web { url, .. } if !url.is_empty() => {
                if ShellExecuteW(
                    hwnd,
                    w!("open"),
                    wide(&url).as_ptr(),
                    null(),
                    null(),
                    SW_SHOWNORMAL,
                ) as isize
                    <= 32
                {
                    ui.message(
                        tr!(
                            "无法打开网页，请检查默认浏览器",
                            "Cannot open the link. Check your default browser.",
                            "既定のブラウザーを確認してください"
                        ),
                        true,
                    );
                } else {
                    self.hide();
                }
            }
            Action::Translate {
                provider,
                source,
                target,
                text,
            } if !text.is_empty() => {
                if self.outstanding.get() >= 3 {
                    ui.message(
                        tr!(
                            "还有请求在处理，请稍后再试",
                            "Please wait for pending requests.",
                            "処理中です。しばらくお待ちください"
                        ),
                        true,
                    );
                    return;
                }
                self.refresh();
                let id = self.generation.get();
                let sender = self.sender.clone();
                let handle = hwnd as usize;
                let custom = (provider == "custom").then(|| self.cfg.borrow().custom.clone());
                let worker = std::thread::Builder::new().spawn(move || {
                    let notify = |reply| {
                        if sender.send(reply).is_ok() {
                            PostMessageW(handle as HWND, READY, 0, 0);
                        }
                    };
                    // A local hit never needs the fallback provider's credentials.
                    if let Some(choices) = dictionary::lookup(&source, &target, &text) {
                        notify(Reply::Translated(
                            id,
                            label(PROVIDERS, "local"),
                            Ok(choices),
                        ));
                        return;
                    }
                    let name = label(PROVIDERS, &provider);
                    let result = (|| {
                        if let Some(api) = custom {
                            if api.endpoint.is_empty() {
                                return Err(tr!(
                                    "请先在「设置 → 翻译」中填写自定义 API 地址",
                                    "Set a custom URL in Settings → Translation.",
                                    "設定の「翻訳」で API の URL を指定してください"
                                )
                                .into());
                            }
                            let key =
                                system::load_key(&translate::custom_credential(&api.endpoint)?)?;
                            notify(Reply::Online(id, name));
                            return translate::custom(
                                &api.endpoint,
                                &api.template,
                                &api.path,
                                &key,
                                &source,
                                &target,
                                &text,
                            );
                        }
                        let key = if provider == "mymemory" {
                            String::new()
                        } else {
                            let key = system::load_key(&provider)?;
                            if key.is_empty() {
                                return Err(trf!(
                                    "请先在设置中填写 {name} 的 API 密钥",
                                    "Enter your {name} API key in Settings.",
                                    "設定で {name} の API キーを入力してください"
                                ));
                            }
                            key
                        };
                        notify(Reply::Online(id, name));
                        translate::translate(&provider, &key, &source, &target, &text)
                    })();
                    notify(Reply::Translated(id, name, result));
                });
                if worker.is_err() {
                    return ui.message(
                        tr!(
                            "无法启动翻译任务，请稍后再试",
                            "Cannot start translation. Try again.",
                            "翻訳を開始できません。もう一度お試しください"
                        ),
                        true,
                    );
                }
                self.outstanding.set(self.outstanding.get() + 1);
                self.loading.set(true);

                ui.message(tr!("正在查询…", "Looking up…", "検索中…"), false);
            }
            _ => ui.message(
                tr!(
                    "请输入要翻译或查询的内容",
                    "Enter text to translate.",
                    "翻訳するテキストを入力してください"
                ),
                true,
            ),
        }
    }

    unsafe fn receive(&self) {
        let ui = &self.ui;
        while let Ok(reply) = self.receiver.try_recv() {
            let (id, origin, result) = match reply {
                Reply::Online(id, name) => {
                    if id == self.generation.get() {
                        ui.message(
                            &trf!(
                                "正在使用 {name} 翻译…",
                                "Translating with {name}…",
                                "{name} で翻訳中…"
                            ),
                            false,
                        );
                    }
                    continue;
                }
                Reply::Translated(id, name, r) => (id, name, r),
                Reply::Selection(id, source, r) => {
                    self.selected(id, source, r);
                    continue;
                }
            };
            self.outstanding.set(self.outstanding.get() - 1);
            if id != self.generation.get() {
                continue;
            }
            self.loading.set(false);

            match result {
                Ok(options) => ui.display_results(origin, options),
                Err(e) => ui.message(&e, true),
            }
        }
    }

    unsafe fn copy(&self) {
        if !self.ui.expanded.get() {
            return;
        }
        let Some(text) = self.ui.chosen_text() else {
            return;
        };
        match system::copy(self.ui.hwnd, &text) {
            Ok(()) => self.ui.result_hint(true),
            Err(e) => self.ui.message(&e, true),
        }
        SetFocus(self.ui.item(INPUT));
    }

    unsafe fn command(&self, id: u32) {
        match id {
            OPTIONS => self.open_settings(),
            COPY => self.copy(),
            _ => self.settings_click(id),
        }
    }

    // Let the IME consume Enter and Esc first, including intermediate candidates.
    unsafe fn shortcut(&self, msg: &MSG) -> bool {
        if self.record_key(msg) {
            return true;
        }
        if msg.message == WM_LBUTTONDOWN
            && self.ui.recording.get() != 0
            && msg.hwnd != self.ui.item(self.ui.recording.get())
        {
            self.cancel_recording();
        }
        if msg.message != WM_KEYDOWN {
            return false;
        }
        let key = msg.wParam as u16;
        let focus = GetFocus();
        let id = GetDlgCtrlID(focus) as u32;
        let ctrl = GetKeyState(VK_CONTROL.into()) < 0;
        let shift = GetKeyState(VK_SHIFT.into()) < 0;
        if matches!(key, VK_RETURN | VK_ESCAPE | VK_TAB) {
            let ime = ImmGetContext(focus);
            if !ime.is_null() {
                let composing = ImmGetCompositionStringW(ime, GCS_COMPSTR, null_mut(), 0) > 0;
                ImmReleaseContext(focus, ime);
                if composing {
                    return false;
                }
            }
        }
        match key {
            VK_ESCAPE => {
                if self.ui.settings.get() {
                    self.leave_settings();
                } else {
                    self.hide();
                }
            }
            VK_TAB => {
                SetFocus(GetNextDlgTabItem(self.ui.hwnd, focus, shift as i32));
            }
            VK_A if ctrl
                && matches!(
                    id,
                    INPUT | OUTPUT | SECRET | RULES | ENDPOINT | TEMPLATE | RESPONSE_PATH
                ) =>
            {
                SendMessageW(focus, EM_SETSEL, 0, -1);
            }
            VK_RETURN if ctrl && !self.ui.settings.get() => self.copy(),
            VK_RETURN if id == INPUT && !shift => self.submit(),
            VK_RETURN
                if matches!(id, SECRET | ENDPOINT | RESPONSE_PATH)
                    || (matches!(id, RULES | TEMPLATE) && ctrl) =>
            {
                self.settings_click(SAVE)
            }
            VK_RETURN if !matches!(id, INPUT | OUTPUT | RULES | TEMPLATE) && id != 0 => {
                SendMessageW(focus, BM_CLICK, 0, 0);
            }
            VK_OEM_COMMA if ctrl && !self.ui.settings.get() => self.open_settings(),
            VK_Q if ctrl && !self.ui.settings.get() => {
                DestroyWindow(self.ui.hwnd);
            }
            _ => return false,
        }
        true
    }

    unsafe fn event(&self, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        let ui = &self.ui;
        let hwnd = ui.hwnd;
        match msg {
            WM_SETFOCUS => {
                SetFocus(ui.item(if ui.settings.get() {
                    ui.page.get()
                } else {
                    INPUT
                }));
            }
            WM_PAINT => ui.paint(),
            WM_ERASEBKGND => return Some(1),
            WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
                return Some(ui.edit_colors(wp as HDC, lp as HWND))
            }
            WM_DRAWITEM => {
                if lp == 0 {
                    return None;
                }
                ui.button(&*(lp as *const DRAWITEMSTRUCT));
                return Some(1);
            }
            WM_COMMAND => {
                let id = (wp & 0xffff) as u32;
                let action = (wp >> 16) as u32;
                if id == INPUT && action == EN_CHANGE {
                    self.literal.set(false);
                    self.refresh();
                } else if id == ENDPOINT && action == EN_CHANGE {
                    self.endpoint_changed();
                } else if id == ENDPOINT
                    && action == EN_KILLFOCUS
                    && ui.settings.get()
                    && ui.custom()
                    && SendMessageW(ui.item(ENDPOINT), EM_GETMODIFY, 0, 0) != 0
                {
                    SendMessageW(ui.item(ENDPOINT), EM_SETMODIFY, 0, 0);
                    self.load_service_key();
                } else if action == BN_CLICKED && lp != 0 {
                    self.command(id);
                }
            }
            WM_INPUT => {
                if let Shortcut::Double(key) = self.cfg.borrow().keys.launcher {
                    let foreground = GetForegroundWindow() == hwnd;
                    let allow = !foreground
                        || (!ui.settings.get()
                            && matches!(
                                key,
                                VK_CONTROL | VK_SHIFT | VK_MENU | VK_LWIN | VK_F1..=VK_F24
                            ));
                    if allow && self.hotkey.borrow_mut().input(lp, key) {
                        PostMessageW(hwnd, TOGGLE, 0, 0);
                    }
                }
                return None;
            }
            WM_ACTIVATEAPP if wp == 0 => {
                self.hotkey.replace(shortcut::Hotkey::default());
                self.cancel_recording();
                if !ui.settings.get() && IsWindowVisible(hwnd) != 0 {
                    self.hide();
                }
                return None;
            }
            WM_HOTKEY => {
                if ui.recording.get() != 0 {
                    let keys = self.cfg.borrow().keys;
                    self.accept_key(if wp == LAUNCH_ID as usize {
                        keys.launcher
                    } else {
                        keys.selection
                    });
                } else if wp == LAUNCH_ID as usize {
                    PostMessageW(hwnd, TOGGLE, 0, 0);
                } else if wp == SELECTION_ID as usize {
                    self.request_selection();
                }
            }
            TOGGLE => {
                if IsWindowVisible(hwnd) != 0 && GetForegroundWindow() == hwnd {
                    self.hide();
                } else {
                    self.show();
                }
            }
            SHOW => self.show(),
            READY => self.receive(),
            WM_CLOSE => self.hide(),
            WM_ENDSESSION if wp != 0 => {
                DestroyWindow(hwnd);
            }
            WM_DESTROY => {
                self.tray(NIM_DELETE);
                self.unregister_keys();
                PostQuitMessage(0);
            }
            WM_LBUTTONDOWN => {
                SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION as usize, lp);
            }
            WM_DPICHANGED => {
                if lp != 0 {
                    let rect = &*(lp as *const RECT);
                    ui.dpi.set((wp & 0xffff) as i32);
                    SetWindowPos(
                        hwnd,
                        null_mut(),
                        rect.left,
                        rect.top,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                    ui.layout(false);
                }
            }
            TRAY => match lp as u32 {
                WM_LBUTTONUP => self.show(),
                WM_RBUTTONUP => self.tray_menu(),
                _ => (),
            },
            m if m == self.explorer && m != 0 => {
                self.tray(NIM_ADD);
            }
            _ => return None,
        }
        Some(0)
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    APP.with(|app| app.get().and_then(|a| a.event(msg, wp, lp)))
        .unwrap_or_else(|| DefWindowProcW(hwnd, msg, wp, lp))
}

unsafe fn alert(msg: &str) {
    MessageBoxW(
        null_mut(),
        wide(msg).as_ptr(),
        w!("MiniTranslation"),
        MB_ICONWARNING | MB_OK,
    );
}

unsafe fn launch() -> Result<(), String> {
    let background = std::env::args_os().any(|arg| arg == "--background");
    let singleton = CreateMutexW(null(), 0, w!(r"Local\MiniTranslation.Instance.v1"));
    if singleton.is_null() {
        return Err(tr!(
            "无法初始化应用实例",
            "Cannot initialize MiniTranslation.",
            "MiniTranslation を初期化できません"
        )
        .into());
    }
    if GetLastError() == ERROR_ALREADY_EXISTS {
        if !background {
            let hwnd = FindWindowW(KIND, null());
            if !hwnd.is_null() {
                let mut pid = 0;
                GetWindowThreadProcessId(hwnd, &mut pid);
                AllowSetForegroundWindow(pid);
                PostMessageW(hwnd, SHOW, 0, 0);
            }
        }
        return Ok(());
    }
    let instance = GetModuleHandleW(null());
    InitCommonControlsEx(&INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_STANDARD_CLASSES,
    });
    let icon = LoadIconW(instance, 1 as _);
    let class = WNDCLASSW {
        style: CS_DROPSHADOW,
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hIcon: icon,
        lpszClassName: KIND,
        ..Default::default()
    };
    if RegisterClassW(&class) == 0 {
        return Err(tr!(
            "无法注册窗口",
            "Cannot register the window.",
            "ウィンドウを登録できません"
        )
        .into());
    }
    let hwnd = CreateWindowExW(
        WS_EX_APPWINDOW | WS_EX_TOPMOST,
        KIND,
        w!("MiniTranslation"),
        WS_POPUP | WS_CLIPCHILDREN,
        0,
        0,
        0,
        0,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    if hwnd.is_null() {
        return Err(tr!(
            "无法创建翻译窗口",
            "Cannot create the translation window.",
            "翻訳ウィンドウを作成できません"
        )
        .into());
    }
    let (sender, receiver) = mpsc::channel();
    let mut warning = None;
    let cfg = Config::load().unwrap_or_else(|e| {
        warning = Some(trf!(
            "{e}，已使用默认设置",
            "{e}. Using defaults.",
            "{e}。初期設定を使用します"
        ));
        Config::default()
    });
    cfg.language.apply();
    let app = App {
        ui: Ui::new(hwnd, icon)?,
        cfg: RefCell::new(cfg),
        draft: RefCell::default(),
        hotkey: RefCell::default(),
        pending_modifier: Cell::default(),
        binding_failed: Cell::default(),
        selecting: Cell::default(),
        literal: Cell::default(),
        explorer: RegisterWindowMessageW(w!("TaskbarCreated")),
        generation: Cell::new(0),
        loading: Cell::new(false),
        outstanding: Cell::new(0),
        sender,
        receiver,
    };
    APP.with(|slot| {
        let app = slot.get_or_init(|| app);
        app.ui.set_theme(app.cfg.borrow().theme);
        if let Err(err) = app.register_keys(app.cfg.borrow().keys) {
            app.binding_failed.set(true);
            warning = Some(err);
        }
        if !app.tray(NIM_ADD) {
            warning = Some(
                tr!(
                    "托盘图标未能加载，请重新启动程序",
                    "Tray icon unavailable. Restart the app.",
                    "トレイアイコンを表示できません。再起動してください"
                )
                .into(),
            );
        }
        if !background || warning.is_some() {
            app.show();
        }
        if let Some(w) = warning {
            app.ui.message(&w, true);
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if !app.shortcut(&msg) {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    });
    CloseHandle(singleton);
    Ok(())
}

fn main() {
    unsafe {
        if let Err(e) = launch() {
            alert(&e);
        }
    }
}
