//! Local query routing. No network requests are made while editing a query.
use std::collections::BTreeMap;

pub const LANGUAGES: &[(&str, &str)] = &[
    ("zh", "中文"),
    ("en", "英语"),
    ("ja", "日语"),
    ("ko", "韩语"),
    ("fr", "法语"),
    ("de", "德语"),
    ("es", "西班牙语"),
    ("ru", "俄语"),
    ("it", "意大利语"),
    ("pt", "葡萄牙语"),
];

pub const DEFAULT_RULES: &str = "jp = ja
dl = deepl
g = https://translate.google.com/?sl=auto&tl=zh-CN&text={q}&op=translate
b = https://fanyi.baidu.com/mtpe-individual/transText?query={q}&lang=en2zh
yd = https://dict.youdao.com/result?word={q}&lang=en
wiki = https://zh.wikipedia.org/w/index.php?search={q}";

pub const PROVIDERS: &[(&str, &str)] = &[
    ("mymemory", "MyMemory"),
    ("youdao", "有道智云"),
    ("deepl", "DeepL"),
    ("google", "Google"),
    ("microsoft", "微软翻译"),
    ("custom", "自定义 API"),
];

fn service_id(code: &str) -> bool {
    PROVIDERS.iter().any(|&(id, _)| id == code)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Translate {
        provider: String,
        source: String,
        target: String,
        text: String,
    },
    Web {
        keyword: String,
        url: String,
    },
    Empty,
}

#[derive(Debug)]
pub struct Rules(BTreeMap<String, String>);

fn language(code: &str) -> bool {
    LANGUAGES.iter().any(|&(id, _)| id == code)
}

fn direction(value: &str) -> Option<(Option<&str>, &str)> {
    if let Some((from, to)) = value.split_once('>') {
        (from != to && language(from) && language(to)).then_some((Some(from), to))
    } else {
        language(value).then_some((None, value))
    }
}

// Require a fixed host. Input can appear only in the path, query or fragment.
fn web_template(value: &str) -> bool {
    let Some(rest) = value.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let name = match host.split_once(':') {
        Some((name, port)) if port.parse::<u16>().is_ok() => name,
        _ => host,
    };
    name.split('.').all(|part| {
        !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    }) && !rest
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\\'))
        && rest.matches("{q}").count() == 1
}

impl Rules {
    pub fn parse(rules: &str) -> Result<Self, String> {
        let mut aliases = BTreeMap::new();
        for (index, line) in rules.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let number = index + 1;
            let error = |msg: &str| {
                trf!(
                    "关键词第 {number} 行，{msg}",
                    "Line {number} · {msg}",
                    "{number} 行目　{msg}"
                )
            };
            let (key, value) = line.split_once('=').ok_or_else(|| {
                error(tr!(
                    "请使用「关键词 = 规则」",
                    "Use keyword = rule",
                    "「キーワード = ルール」と入力してください"
                ))
            })?;
            let (key, value) = (key.trim(), value.trim());
            if key.is_empty()
                || !key
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
            {
                return Err(error(tr!(
                    "关键词只能包含文字、数字、连字符和下划线",
                    "Use only letters, numbers, - and _",
                    "文字、数字、-、_ のみ使用できます"
                )));
            }
            // Older profiles could define a "custom" alias. resolve() checks
            // user aliases first, so it still takes precedence over the provider.
            if language(key) || (key != "custom" && service_id(key)) || aliases.contains_key(key) {
                return Err(error(tr!(
                    "关键词重复或已被内置命令占用",
                    "Keyword already in use",
                    "このキーワードは既に使用されています"
                )));
            }
            if direction(value).is_none() && !service_id(value) && !web_template(value) {
                return Err(error(tr!(
                    "请填语种、语言对、服务或含 {q} 的 HTTPS 网址",
                    "Use en, en>zh, a service or HTTPS URL with {q}",
                    "en、en>zh、サービス名、{q} 付き HTTPS URL などを指定"
                )));
            }
            aliases.insert(key.to_owned(), value.to_owned());
        }
        Ok(Self(aliases))
    }

    pub fn resolve(&self, input: &str, provider: &str, target: &str) -> Action {
        let mut text = input.trim_start();
        if text.is_empty() {
            return Action::Empty;
        }
        let mut service = None;
        let mut pair = None;
        // Prefixes are case sensitive and require a separator. "It works"
        // stays literal, and a trailing space lets the UI preview the command.
        while let Some((word, rest)) = text.split_once(char::is_whitespace) {
            let alias = self.0.get(word).map(String::as_str);
            let rule = alias.unwrap_or(word);
            if alias.is_some()
                && rule.starts_with("https://")
                && service.is_none()
                && pair.is_none()
            {
                return Action::Web {
                    keyword: word.to_owned(),
                    url: if rest.trim().is_empty() {
                        String::new()
                    } else {
                        rule.replace("{q}", &encode(rest.trim()))
                    },
                };
            }
            match (service, pair, direction(rule)) {
                (None, _, _) if service_id(rule) => service = Some(rule),
                (_, None, Some(value)) => pair = Some(value),
                _ => break,
            }
            text = rest.trim_start();
        }
        let text = text.strip_prefix('\\').unwrap_or(text).trim();
        let (source, target) = pair.unwrap_or((None, target));
        translation(text, service.unwrap_or(provider), source, target)
    }
}

