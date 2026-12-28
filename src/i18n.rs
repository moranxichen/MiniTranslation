//! The same language is used for controls, tray menus and worker errors.
use std::sync::atomic::{AtomicU8, Ordering};

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    Chinese,
    English,
    Japanese,
}

pub const LANGUAGES: [Language; 3] = [Language::Chinese, Language::English, Language::Japanese];
static CURRENT: AtomicU8 = AtomicU8::new(Language::Chinese as u8);

impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Self::Chinese => "zh-CN",
            Self::English => "en",
            Self::Japanese => "ja",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Chinese => "简体中文",
            Self::English => "English",
            Self::Japanese => "日本語",
        }
    }

    pub fn apply(self) {
        CURRENT.store(self as u8, Ordering::Relaxed);
    }
}

pub fn current() -> Language {
    LANGUAGES[CURRENT.load(Ordering::Relaxed) as usize]
}

macro_rules! tr {
    ($zh:expr, $en:expr, $ja:expr $(,)?) => {
        match $crate::i18n::current() {
            $crate::i18n::Language::Chinese => $zh,
            $crate::i18n::Language::English => $en,
            $crate::i18n::Language::Japanese => $ja,
        }
    };
}

// Only format the active translation. Each format string is checked by Rust.
macro_rules! trf {
    ($zh:literal, $en:literal, $ja:literal $(, $arg:expr)* $(,)?) => {
        tr!(format!($zh $(, $arg)*), format!($en $(, $arg)*), format!($ja $(, $arg)*))
    };
}
