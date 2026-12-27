use super::*;
use config::{Keys, THEMES};
use query::{Rules, DEFAULT_RULES};
use shortcut::{Hotkey, Shortcut};

pub struct Draft {
    keys: Keys,
    startup: bool,
    target: usize,
    secrets: Vec<Option<String>>,
}

fn is_modifier(key: u16) -> bool {
    matches!(key, VK_CONTROL | VK_MENU | VK_SHIFT | VK_LWIN | VK_RWIN)
}

unsafe fn modifiers() -> u32 {
    [
        (VK_CONTROL, MOD_CONTROL),
        (VK_MENU, MOD_ALT),
        (VK_SHIFT, MOD_SHIFT),
        (VK_LWIN, MOD_WIN),
        (VK_RWIN, MOD_WIN),
    ]
    .iter()
    .fold(0, |mask, &(key, bit)| {
        if GetKeyState(key as i32) < 0 {
            mask | bit
        } else {
            mask
        }
    })
}

impl App {
    pub unsafe fn register_keys(&self, keys: Keys) -> Result<(), String> {
        keys.validate()?;
        let register = |id, key: Shortcut| -> Result<(), String> {
            match key {
                Shortcut::Double(_) => Hotkey::register(self.ui.hwnd),
                Shortcut::Chord(mods, vk) => {
                    if RegisterHotKey(self.ui.hwnd, id, mods | MOD_NOREPEAT, vk.into()) == 0 {
                        return Err(format!(
                            "{} 已被占用或系统保留，请换一个组合键",
                            key.label()
                        ));
                    }
                    Ok(())
                }
            }
        };
        register(LAUNCH_ID, keys.launcher)?;
        if keys.enabled {
            register(SELECTION_ID, keys.selection)?;
        }
        Ok(())
    }

    pub unsafe fn unregister_keys(&self) {
        Hotkey::unregister();
        self.hotkey.replace(Hotkey::default());
        UnregisterHotKey(self.ui.hwnd, LAUNCH_ID);
        UnregisterHotKey(self.ui.hwnd, SELECTION_ID);
    }

    pub unsafe fn open_settings(&self) {
        let ui = &self.ui;
        if ui.settings.get() {
            return;
        }
        self.invalidate_requests();
        let (keys, keywords, service, target) = {
            let cfg = self.cfg.borrow();
            (cfg.keys, crlf(&cfg.keywords), cfg.provider, cfg.target)
        };
        let startup = system::startup_enabled();
        self.draft.replace(Some(Draft {
            keys,
            startup,
            target,
            secrets: vec![None; PROVIDERS.len()],
        }));
        ui.settings.set(true);
        ui.page.set(GENERAL);
        ui.set(RULES, &keywords);
        self.show_keys();
        self.sync_startup(startup);
        ui.set(TARGET, target_label(target));
        self.edit_service(service);
        SetFocus(ui.item(GENERAL));
    }

    pub unsafe fn sync_startup(&self, startup: bool) {
        if let Some(draft) = self.draft.borrow_mut().as_mut() {
            draft.startup = startup;
        }
        self.ui.set(STARTUP, on_off(startup));
    }

    unsafe fn show_keys(&self) {
        let keys = self.draft.borrow().as_ref().unwrap().keys;
        self.ui.set(HOTKEY, &keys.launcher.label());
        self.ui.set(SELECT_ENABLE, on_off(keys.enabled));
        self.ui.set(SELECT_KEY, &keys.selection.label());
        EnableWindow(self.ui.item(SELECT_KEY), keys.enabled as i32);
    }

    pub unsafe fn cancel_recording(&self) {
        if self.ui.recording.replace(0) != 0 {
            self.pending_modifier.set(0);
            self.show_keys();
            self.ui.message("", false);
        }
    }

