use super::*;

// UI colors are specified in RGB and converted to Win32 COLORREF here.
const fn rgb(n: u32) -> COLORREF {
    ((n & 0xff) << 16) | (n & 0xff00) | (n >> 16)
}

#[derive(Clone, Copy)]
struct Palette {
    base: COLORREF,
    surface: COLORREF,
    ink: COLORREF,
    muted: COLORREF,
    line: COLORREF,
    accent: COLORREF,
    hover: COLORREF,
    tint: COLORREF,
    inverse: COLORREF,
    error: COLORREF,
}

const fn light(base: u32, surface: u32, line: u32, accent: u32, hover: u32, tint: u32) -> Palette {
    Palette {
        base: rgb(base),
        surface: rgb(surface),
        ink: rgb(0x1b2b40),
        muted: rgb(0x54677c),
        line: rgb(line),
        accent: rgb(accent),
        hover: rgb(hover),
        tint: rgb(tint),
        inverse: rgb(0xffffff),
        error: rgb(0xb52c3a),
    }
}

const PALETTES: [Palette; 4] = [
    light(0xfbfffe, 0xf0f6f5, 0xcbdedb, 0x09796f, 0x07655e, 0xe1f4ee),
    light(0xf6faff, 0xe7effb, 0xc4d6f2, 0x245dc0, 0x174992, 0xdce9fc),
    light(0xfcf9ff, 0xf2eafb, 0xdccded, 0x7441ad, 0x603491, 0xeee1fb),
    Palette {
        base: rgb(0x1a2130),
        surface: rgb(0x262f40),
        ink: rgb(0xe9f0fa),
        muted: rgb(0xa8bad0),
        line: rgb(0x3b495e),
        accent: rgb(0x70dbbf),
        hover: rgb(0x8ae9d2),
        tint: rgb(0x233e43),
        inverse: rgb(0x12252a),
        error: rgb(0xff9b96),
    },
];

#[derive(Default, Clone, Copy)]
pub(super) struct Fonts {
    pub dpi: i32,
    pub input: HFONT,
    pub output: HFONT,
    pub body: HFONT,
    title: HFONT,
    bold: HFONT,
    symbol: HFONT,
    small: HFONT,
}

impl Fonts {
    pub unsafe fn new(ui: &Ui) -> Self {
        let create = |size: i32, bold: bool, name: *const u16| {
            CreateFontW(
                -ui.px(size),
                0,
                0,
                0,
                if bold { 600 } else { 400 },
                0,
                0,
                0,
                DEFAULT_CHARSET as _,
                0,
                0,
                CLEARTYPE_QUALITY as _,
                0,
                name,
            )
        };
        let font = tr!(w!("Microsoft YaHei UI"), w!("Segoe UI"), w!("Yu Gothic UI"));
        Self {
            dpi: ui.dpi.get(),
            input: create(18, false, font),
            output: create(17, false, font),
            body: create(14, false, font),
            small: create(13, false, font),
            title: create(17, true, w!("Segoe UI")),
            bold: create(15, true, font),
            symbol: create(17, false, w!("Segoe MDL2 Assets")),
        }
    }
    pub unsafe fn dispose(self) {
        for item in [
            self.input,
            self.output,
            self.body,
            self.title,
            self.bold,
            self.symbol,
            self.small,
        ] {
            if !item.is_null() {
                DeleteObject(item);
            }
        }
    }
}

unsafe fn text(dc: HDC, font: HFONT, color: COLORREF, mut r: RECT, s: &str, format: u32) {
    let old = SelectObject(dc, font);
    SetTextColor(dc, color);
    SetBkMode(dc, TRANSPARENT as i32);
    DrawTextW(
        dc,
        wide(s).as_ptr(),
        -1,
        &mut r,
        DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX | format,
    );
    SelectObject(dc, old);
}

unsafe fn panel(dc: HDC, r: RECT, fill: COLORREF, stroke: COLORREF, radius: i32) {
    let brush = SelectObject(dc, GetStockObject(DC_BRUSH));
    let pen = SelectObject(dc, GetStockObject(DC_PEN));
    SetDCBrushColor(dc, fill);
    SetDCPenColor(dc, stroke);
    RoundRect(dc, r.left, r.top, r.right, r.bottom, radius * 2, radius * 2);
    SelectObject(dc, pen);
    SelectObject(dc, brush);
}