/// A selection is external content, never a keyword or browser command.
pub fn literal(text: &str, provider: &str, target: &str) -> Action {
    let text = text.trim();
    if text.is_empty() {
        Action::Empty
    } else {
        translation(text, provider, None, target)
    }
}

fn translation(text: &str, provider: &str, source: Option<&str>, target: &str) -> Action {
    let detected = detect(text);
    let target = match (target, detected) {
        ("auto", "zh") => "en",
        ("auto", _) => "zh",
        _ => target,
    };
    let source = source.unwrap_or(match (target, detected) {
        ("en", "en") => "zh",
        (to, from) if to == from => "en",
        _ => detected,
    });
    Action::Translate {
        provider: provider.to_owned(),
        source: source.to_owned(),
        target: target.to_owned(),
        text: text.to_owned(),
    }
}

fn detect(text: &str) -> &'static str {
    let mut result = "en";
    for c in text.chars() {
        match c as u32 {
            0x3041..=0x30fa | 0xff66..=0xff9d => return "ja",
            0x1100..=0x11ff | 0x3130..=0x318f | 0xac00..=0xd7a3 => return "ko",
            0x3400..=0x4dbf | 0x4e00..=0x9fff | 0x20000..=0x323af => result = "zh",
            0x0400..=0x04ff if result == "en" => result = "ru",
            _ => {}
        }
    }
    result
}

pub(crate) fn encode(text: &str) -> String {
    const HEX: &[u8] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 15) as usize] as char);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(input: &str) -> Action {
        Rules::parse(DEFAULT_RULES)
            .unwrap()
            .resolve(input, "mymemory", "auto")
    }

    fn translation(provider: &str, source: &str, target: &str, text: &str) -> Action {
        Action::Translate {
            provider: provider.into(),
            source: source.into(),
            target: target.into(),
            text: text.into(),
        }
    }

    #[test]
    fn selected_text_never_changes_provider_or_opens_a_website() {
        for input in ["g hello", "dl ja hi", "it works", r"\hello"] {
            assert_eq!(
                literal(input, "mymemory", "auto"),
                translation("mymemory", "en", "zh", input)
            );
        }
    }

    #[test]
    fn automatic_directions() {
        assert_eq!(query("  \r\n"), Action::Empty);
        for (text, source, target) in [
            ("Hello", "en", "zh"),
            ("用 Rust 写程序", "zh", "en"),
            ("東京に行く", "ja", "zh"),
            ("안녕하세요", "ko", "zh"),
            ("Привет", "ru", "zh"),
        ] {
            assert_eq!(query(text), translation("mymemory", source, target, text));
        }
    }

    #[test]
    fn combines_one_direction_with_one_service() {
        assert_eq!(
            query("youdao en 你好"),
            translation("youdao", "zh", "en", "你好")
        );
        assert_eq!(
            query("dl  jp  早安"),
            translation("deepl", "zh", "ja", "早安")
        );
        assert_eq!(
            query("fr>zh google bonjour"),
            translation("google", "fr", "zh", "bonjour")
        );
        assert_eq!(
            query("zh en route"),
            translation("mymemory", "en", "zh", "en route")
        );
        let rules = Rules::parse("# 语言对\r\n日中 = ja>zh").unwrap();
        assert_eq!(
            rules.resolve("日中　東京", "microsoft", "de"),
            translation("microsoft", "ja", "zh", "東京")
        );
        assert_eq!(
            rules.resolve("hello", "microsoft", "de"),
            translation("microsoft", "en", "de", "hello")
        );
    }

    #[test]
    fn preserves_literal_words_and_previews_commands() {
        for text in [
            "It works",
            "g",
            "english word",
            "google.com",
            "hello\r\nworld",
        ] {
            assert_eq!(query(text), translation("mymemory", "en", "zh", text));
        }
        assert_eq!(
            query(r"\it works"),
            translation("mymemory", "en", "zh", "it works")
        );
        assert_eq!(query("en "), translation("mymemory", "zh", "en", ""));
        assert_eq!(
            query("g "),
            Action::Web {
                keyword: "g".into(),
                url: String::new()
            }
        );
    }

    #[test]
    fn website_text_is_data() {
        assert_eq!(query("yd 苹果 &+?#/%"), Action::Web {
            keyword: "yd".into(),
            url: "https://dict.youdao.com/result?word=%E8%8B%B9%E6%9E%9C%20%26%2B%3F%23%2F%25&lang=en".into(),
        });
        assert!(matches!(
            query("https://example.com?q={q} abc"),
            Action::Translate { .. }
        ));
    }

    #[test]
    fn rejects_ambiguous_or_invalid_rules_at_the_right_line() {
        for bad in [
            "en = zh",
            "jp = zh",
            "a = ja>ja",
            "a = zh>xx",
            "a = xyz",
            "a = file:///x/{q}",
            "a = http://test/{q}",
            "a = https://{q}.test/",
            "a = https://test@bad/{q}",
            "a = https://test",
            "a = https://test/{q}/{q}",
        ] {
            let err = Rules::parse(&format!("jp = ja\n{bad}")).unwrap_err();
            assert!(err.contains("第 2 行"), "bad rule {bad}");
        }
    }
}
