use crate::shortcut::Shortcut;
use crate::{
    i18n,
    query::{Rules, DEFAULT_RULES, LANGUAGES, PROVIDERS},
};
use serde_json::{json, Value};
use std::{fs, path::PathBuf};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, VK_D, VK_T};

pub fn label(items: &[(&str, &'static str)], id: &str) -> &'static str {
    let zh = items
        .iter()
        .find(|(code, _)| id == *code)
        .map_or("智能互译", |(_, name)| *name);
    match id {
        "auto" => tr!(zh, "Auto", "自動切替"),
        "zh" => tr!(zh, "Chinese", "中国語"),
        "en" => tr!(zh, "English", "英語"),
        "ja" => tr!(zh, "Japanese", "日本語"),
        "ko" => tr!(zh, "Korean", "韓国語"),
        "fr" => tr!(zh, "French", "フランス語"),
        "de" => tr!(zh, "German", "ドイツ語"),
        "es" => tr!(zh, "Spanish", "スペイン語"),
        "ru" => tr!(zh, "Russian", "ロシア語"),
        "it" => tr!(zh, "Italian", "イタリア語"),
        "pt" => tr!(zh, "Portuguese", "ポルトガル語"),
        "microsoft" => tr!(zh, "Microsoft", "Microsoft"),
        "youdao" => tr!(zh, "Youdao", "有道翻訳"),
        "custom" => tr!(zh, "Custom API", "カスタム API"),
        "local" => tr!("本地词典", "Offline", "オフライン辞書"),
        "mint" => tr!(zh, "Mint", "ミント"),
        "ocean" => tr!(zh, "Ocean", "オーシャン"),
        "lilac" => tr!(zh, "Lilac", "ライラック"),
        "night" => tr!(zh, "Night", "ダーク"),
        _ => zh,
    }
}

pub const THEMES: &[(&str, &str)] = &[
    ("mint", "薄荷"),
    ("ocean", "海蓝"),
    ("lilac", "浅紫"),
    ("night", "夜色"),
];
const DEFAULT_SELECTION: Shortcut = Shortcut::Chord(MOD_CONTROL | MOD_ALT, VK_D);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Keys {
    pub launcher: Shortcut,
    pub selection: Shortcut,
    pub enabled: bool,
}

impl Default for Keys {
    fn default() -> Self {
        Self {
            launcher: Shortcut::default(),
            selection: DEFAULT_SELECTION,
            enabled: false,
        }
    }
}

impl Keys {
    fn parse(value: &Value) -> Self {
        let legacy = if value["alternate"] == true {
            Shortcut::Chord(MOD_CONTROL | MOD_ALT, VK_T)
        } else {
            Shortcut::default()
        };
        let parse = |s: &str| value[s].as_str().and_then(|v| Shortcut::parse(v).ok());
        let selection = parse("selection_shortcut").filter(|s| matches!(s, Shortcut::Chord(..)));
        Self {
            launcher: parse("launcher").unwrap_or(legacy),
            selection: selection.unwrap_or(DEFAULT_SELECTION),
            enabled: value["selection_enabled"] == true && selection.is_some(),
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.enabled && self.launcher == self.selection {
            return Err(tr!(
                "划词和唤起快捷键不能相同",
                "Use two different shortcuts.",
                "起動と選択翻訳には別のキーを指定してください"
            )
            .into());
        }
        Ok(())
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct CustomApi {
    pub endpoint: String,
    pub template: String,
    pub path: String,
}

pub struct Config {
    pub provider: usize,
    pub custom: CustomApi,
    pub language: i18n::Language,
    pub target: usize,
    pub keys: Keys,
    pub theme: usize,
    pub keywords: String,
    pub rules: Rules,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            provider: 0,
            custom: CustomApi::default(),
            language: i18n::Language::default(),
            target: 0,
            keys: Keys::default(),
            theme: 0,
            keywords: DEFAULT_RULES.into(),
            rules: Rules::parse(DEFAULT_RULES).expect("valid default keywords"),
        }
    }
}

impl Config {
    pub fn target_code(&self) -> &'static str {
        if self.target == 0 {
            "auto"
        } else {
            LANGUAGES[self.target - 1].0
        }
    }

    fn path() -> Result<PathBuf, String> {
        let base = std::env::var_os("LOCALAPPDATA").ok_or(tr!(
            "无法获取用户配置目录",
            "Settings folder not found.",
            "設定フォルダーが見つかりません"
        ))?;
        Ok(PathBuf::from(base)
            .join("MiniTranslation")
            .join("settings.json"))
    }

    fn parse(data: &str) -> Result<Self, String> {
        let value: Value = serde_json::from_str(data).map_err(|_| {
            tr!(
                "settings.json 格式错误",
                "Invalid settings.json",
                "settings.json の形式が正しくありません"
            )
        })?;
        let keywords = value["keywords"].as_str().unwrap_or(DEFAULT_RULES);
        let language = i18n::LANGUAGES
            .into_iter()
            .find(|lang| value["ui_language"] == lang.code())
            .unwrap_or_default();
        let field = |name: &str| {
            value["custom_api"][name]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        };
        let provider = PROVIDERS
            .iter()
            .position(|(code, _)| value["provider"] == *code)
            .unwrap_or(0);
        let target = LANGUAGES
            .iter()
            .position(|(code, _)| value["target"] == *code)
            .map_or(0, |i| i + 1);
        Ok(Self {
            provider,
            language,
            custom: CustomApi {
                endpoint: field("endpoint"),
                template: field("template"),
                path: field("path"),
            },
            target,
            keys: Keys::parse(&value),
            theme: THEMES
                .iter()
                .position(|(code, _)| value["theme"] == *code)
                .unwrap_or(0),
            rules: Rules::parse(keywords)?,
            keywords: keywords.into(),
        })
    }

    pub fn load() -> Result<Self, String> {
        match fs::read_to_string(Self::path()?) {
            Ok(data) => Self::parse(&data),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(_) => Err(tr!(
                "无法读取 settings.json",
                "Cannot read settings.json",
                "settings.json を読み込めません"
            )
            .into()),
        }
    }

    fn serialized(&self) -> String {
        json!({
            "provider": PROVIDERS[self.provider].0, "target": self.target_code(),
            "ui_language": self.language.code(),
            "custom_api": {
                "endpoint": self.custom.endpoint,
                "template": self.custom.template,
                "path": self.custom.path,
            },
            "launcher": self.keys.launcher.serialize(),
            "selection_enabled": self.keys.enabled,
            "selection_shortcut": self.keys.selection.serialize(),
            "theme": THEMES[self.theme].0, "keywords": self.keywords,
        })
        .to_string()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::path()?;
        let tmp = path.with_extension("tmp");
        fs::create_dir_all(path.parent().unwrap())
            .and_then(|_| fs::write(&tmp, self.serialized()))
            .and_then(|_| fs::rename(tmp, path))
            .map_err(|_| {
                tr!(
                    "无法保存设置，请检查用户目录写入权限",
                    "Cannot write to the settings folder.",
                    "設定フォルダーに書き込めません"
                )
                .into()
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let mut c = Config {
            provider: 2,
            target: 3,
            keys: Keys {
                launcher: Shortcut::Double(0x41),
                enabled: true,
                ..Keys::default()
            },
            theme: 3,
            ..Config::default()
        };
        c.keywords = "英 = en".into();
        let c = Config::parse(&c.serialized()).unwrap();
        assert_eq!(PROVIDERS[c.provider].0, "deepl");
        assert!(c.keys.enabled);
        assert_eq!(c.keys.selection, DEFAULT_SELECTION);
        assert_eq!(c.keys.launcher, Shortcut::Double(0x41));
        assert_eq!(c.theme, 3);
        assert_eq!(c.target_code(), "ja");
        assert_eq!(c.keywords, "英 = en");
    }

    #[test]
    fn legacy_and_invalid_profiles_do_not_enable_selection() {
        assert!(!Config::default().keys.enabled);
        let old = Config::parse(r#"{"alternate":true,"keywords":"jp = ja"}"#).unwrap();
        assert_eq!(
            old.keys.launcher,
            Shortcut::Chord(MOD_CONTROL | MOD_ALT, VK_T)
        );
        assert!(!old.keys.enabled);
        assert_eq!(old.keywords, "jp = ja");
        let invalid = Config::parse(
            r#"{"selection_enabled":true,"selection_shortcut":"bad","theme":"unknown"}"#,
        )
        .unwrap();
        assert!(!invalid.keys.enabled);
        assert_eq!(invalid.theme, 0);
    }

    #[test]
    fn selection_cannot_share_the_launcher() {
        let mut keys = Keys {
            launcher: DEFAULT_SELECTION,
            ..Keys::default()
        };
        assert!(keys.validate().is_ok());
        keys.enabled = true;
        assert!(keys.validate().is_err());
    }

    #[test]
    fn bad_choices_are_never_used_as_urls_or_indices() {
        let c = Config::parse(r#"{"target":"xx","provider":"https://invalid"}"#).unwrap();
        assert_eq!((c.target_code(), c.provider), ("auto", 0));
        assert!(Config::parse(r#"{"keywords":"broken"}"#).is_err());
    }
}