unsafe fn fill(dc: HDC, r: RECT, color: COLORREF) {
    SetDCBrushColor(dc, color);
    FillRect(dc, &r, GetStockObject(DC_BRUSH));
}

impl Ui {
    fn palette(&self) -> Palette {
        PALETTES[self.theme.get()]
    }

    pub unsafe fn set_theme(&self, theme: usize) {
        self.theme.set(theme);
        let border = self.palette().line;
        DwmSetWindowAttribute(
            self.hwnd,
            DWMWA_BORDER_COLOR as u32,
            std::ptr::from_ref(&border).cast(),
            size_of::<u32>() as _,
        );
        RedrawWindow(
            self.hwnd,
            null(),
            null_mut(),
            RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_ERASE,
        );
    }

    pub unsafe fn edit_colors(&self, dc: HDC, hwnd: HWND) -> LRESULT {
        let p = self.palette();
        let bg = if hwnd == self.item(OUTPUT) {
            p.tint
        } else {
            p.base
        };
        SetTextColor(dc, p.ink);
        SetBkColor(dc, bg);
        SetDCBrushColor(dc, bg);
        GetStockObject(DC_BRUSH) as isize
    }

    pub(super) unsafe fn placeholder(&self, hwnd: HWND) {
        let dc = GetDC(hwnd);
        text(
            dc,
            self.fonts.get().output,
            self.palette().muted,
            self.rect(3, 0, 370, 26),
            tr!(
                "输入或粘贴文本，按 Enter 翻译",
                "Type or paste text and press Enter",
                "テキストを入力して Enter で翻訳"
            ),
            DT_LEFT,
        );
        ReleaseDC(hwnd, dc);
    }

    pub unsafe fn paint(&self) {
        let mut ps = PAINTSTRUCT::default();
        let dest = BeginPaint(self.hwnd, &mut ps);
        let mut bounds = RECT::default();
        GetClientRect(self.hwnd, &mut bounds);
        let (w, h) = (bounds.right, bounds.bottom);
        let dc = CreateCompatibleDC(dest);
        let bitmap = CreateCompatibleBitmap(dest, w, h);
        let old = SelectObject(dc, bitmap);
        let p = self.palette();
        fill(dc, bounds, p.base);
        if self.settings.get() {
            self.settings_panel(dc, p);
        } else {
            self.launcher(dc, p);
        }
        BitBlt(dest, 0, 0, w, h, dc, 0, 0, SRCCOPY);
        SelectObject(dc, old);
        DeleteObject(bitmap);
        DeleteDC(dc);
        EndPaint(self.hwnd, &ps);
    }

    unsafe fn hint(&self, dc: HDC, p: Palette, area: RECT) {
        let (msg, error) = &*self.message.borrow();
        text(
            dc,
            self.fonts.get().small,
            if *error { p.error } else { p.muted },
            area,
            msg,
            DT_LEFT,
        );
    }

    unsafe fn launcher(&self, dc: HDC, p: Palette) {
        let entry = self.input_height();
        fill(dc, self.rect(WIDTH - 55, 16, 1, 22), p.line);
        if self.expanded.get() {
            let height = self.result_height();
            fill(dc, self.rect(0, entry, WIDTH, height), p.tint);
            self.hint(dc, p, self.rect(16, entry + height + 6, WIDTH - 140, 32));
        } else if !self.message.borrow().0.is_empty() {
            self.hint(dc, p, self.rect(17, entry - 4, 426, 28));
        }
    }

