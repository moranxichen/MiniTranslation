//! The caller runs this synchronous adapter on a worker thread.
use crate::query::encode;
use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Security::Cryptography::{
    BCryptGenRandom, BCryptHash, BCRYPT_SHA256_ALG_HANDLE, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
};

#[path = "http.rs"]
mod http;

pub fn translate(
    provider: &str,
    key: &str,
    source: &str,
    target: &str,
    text: &str,
) -> Result<Vec<String>, String> {
    let request = request(provider, key.trim(), source, target, text)?;
    let bytes = http::send(&request)?;
    let response = serde_json::from_slice(&bytes).map_err(|_| "翻译服务返回的数据格式异常")?;
    choices(provider, text, &response)
}

// Keep the provider's first result. Translation memories may also contain
// similar but unrelated sentences, so only offer matches for the same input.
fn choices(provider: &str, text: &str, data: &Value) -> Result<Vec<String>, String> {
    let mut results = vec![translated_text(provider, data)?];
    if provider == "mymemory" {
        let normalize = |s: &str| s.trim().trim_end_matches(['.', '。']).trim_end().to_owned();
        let input = normalize(text);
        for item in data["matches"].as_array().into_iter().flatten().take(12) {
            let (Some(segment), Some(translation)) =
                (item["segment"].as_str(), item["translation"].as_str())
            else {
                continue;
            };
            let translation = translation.trim();
            if normalize(segment) == input
                && !translation.is_empty()
                && !translation.contains('\0')
                && !results.iter().any(|r| r.trim() == translation)
            {
                results.push(translation.to_owned());
            }
        }
    }
    Ok(results)
}

struct Request {
    host: &'static str,
    path: String,
    headers: String,
    // A missing body selects GET. All other requests use POST.
    body: Option<String>,
}

fn request(
    provider: &str,
    key: &str,
    source: &str,
    target: &str,
    text: &str,
) -> Result<Request, String> {
    if text.trim().is_empty() {
        return Err("请输入要翻译的文本".into());
    }
    if ![source, target]
        .iter()
        .all(|lang| !lang.is_empty() && lang.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-'))
    {
        return Err("请检查语言代码".into());
    }
    let language = |lang: &str| match (provider, lang) {
        ("microsoft", "zh") => "zh-Hans".to_owned(),
        ("youdao", "zh") => "zh-CHS".to_owned(),
        (_, "zh") => "zh-CN".to_owned(),
        _ => lang.to_owned(),
    };
    if provider == "mymemory" {
        if text.len() > 500 {
            return Err("MyMemory 每次限 500 字节，请分段翻译或切换服务".into());
        }
        return Ok(Request {
            host: "api.mymemory.translated.net",
            path: format!(
                "/get?q={}&langpair={}%7C{}",
                encode(text),
                language(source),
                language(target)
            ),
            headers: String::new(),
            body: None,
        });
    }

    // Header values must never contain controls, whitespace or an embedded NUL.
    if key.is_empty() {
        return Err("请先为当前服务配置 API 密钥".into());
    }
    if !key.bytes().all(|b| b.is_ascii_graphic()) {
        return Err("API 密钥格式有误，请检查空格或换行".into());
    }
    let (host, path, auth, payload) = match provider {
        "deepl" => {
            let host = if key.ends_with(":fx") {
                "api-free.deepl.com"
            } else {
                "api.deepl.com"
            };
            let dest = match target {
                "zh" => "ZH-HANS".to_owned(),
                "en" => "EN-US".to_owned(),
                "pt" => "PT-BR".to_owned(),
                _ => target.to_ascii_uppercase(),
            };
            (
                host,
                "/v2/translate".to_owned(),
                format!("Authorization: DeepL-Auth-Key {key}\r\n"),
                json!({"source_lang": source.to_ascii_uppercase(), "target_lang": dest, "text": [text]}),
            )
        }
        "google" => (
            "translation.googleapis.com",
            "/language/translate/v2".to_owned(),
            format!("X-Goog-Api-Key: {key}\r\n"),
            json!({"source": language(source), "target": language(target), "q": [text], "format": "text"}),
        ),
        "microsoft" => {
            let (token, region) = key.split_once('|').unwrap_or((key, ""));
            if token.is_empty()
                || !region
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            {
                return Err("微软翻译密钥格式应为 密钥 或 密钥|区域".into());
            }
            let mut auth = format!("Ocp-Apim-Subscription-Key: {token}\r\n");
            if !region.is_empty() {
                auth.push_str(&format!("Ocp-Apim-Subscription-Region: {region}\r\n"));
            }
            (
                "api.cognitive.microsofttranslator.com",
                format!(
                    "/translate?api-version=3.0&from={}&to={}",
                    language(source),
                    language(target)
                ),
                auth,
                json!([{"Text": text}]),
            )
        }
        "youdao" => return youdao(key, &language(source), &language(target), text),
        _ => return Err("未知的翻译服务".into()),
    };
    Ok(Request {
        host,
        path,
        headers: format!("{auth}Content-Type: application/json; charset=UTF-8\r\n"),
        body: Some(payload.to_string()),
    })
}

fn youdao(key: &str, from: &str, to: &str, text: &str) -> Result<Request, String> {
    let (app, secret) = key
        .split_once('|')
        .filter(|(app, secret)| !app.is_empty() && !secret.is_empty() && !secret.contains('|'))
        .ok_or("有道智云密钥格式应为 应用ID|应用密钥")?;
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "请检查系统时间")?
        .as_secs();
    let mut nonce = [0u8; 16];
    // The system RNG accepts a null algorithm handle with this flag.
    if unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            nonce.as_mut_ptr(),
            nonce.len() as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    } < 0
    {
        return Err("无法生成有道请求随机数".into());
    }
    let salt = format!("{:032x}", u128::from_be_bytes(nonce));
    let sign = youdao_sign(app, secret, text, &salt, time)?;
    Ok(Request {
        host: "openapi.youdao.com",
        path: "/api".to_owned(),
        headers: "Content-Type: application/x-www-form-urlencoded\r\n".into(),
        body: Some(format!(
            "q={}&from={from}&to={to}&strict=true&appKey={}&salt={salt}&curtime={time}&signType=v3&sign={sign}",
            encode(text), encode(app)
        )),
    })
}