    pub unsafe fn record_key(&self, msg: &MSG) -> bool {
        let id = self.ui.recording.get();
        if id == 0 {
            return false;
        }
        let down = matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN);
        if !down && !matches!(msg.message, WM_KEYUP | WM_SYSKEYUP) {
            return false;
        }
        let vk = msg.wParam as u16;
        if vk == VK_ESCAPE {
            self.cancel_recording();
            return true;
        }
        if down && (msg.lParam & (1 << 30)) != 0 {
            return true;
        }
        // A single modifier is recorded on release. This leaves time to press
        // another key, for example Ctrl followed by Alt and T.
        if is_modifier(vk) && down {
            self.pending_modifier.set(vk);
            return true;
        }
        if !down && (!is_modifier(vk) || self.pending_modifier.get() != vk) {
            return true;
        }
        self.pending_modifier.set(0);
        match Shortcut::from_press(vk, modifiers()) {
            Ok(key) => self.accept_key(key),
            Err(e) => self.ui.message(&e, true),
        }
        true
    }

    pub unsafe fn accept_key(&self, key: Shortcut) {
        let ui = &self.ui;
        let id = ui.recording.get();
        if id == SELECT_KEY && matches!(key, Shortcut::Double(_)) {
            ui.message("划词请用组合键，例如 Ctrl + Alt + D", true);
            return;
        }
        {
            let mut draft = self.draft.borrow_mut();
            let Some(d) = draft.as_mut() else {
                return;
            };
            if id == SELECT_KEY {
                d.keys.selection = key;
            } else {
                d.keys.launcher = key;
            }
        }
        self.cancel_recording();
        if matches!(key,Shortcut::Double(vk) if !is_modifier(vk)) {
            ui.message("双击不会拦截按键，原应用也会收到输入", false);
        } else {
            ui.message("点「保存」后启用新快捷键", false);
        }
    }

    unsafe fn remember_key(&self) {
        let i = self.ui.api.get();
        if i == 0 || SendMessageW(self.ui.item(SECRET), EM_GETMODIFY, 0, 0) == 0 {
            return;
        }
        let key = self.ui.text(SECRET);
        if let Some(draft) = self.draft.borrow_mut().as_mut() {
            draft.secrets[i] = Some(key.trim().into());
        }
    }

    unsafe fn edit_service(&self, i: usize) {
        let ui = &self.ui;
        ui.api.set(i);
        ui.set(SERVICE, PROVIDERS[i].1);
        let staged = self
            .draft
            .borrow()
            .as_ref()
            .and_then(|d| d.secrets[i].clone());
        let key = match staged {
            Some(key) => Ok(key),
            None if i == 0 => Ok(String::new()),
            None => system::load_key(PROVIDERS[i].0),
        };
        ui.set(SECRET, key.as_deref().unwrap_or_default());
        SendMessageW(ui.item(SECRET), EM_SETMODIFY, 0, 0);
        ui.layout(false);
        if i != 0 {
            SetFocus(ui.item(SECRET));
            SendMessageW(ui.item(SECRET), EM_SETSEL, 0, -1);
        }
        match key {
            Err(e) => ui.message(&e, true),
            Ok(_) if i != 0 => ui.message("密钥保存在 Windows 凭据管理器中", false),
            _ => ui.message("", false),
        }
    }

    unsafe fn save_settings(&self) -> Result<(), String> {
        let ui = &self.ui;
        let keywords = ui.text(RULES).replace("\r\n", "\n");
        let rules = Rules::parse(&keywords)?;
        self.remember_key();
        let draft = self.draft.borrow();
        let Some(draft) = draft.as_ref() else {
            return Ok(());
        };
        draft.keys.validate()?;
        let cfg = Config {
            provider: ui.api.get(),
            target: draft.target,
            keys: draft.keys,
            theme: ui.theme.get(),
            rules,
            keywords,
        };
        let old_keys = self.cfg.borrow().keys;
        let switching = old_keys != draft.keys || self.binding_failed.get();
        let result = (|| {
            if switching {
                self.unregister_keys();
                self.register_keys(draft.keys)?;
            }
            for (i, key) in draft.secrets.iter().enumerate() {
                if let Some(key) = key {
                    let provider = PROVIDERS[i].0;
                    if system::load_key(provider)? != *key {
                        system::save_key(provider, key)?;
                    }
                }
            }
            let was_startup = system::startup_enabled();
            if was_startup != draft.startup {
                system::set_startup(draft.startup)?;
            }
            if let Err(e) = cfg.save() {
                if was_startup != draft.startup {
                    system::set_startup(was_startup)?;
                }
                return Err(e);
            }
            Ok::<_, String>(())
        })();
        if let Err(e) = result {
            if switching {
                self.unregister_keys();
                self.binding_failed
                    .set(self.register_keys(old_keys).is_err());
            }
            return Err(e);
        }
        self.binding_failed.set(false);
        let changed = {
            let current = self.cfg.borrow();
            cfg.provider != current.provider
                || cfg.target != current.target
                || cfg.keywords != current.keywords
        };
        self.cfg.replace(cfg);
        if changed {
            ui.clear_results();
        }
        self.tray(NIM_MODIFY);
        Ok(())
    }

    pub unsafe fn leave_settings(&self) {
        let ui = &self.ui;
        self.cancel_recording();
        self.draft.replace(None);
        ui.set(SECRET, "");
        ui.settings.set(false);
        ui.set_theme(self.cfg.borrow().theme);
        if ui.expanded.get() {
            ui.result_hint(false);
        } else {
            self.refresh();
        }
        ui.layout(false);
        SetFocus(ui.item(INPUT));
    }

    pub unsafe fn settings_click(&self, id: u32) {
        let ui = &self.ui;
        if !ui.settings.get() {
            return;
        }
        let was = ui.recording.get();
        self.cancel_recording();
        match id {
            GENERAL | KEYWORDS | DICTIONARIES => {
                ui.page.set(id);
                if id == DICTIONARIES {
                    ui.dictionary_counts.set(dictionary::counts());
                }
                ui.message("", false);
                ui.layout(false);
                SetFocus(ui.item(id));
            }
            OPEN_FOLDER => {
                use std::os::windows::ffi::OsStrExt;
                let Some(folder) = dictionary::directory() else {
                    return ui.message("无法定位程序目录", true);
                };
                let path: Vec<_> = folder.as_os_str().encode_wide().chain([0]).collect();
                if std::fs::create_dir_all(&folder).is_err()
                    || ShellExecuteW(
                        ui.hwnd,
                        w!("open"),
                        path.as_ptr(),
                        null(),
                        null(),
                        SW_SHOWNORMAL,
                    ) as isize
                        <= 32
                {
                    ui.message("无法打开词库目录，请检查文件夹权限", true);
                }
            }
            RESCAN => {
                ui.dictionary_counts.set(dictionary::counts());
                ui.message("词库状态已刷新", false);
            }
            SERVICE => {
                let mut names: Vec<_> = PROVIDERS.iter().map(|p| p.1).collect();
                names[0] = "MyMemory（免密钥）";
                if let Some(i) = ui.dropdown(SERVICE, &names, ui.api.get()) {
                    self.remember_key();
                    self.edit_service(i);
                }
            }
            TARGET => {
                let names = (0..=LANGUAGES.len()).map(target_label).collect::<Vec<_>>();
                let target = self.draft.borrow().as_ref().unwrap().target;
                if let Some(i) = ui.dropdown(TARGET, &names, target) {
                    self.draft.borrow_mut().as_mut().unwrap().target = i;
                    ui.set(TARGET, names[i]);
                }
            }
            RESET => {
                ui.set(RULES, &crlf(DEFAULT_RULES));
                ui.message("已填入默认关键词，点「保存」后生效", false);
            }
            HOTKEY | SELECT_KEY if was != id => {
                ui.recording.set(id);
                ui.set(id, "请按键…");
                ui.message(
                    if id == HOTKEY {
                        "按一次单键设为双击，或按组合键。Esc 取消"
                    } else {
                        "请按组合键，Esc 取消"
                    },
                    false,
                );
            }
            SELECT_ENABLE => {
                let mut draft = self.draft.borrow_mut();
                let keys = &mut draft.as_mut().unwrap().keys;
                keys.enabled = !keys.enabled;
                drop(draft);
                self.show_keys();
                ui.message("", false);
            }
            STARTUP => {
                let enabled = !self.draft.borrow().as_ref().unwrap().startup;
                self.sync_startup(enabled);
            }
            THEME_0..=THEME_3 => {
                let theme = (id - THEME_0) as usize;
                ui.set_theme(theme);
                ui.message(
                    &format!("正在预览「{}」，保存后生效", THEMES[theme].1),
                    false,
                );
            }
            CANCEL => self.leave_settings(),
            SAVE => match self.save_settings() {
                Ok(()) => self.leave_settings(),
                Err(e) => ui.message(&e, true),
            },
            _ => (),
        }
    }
}

fn target_label(i: usize) -> &'static str {
    if i == 0 {
        "智能互译"
    } else {
        LANGUAGES[i - 1].1
    }
}

fn on_off(on: bool) -> &'static str {
    if on {
        "已开启"
    } else {
        "已关闭"
    }
}