    unsafe fn settings_panel(&self, dc: HDC, p: Palette) {
        let f = self.fonts.get();
        let label = |x, y, w, s: &str| text(dc, f.body, p.ink, self.rect(x, y, w, 32), s, DT_LEFT);
        let note =
            |x, y, w, s: &str| text(dc, f.small, p.muted, self.rect(x, y, w, 24), s, DT_LEFT);
        let logo = self.px(24);
        DrawIconEx(
            dc,
            self.px(20),
            self.px(18),
            self.icon,
            logo,
            logo,
            0,
            null_mut(),
            DI_NORMAL,
        );
        text(
            dc,
            f.title,
            p.ink,
            self.rect(54, 13, 132, 34),
            "MiniTranslation",
            DT_LEFT,
        );
        fill(dc, self.rect(20, 56, 520, 1), p.line);
        if self.page.get() == DICTIONARIES {
            text(
                dc,
                f.bold,
                p.ink,
                self.rect(22, 68, 510, 30),
                tr!(
                    "中英离线词典",
                    "Offline Chinese–English dictionaries",
                    "中国語・英語のオフライン辞書"
                ),
                DT_LEFT,
            );
            note(
                22,
                100,
                516,
                tr!(
                    "输入或划词时先查本地。未收录的内容会交给所选在线服务。",
                    "Only missing entries go to your translation service.",
                    "辞書にない項目だけを選択した翻訳サービスに送信します。"
                ),
            );
            let (en, zh) = self.dictionary_counts.get();
            for (y, title, count) in [
                (
                    139,
                    tr!(
                        "英译中    ·    ECDICT",
                        "English → Chinese    ·    ECDICT",
                        "英語 → 中国語    ·    ECDICT"
                    ),
                    en,
                ),
                (
                    196,
                    tr!(
                        "中译英    ·    CC-CEDICT",
                        "Chinese → English    ·    CC-CEDICT",
                        "中国語 → 英語    ·    CC-CEDICT"
                    ),
                    zh,
                ),
            ] {
                panel(
                    dc,
                    self.rect(20, y, 520, 48),
                    p.surface,
                    p.surface,
                    self.px(8),
                );
                label(34, y + 8, 270, title);
                let status = if count == 0 {
                    tr!(
                        "未安装或文件不可用",
                        "Not installed or unreadable",
                        "未登録または読み込み不可"
                    )
                    .to_owned()
                } else {
                    trf!("{count} 个词条", "{count} entries", "{count} 件")
                };
                text(
                    dc,
                    f.body,
                    if count == 0 { p.muted } else { p.accent },
                    self.rect(300, y + 8, 224, 32),
                    &status,
                    DT_RIGHT,
                );
            }
            note(
                22,
                255,
                516,
                tr!(
                    "词库与程序分开存放。把词库包内的文件放入下方目录即可生效。",
                    "Put the dictionary files in the folder below to install them.",
                    "下のフォルダーに辞書ファイルを入れると使用できます。"
                ),
            );
            note(
                22,
                277,
                516,
                tr!(
                    "英译中使用 en-zh.mtd，中译英使用 zh-en.mtd。",
                    "English to Chinese uses en-zh.mtd. Chinese to English uses zh-en.mtd.",
                    "英中辞書は en-zh.mtd、中英辞書は zh-en.mtd です。"
                ),
            );
        } else if self.page.get() == KEYWORDS {
            text(
                dc,
                f.bold,
                p.ink,
                self.rect(22, 64, 312, 30),
                tr!("自定义关键词", "Custom keywords", "キーワードの設定"),
                DT_LEFT,
            );
            note(
                22,
                95,
                518,
                tr!(
                    "每行一条，可填语言、语言对、服务名或带 {q} 的 HTTPS 网址。",
                    "One rule per line. Use a language, pair, service or HTTPS URL with {q}.",
                    "各行に言語、言語ペア、サービス名、または {q} を含む HTTPS URL を指定。"
                ),
            );
            panel(dc, self.rect(20, 129, 520, 228), p.base, p.line, self.px(8));
        } else if self.page.get() == TRANSLATION {
            label(22, 70, 102, tr!("默认服务", "Service", "翻訳サービス"));
            label(311, 70, 64, tr!("译成", "Target", "訳文"));
            let field = |y, h, title: &str| {
                label(22, y, 103, title);
                panel(dc, self.rect(128, y, 412, h), p.base, p.line, self.px(7));
            };
            let key_label = tr!("API 密钥", "API key", "API キー");
            if self.custom() {
                field(114, 34, tr!("接口地址", "Endpoint", "API の URL"));
                field(156, 34, key_label);
                field(198, 72, tr!("请求 JSON", "JSON body", "送信 JSON"));
                field(278, 34, tr!("结果路径", "Result path", "結果パス"));
                note(
                    22,
                    315,
                    518,
                    tr!(
                    "POST 请求可用 {text}、{source}、{target}，分别代表原文、源语言和目标语言。",
                    "POST body variables are {text}, {source} and {target}.",
                    "POST 本文には {text}、{source}、{target} が使えます。"),
                );
                note(
                    22,
                    337,
                    518,
                    tr!(
                        "密钥可选，默认使用 Bearer。若接口要求在正文传密钥，请填 {key}。",
                        "Optional key uses Bearer unless the body includes {key}.",
                        "キーは任意です。本文に {key} がない場合は Bearer 認証を使います。"
                    ),
                );
            } else {
                if self.api.get() != 0 {
                    field(114, 34, key_label);
                    let help = match PROVIDERS[self.api.get()].0 {
                        "youdao" => tr!(
                            "填写 应用ID|应用密钥，用英文竖线分隔。清空后保存可删除。",
                            "Enter appID|secret. Clear and save to remove.",
                            "アプリ ID|シークレット を入力。空欄で保存すると削除されます。"
                        ),
                        "microsoft" => tr!(
                            "填写密钥，区域资源填 密钥|区域。清空后保存可删除。",
                            "Use key or key|region. Clear and save to remove.",
                            "キーまたは キー|リージョン を入力。空欄で保存すると削除されます。"
                        ),
                        _ => tr!(
                            "填写当前服务的 API 密钥。清空后保存可删除。",
                            "Enter the service API key. Clear and save to remove.",
                            "API キーを入力。空欄で保存すると削除されます。"
                        ),
                    };
                    note(22, 154, 518, help);
                } else {
                    panel(dc, self.rect(20, 114, 520, 66), p.tint, p.tint, self.px(7));
                    text(
                        dc,
                        f.body,
                        p.accent,
                        self.rect(34, 121, 480, 24),
                        tr!(
                            "MyMemory    ·    在线翻译，免密钥",
                            "MyMemory    ·    No API key required",
                            "MyMemory    ·    API キー不要"
                        ),
                        DT_LEFT,
                    );
                    note(
                        34,
                        146,
                        486,
                        tr!(
                            "每次最多 500 字节。请勿提交敏感内容。",
                            "Up to 500 bytes per request. Avoid sending sensitive data.",
                            "1 回 500 バイトまで。機密情報は入力しないでください。"
                        ),
                    );
                }
                fill(dc, self.rect(20, 201, 520, 1), p.line);
                text(
                    dc,
                    f.bold,
                    p.ink,
                    self.rect(22, 216, 510, 32),
                    tr!("翻译顺序", "How translation works", "翻訳の流れ"),
                    DT_LEFT,
                );
                note(
                    22,
                    250,
                    516,
                    tr!(
                        "智能互译会将中文译成英语，其他语言译成中文。",
                        "Auto translates Chinese into English and other languages into Chinese.",
                        "自動切替では中国語を英語に、その他の言語を中国語に翻訳します。"
                    ),
                );
                note(
                    22,
                    275,
                    516,
                    tr!(
                        "中英互译先查本地词库，未命中时才将原文发送给默认服务。",
                        "Chinese–English lookups use the dictionary first, then the service above.",
                        "中英・英中は辞書を優先し、見つからない場合のみサービスに送信します。"
                    ),
                );
                note(
                    22,
                    315,
                    516,
                    tr!(
                        "使用自己的翻译接口时，在「默认服务」中选择「自定义 API」。",
                        "Choose Custom API in Service to connect your own JSON endpoint.",
                        "独自の JSON API を使うには翻訳サービスで「カスタム API」を選びます。"
                    ),
                );
            }
        } else {
            label(22, 72, 103, tr!("界面语言", "Language", "表示言語"));
            label(
                325,
                72,
                127,
                tr!("开机自启动", "Start at sign-in", "ログイン時に起動"),
            );
            label(22, 120, 103, tr!("颜色主题", "Theme", "テーマ"));
            fill(dc, self.rect(20, 171, 520, 1), p.line);
            label(22, 188, 103, tr!("唤起快捷键", "Open window", "起動キー"));
            note(
                22,
                222,
                516,
                tr!(
                    "点击快捷键后按一个键设为双击，或按下组合键。",
                    "Click the shortcut, then press one key for a double tap or a key combination.",
                    "ボタンをクリックし、2 回押すキーを 1 回、またはキーの組み合わせを入力。"
                ),
            );
            label(22, 260, 103, tr!("划词翻译", "Selection", "選択翻訳"));
            label(238, 260, 105, tr!("划词快捷键", "Shortcut", "選択キー"));
            note(
                22,
                300,
                516,
                tr!(
                    "启用后，选中其他应用中的文字，按划词快捷键翻译。",
                    "Select text in another app and press the selection shortcut to translate.",
                    "他のアプリでテキストを選択し、選択キーを押すと翻訳できます。"
                ),
            );
            note(
                22,
                323,
                516,
                tr!(
                    "本地查不到时会将原文发送给所选的翻译服务。",
                    "Text missing from the dictionary is sent to your translation service.",
                    "辞書にないテキストは選択した翻訳サービスに送信されます。"
                ),
            );
        }
        fill(dc, self.rect(20, 365, 520, 1), p.line);
        self.hint(dc, p, self.rect(20, FOOTER, 338, 34));
    }