// Youdao v3 signs the original Unicode text before form encoding.
fn youdao_sign(
    app: &str,
    secret: &str,
    text: &str,
    salt: &str,
    time: u64,
) -> Result<String, String> {
    use std::fmt::Write;
    let length = text.chars().count();
    if length > 5000 {
        return Err("有道每次限 5000 个字符，请分段翻译".into());
    }
    let input = if length > 20 {
        let start: String = text.chars().take(10).collect();
        let end: String = text.chars().skip(length - 10).collect();
        format!("{start}{length}{end}")
    } else {
        text.to_owned()
    };
    let message = format!("{app}{input}{salt}{time}{secret}");
    let len = u32::try_from(message.len()).map_err(|_| "有道签名参数过长")?;
    let mut hash = [0u8; 32];
    // SHA-256 pseudo-handle, unkeyed, with a fixed 32-byte output buffer.
    if unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            std::ptr::null(),
            0,
            message.as_ptr(),
            len,
            hash.as_mut_ptr(),
            hash.len() as u32,
        )
    } < 0
    {
        return Err("无法生成有道请求签名".into());
    }
    let mut hex = String::with_capacity(64);
    for b in hash {
        write!(&mut hex, "{b:02x}").unwrap();
    }
    Ok(hex)
}

fn translated_text(provider: &str, data: &Value) -> Result<String, String> {
    let translated = match provider {
        "mymemory" => {
            // MyMemory can return a service error with HTTP 200 and put a warning in translatedText.
            let status = &data["responseStatus"];
            if data["quotaFinished"] == true || status == 429 || status == "429" {
                return Err("MyMemory 免费额度已用完，请稍后重试或切换服务".into());
            }
            if status != 200 && status != "200" {
                return Err("MyMemory 翻译失败，请检查语言或稍后重试".into());
            }
            &data["responseData"]["translatedText"]
        }
        "deepl" => &data["translations"][0]["text"],
        "google" => &data["data"]["translations"][0]["translatedText"],
        "microsoft" => &data[0]["translations"][0]["text"],
        "youdao" => {
            let code = &data["errorCode"];
            match code.as_u64().or_else(|| code.as_str()?.parse().ok()) {
                Some(0) => &data["translation"][0],
                Some(108 | 110 | 202) => return Err("请检查有道应用 ID、密钥和服务绑定".into()),
                Some(206) => return Err("有道时间戳无效，请检查系统时间".into()),
                Some(401) => return Err("有道账户余额不足".into()),
                Some(411 | 412) => return Err("有道请求过于频繁，请稍后重试".into()),
                Some(code) => return Err(format!("有道翻译失败（错误码 {code}）")),
                None => return Err("有道返回的数据格式异常".into()),
            }
        }
        _ => return Err("未知的翻译服务".into()),
    };
    translated
        .as_str()
        .filter(|s| !s.trim().is_empty() && !s.contains('\0'))
        .map(str::to_owned)
        .ok_or_else(|| "未收到有效译文，请稍后重试".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mymemory_bounds_and_encodes_utf8() {
        let req = request("mymemory", "ignored", "zh", "en", "你 &+?#%").unwrap();
        assert_eq!(
            req.path,
            "/get?q=%E4%BD%A0%20%26%2B%3F%23%25&langpair=zh-CN%7Cen"
        );
        assert!(req.headers.is_empty() && req.body.is_none());
        assert!(request("mymemory", "", "zh", "en", &"译".repeat(167)).is_err());
        assert!(request("mymemory", "", "en", "zh", &"a".repeat(500)).is_ok());
    }

    #[test]
    fn credentials_only_in_headers() {
        let secret = "example-only";
        for service in ["deepl", "google", "microsoft"] {
            for key in ["", "abc\r\nBad:header", "a\0b"] {
                assert!(request(service, key, "en", "zh", "hello").is_err());
            }
            let req = request(service, secret, "en", "zh", "hello").unwrap();
            assert!(!req.path.contains(secret) && !req.body.unwrap().contains(secret));
            assert!(req.headers.contains(secret));
        }
    }

    #[test]
    fn provider_request_shapes() {
        let req = request("deepl", "test:fx", "en", "zh", "hello").unwrap();
        assert_eq!(req.host, "api-free.deepl.com");
        assert_eq!(
            serde_json::from_str::<Value>(&req.body.unwrap()).unwrap(),
            json!({"source_lang":"EN","target_lang":"ZH-HANS","text":["hello"]})
        );
        let req = request("microsoft", "test|eastasia", "zh", "fr", "你好").unwrap();
        assert!(req.path.contains("from=zh-Hans&to=fr"));
        assert!(req
            .headers
            .contains("Ocp-Apim-Subscription-Region: eastasia\r\n"));
        let req = request("google", "test", "zh", "en", "\"你好\"\n").unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&req.body.unwrap()).unwrap(),
            json!({"source":"zh-CN","target":"en","format":"text","q":["\"你好\"\n"]})
        );
    }

    #[test]
    fn signs_youdao_unicode_input_without_sending_the_secret() {
        let signature = youdao_sign(
            "app",
            "secret",
            "测试12345678中ABCDEFGHIJ",
            "salt",
            1234567890,
        )
        .unwrap();
        assert_eq!(
            signature,
            "e48750e8a09ec14149cb3801c8d0a247c2da4919161ff852bb22341bb9f61feb"
        );
        assert!(request("youdao", "app", "en", "zh", "hi").is_err());
        let req = request("youdao", "app|secret", "en", "zh", "hi&").unwrap();
        let body = req.body.unwrap();
        assert!(body.starts_with("q=hi%26&from=en&to=zh-CHS&"));
        assert!(!body.contains("secret") && !req.headers.contains("secret"));
    }

    #[test]
    fn parses_responses_and_rejects_quota_warnings() {
        for (service, response) in [
            (
                "mymemory",
                json!({"responseData":{"translatedText":"你好"},"responseStatus":200}),
            ),
            (
                "google",
                json!({"data":{"translations":[{"translatedText":"你好"}]}}),
            ),
            ("microsoft", json!([{"translations":[{"text":"你好"}]}])),
            ("deepl", json!({"translations":[{"text":"你好"}]})),
            ("youdao", json!({"errorCode":"0","translation":["你好"]})),
        ] {
            assert_eq!(translated_text(service, &response).unwrap(), "你好");
            assert!(translated_text(service, &Value::Null).is_err());
        }
        let warning = json!({"responseStatus":"429","responseData":{"translatedText":"Warning"}});
        assert!(translated_text("mymemory", &warning).is_err());
    }

    #[test]
    fn offers_only_distinct_translations_of_the_same_input() {
        let data = json!({"responseStatus":200,"responseData":{"translatedText":"早安式"},
        "matches":[
            {"segment":"Good morning","translation":"早安式"},
            {"segment":"Good morning.","translation":"早上好"},
            {"segment":"Good morning","translation":"早上好 "},
            {"segment":"Good morning!","translation":"早安！"},
            {"segment":"Good morning Tom","translation":"汤姆早上好"},
            {"segment":"Good morning","translation":""}
        ]});
        assert_eq!(
            choices("mymemory", "Good morning", &data).unwrap(),
            ["早安式", "早上好"]
        );
    }

    #[test]
    #[ignore = "sends a short public test phrase to MyMemory"]
    fn live_mymemory() {
        let result = translate("mymemory", "", "en", "zh", "Hello world").unwrap();
        assert!(
            result[0]
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
            "{result:?}"
        );
    }
}
