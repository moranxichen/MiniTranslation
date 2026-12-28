use super::*;
use config::{CustomApi, Keys, THEMES};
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
                        return Err(trf!(
                            "{} 已被占用或系统保留，请换一个组合键",
                            "{} is unavailable. Try another shortcut.",
                            "{} は使用できません。変更してください",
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
            ui.set(ENDPOINT, &cfg.custom.endpoint);
            ui.set(RESPONSE_PATH, &cfg.custom.path);
            let body = if cfg.custom.template.is_empty() {
                translate::DEFAULT_TEMPLATE
            } else {
                &cfg.custom.template
            };
            ui.set(TEMPLATE, &crlf(body));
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
        ui.message("", false);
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
            ui.message(
                tr!(
                    "划词请用组合键，例如 Ctrl + Alt + D",
                    "Use a shortcut like Ctrl + Alt + D.",
                    "Ctrl + Alt + D などの組み合わせを指定してください"
                ),
                true,
            );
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
            ui.message(
                tr!(
                    "双击不会拦截按键，原应用也会收到输入",
                    "The original app also receives both keystrokes.",
                    "元のアプリにもキー入力が送られます"
                ),
                false,
            );
        } else {
            ui.message(
                tr!(
                    "点「保存」后启用新快捷键",
                    "Select Save to enable this shortcut.",
                    "「保存」でキーの設定を有効にします"
                ),
                false,
            );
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

    // Never carry a credential across a change of destination. A previously
    // stored credential for the new URL is restored once editing finishes.
    pub unsafe fn endpoint_changed(&self) {
        let ui = &self.ui;
        if !ui.settings.get() || !ui.custom() {
            return;
        }
        if let Some(draft) = self.draft.borrow_mut().as_mut() {
            draft.secrets[ui.api.get()] = None;
        }
        ui.set(SECRET, "");
        SendMessageW(ui.item(SECRET), EM_SETMODIFY, 0, 0);
    }

    pub unsafe fn load_service_key(&self) {
        let ui = &self.ui;
        let i = ui.api.get();
        let staged = self
            .draft
            .borrow()
            .as_ref()
            .and_then(|d| d.secrets[i].clone());
        let key = match staged {
            Some(key) => Ok(key),
            None if i == 0 => Ok(String::new()),
            None if ui.custom() => {
                let endpoint = ui.text(ENDPOINT);
                if endpoint.trim().is_empty() {
                    Ok(String::new())
                } else {
                    translate::custom_credential(endpoint.trim())
                        .and_then(|id| system::load_key(&id))
                }
            }
            None => system::load_key(PROVIDERS[i].0),
        };
        ui.set(SECRET, key.as_deref().unwrap_or_default());
        SendMessageW(ui.item(SECRET), EM_SETMODIFY, 0, 0);
        match key {
            Err(e) => ui.message(&e, true),
            Ok(_) if i != 0 => ui.message(
                tr!(
                    "密钥保存在 Windows 凭据管理器中",
                    "Keys are stored in Windows Credential Manager.",
                    "キーは Windows 資格情報に保存されます"
                ),
                false,
            ),
            _ => ui.message("", false),
        }
    }

    unsafe fn edit_service(&self, i: usize) {
        let ui = &self.ui;
        ui.api.set(i);
        ui.set(SERVICE, label(PROVIDERS, PROVIDERS[i].0));
        self.load_service_key();
        ui.layout(false);
        if i != 0 && ui.page.get() == TRANSLATION {
            let field = ui.item(if ui.custom() { ENDPOINT } else { SECRET });
            SetFocus(field);
            SendMessageW(field, EM_SETSEL, 0, -1);
        }
    }

    unsafe fn save_settings(&self) -> Result<(), String> {
        let ui = &self.ui;
        let keywords = ui.text(RULES).replace("\r\n", "\n");
        let rules = Rules::parse(&keywords)?;
        self.remember_key();
        let mut custom = CustomApi {
            endpoint: ui.text(ENDPOINT).trim().to_owned(),
            template: ui.text(TEMPLATE).replace("\r\n", "\n").trim().to_owned(),
            path: ui.text(RESPONSE_PATH).trim().to_owned(),
        };
        if custom.template == translate::DEFAULT_TEMPLATE {
            custom.template.clear();
        }
        if !ui.custom() && custom.endpoint.is_empty() {
            custom = CustomApi::default();
        } else if let Err(error) =
            translate::validate_custom(&custom.endpoint, &custom.template, &custom.path)
        {
            if ui.custom() {
                ui.page.set(TRANSLATION);
                ui.layout(false);
                return Err(error);
            }
            // An unfinished custom setup must not block switching back to a
            // built-in service or bind its staged key to the previous URL.
            custom = self.cfg.borrow().custom.clone();
            if let Some(draft) = self.draft.borrow_mut().as_mut() {
                for (i, (id, _)) in PROVIDERS.iter().enumerate() {
                    if *id == "custom" {
                        draft.secrets[i] = None;
                    }
                }
            }
        }
        let draft = self.draft.borrow();
        let Some(draft) = draft.as_ref() else {
            return Ok(());
        };
        draft.keys.validate()?;
        let cfg = Config {
            provider: ui.api.get(),
            custom,
            language: i18n::current(),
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
                    let credential;
                    let id = if provider == "custom" {
                        if cfg.custom.endpoint.is_empty() {
                            continue;
                        }
                        credential = translate::custom_credential(&cfg.custom.endpoint)?;
                        credential.as_str()
                    } else {
                        provider
                    };
                    if system::load_key(id)? != *key {
                        system::save_key(id, key)?;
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
                || cfg.language != current.language
                || cfg.custom != current.custom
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
        let language = self.cfg.borrow().language;
        if language != i18n::current() {
            language.apply();
            ui.localize();
        }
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
            GENERAL | TRANSLATION | KEYWORDS | DICTIONARIES => {
                ui.page.set(id);
                if id == DICTIONARIES {
                    ui.dictionary_counts.set(dictionary::counts());
                }
                ui.message("", false);
                ui.layout(false);
                SetFocus(ui.item(id));
            }
            UI_LANGUAGE => {
                let names = i18n::LANGUAGES.map(i18n::Language::name);
                if let Some(i) = ui.dropdown(UI_LANGUAGE, &names, i18n::current() as usize) {
                    i18n::LANGUAGES[i].apply();
                    ui.localize();
                    self.show_keys();
                    let (target, startup) = {
                        let draft = self.draft.borrow();
                        let d = draft.as_ref().unwrap();
                        (d.target, d.startup)
                    };
                    ui.set(STARTUP, on_off(startup));
                    ui.set(TARGET, target_label(target));
                    ui.set(SERVICE, label(PROVIDERS, PROVIDERS[ui.api.get()].0));
                    ui.message(
                        tr!(
                            "点击「保存」保留界面语言",
                            "Select Save to keep this language.",
                            "「保存」で表示言語を確定します"
                        ),
                        false,
                    );
                    ui.layout(false);
                }
            }
            OPEN_FOLDER => {
                use std::os::windows::ffi::OsStrExt;
                let Some(folder) = dictionary::directory() else {
                    return ui.message(
                        tr!(
                            "无法定位程序目录",
                            "App folder not found.",
                            "アプリのフォルダーが見つかりません"
                        ),
                        true,
                    );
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
                    ui.message(
                        tr!(
                            "无法打开词库目录，请检查文件夹权限",
                            "Cannot open the dictionary folder.",
                            "辞書フォルダーを開けません"
                        ),
                        true,
                    );
                }
            }
            RESCAN => {
                ui.dictionary_counts.set(dictionary::counts());
                ui.message(
                    tr!(
                        "词库状态已刷新",
                        "Dictionary status refreshed.",
                        "辞書の状態を更新しました"
                    ),
                    false,
                );
            }
            SERVICE => {
                let mut names: Vec<_> = PROVIDERS.iter().map(|p| label(PROVIDERS, p.0)).collect();
                names[0] = tr!(
                    "MyMemory（免密钥）",
                    "MyMemory (no key)",
                    "MyMemory（キー不要）"
                );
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
                ui.message(
                    tr!(
                        "已填入默认关键词，点「保存」后生效",
                        "Defaults restored. Select Save to apply.",
                        "「保存」で初期設定に戻します"
                    ),
                    false,
                );
            }
            HOTKEY | SELECT_KEY if was != id => {
                ui.recording.set(id);
                ui.set(id, tr!("请按键…", "Press keys…", "キーを入力…"));
                ui.message(
                    if id == HOTKEY {
                        tr!(
                            "按一次单键设为双击，或按组合键。Esc 取消",
                            "Press a key or shortcut. Esc cancels.",
                            "キーを入力してください。Esc で中止"
                        )
                    } else {
                        tr!(
                            "请按组合键，Esc 取消",
                            "Press a shortcut. Esc cancels.",
                            "キーの組み合わせを入力。Esc で中止"
                        )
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
                    &trf!(
                        "正在预览「{}」，保存后生效",
                        "Previewing {}. Save to keep it.",
                        "「{}」をプレビュー中。保存で確定します",
                        label(THEMES, THEMES[theme].0)
                    ),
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
        label(LANGUAGES, "auto")
    } else {
        label(LANGUAGES, LANGUAGES[i - 1].0)
    }
}

pub(super) fn on_off(on: bool) -> &'static str {
    if on {
        tr!("已开启", "On", "オン")
    } else {
        tr!("已关闭", "Off", "オフ")
    }
}