    pub unsafe fn button(&self, info: &DRAWITEMSTRUCT) {
        let p = self.palette();
        let id = info.CtlID;
        let dc = info.hDC;
        let mut r = info.rcItem;
        let f = self.fonts.get();
        let pressed = info.itemState & ODS_SELECTED != 0;
        let disabled = info.itemState & ODS_DISABLED != 0;
        let hover = !GetPropW(info.hwndItem, w!("hover")).is_null() && !disabled;
        let focus = info.itemState & ODS_FOCUS != 0;
        let menu = matches!(id, TARGET | SERVICE | UI_LANGUAGE);
        let theme = matches!(id, THEME_0..=THEME_3);
        let recording = self.recording.get() == id;
        let title = self.text(id);
        let selected = match id {
            GENERAL | TRANSLATION | KEYWORDS | DICTIONARIES => self.page.get() == id,
            STARTUP | SELECT_ENABLE => title == settings::on_off(true),
            THEME_0..=THEME_3 => (id - THEME_0) as usize == self.theme.get(),
            _ => recording,
        };
        let primary = matches!(id, SAVE | COPY);
        let (bg, fg) = if primary {
            (if hover || pressed { p.hover } else { p.accent }, p.inverse)
        } else if disabled {
            (p.surface, p.muted)
        } else if selected || hover || pressed {
            (p.tint, p.accent)
        } else if id == OPTIONS {
            (p.base, p.accent)
        } else if matches!(id, GENERAL | TRANSLATION | KEYWORDS | DICTIONARIES | RESET) {
            (p.base, p.muted)
        } else {
            (p.surface, p.ink)
        };
        let edge = if (theme && selected) || recording || (focus && !primary) {
            p.accent
        } else {
            bg
        };
        fill(dc, r, p.base);
        panel(dc, r, bg, edge, self.px(7));
        if menu {
            let mut arrow = r;
            arrow.left = r.right - self.px(26);
            arrow.right -= self.px(6);
            text(dc, f.small, fg, arrow, "▾", DT_CENTER);
            r.right -= self.px(16);
        }
        if theme {
            let color = if id == THEME_3 {
                PALETTES[3].base
            } else {
                PALETTES[(id - THEME_0) as usize].accent
            };
            panel(dc, self.rect(16, 11, 12, 12), color, p.muted, self.px(6));
            r.left += self.px(19);
        }
        let (caption, font) = match id {
            OPTIONS => ("\u{E713}", f.symbol),
            HOTKEY | SELECT_KEY if title.chars().count() > 18 => (title.as_str(), f.small),
            _ => (title.as_str(), f.body),
        };
        if pressed {
            r.top += self.px(2);
        }
        text(dc, font, fg, r, caption, DT_CENTER);
    }
}
