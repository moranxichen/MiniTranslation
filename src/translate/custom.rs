//! User-defined JSON POST services. Only the endpoint identifies the stored key.
use super::{sha256, validate_input, validate_key, Request};
use serde_json::Value;

pub const DEFAULT_TEMPLATE: &str = r#"{"text":"{text}","source":"{source}","target":"{target}"}"#;

pub fn custom_credential(endpoint: &str) -> Result<String, String> {
    Ok(format!("custom/{}", sha256(endpoint)?))
}

fn endpoint_request(endpoint: &str) -> Result<Request, String> {
    let invalid = tr!(
        "请填写完整的 HTTPS 地址，不含账号、参数或片段",
        "Use an HTTPS URL without credentials, query or fragment.",
        "認証情報、クエリ、フラグメントのない HTTPS URL を入力してください。"
    );
    if endpoint.contains(['?', '#', '\\']) || !endpoint.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(invalid.into());
    }
    let (scheme, rest) = endpoint.split_once("://").ok_or(invalid)?;
    let secure = scheme.eq_ignore_ascii_case("https");
    let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let (host, port) = match authority.split_once(':') {
        Some((host, port)) => {
            if !port.bytes().all(|b| b.is_ascii_digit()) {
                return Err(invalid.into());
            }
            (
                host,
                port.parse::<u16>()
                    .ok()
                    .filter(|p| *p != 0)
                    .ok_or(invalid)?,
            )
        }
        None => (authority, if secure { 443 } else { 80 }),
    };
    let host = host.to_ascii_lowercase();
    if host.len() > 253
        || host.split('.').any(|label| {
            label.is_empty()
                || label.len() > 63
                || label.starts_with('-')
                || label.ends_with('-')
                || !label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
    {
        return Err(invalid.into());
    }
    if !secure
        && !(scheme.eq_ignore_ascii_case("http")
            && matches!(host.as_str(), "localhost" | "127.0.0.1"))
    {
        return Err(tr!(
            "请使用 HTTPS。仅 localhost 和 127.0.0.1 可用 HTTP",
            "Use HTTPS. Only localhost and 127.0.0.1 allow HTTP.",
            "HTTPS を使用してください。HTTP は localhost と 127.0.0.1 のみです。"
        )
        .into());
    }
    Ok(Request {
        host,
        port,
        secure,
        path: if path.is_empty() { "/" } else { path }.into(),
        headers: "Content-Type: application/json; charset=UTF-8\r\n".into(),
        body: None,
    })
}

struct Template<'a> {
    values: [(&'static str, &'a str); 4],
    uses_text: bool,
    uses_key: bool,
    remaining: usize,
}

impl Template<'_> {
    fn fill(&mut self, node: &mut Value) -> Result<(), String> {
        match node {
            Value::Object(map) => {
                for value in map.values_mut() {
                    self.fill(value)?;
                }
            }
            Value::Array(items) => {
                for value in items {
                    self.fill(value)?;
                }
            }
            Value::String(original) => {
                // Scan the original once. Inserted text cannot inject JSON or
                // expand another placeholder (in particular the API key).
                let mut out = String::new();
                let mut rest = original.as_str();
                while let Some(i) = rest.find('{') {
                    out.push_str(&rest[..i]);
                    rest = &rest[i..];
                    if let Some(&(token, value)) =
                        self.values.iter().find(|(t, _)| rest.starts_with(*t))
                    {
                        self.uses_text |= token == "{text}";
                        self.uses_key |= token == "{key}";
                        self.remaining = self.remaining.checked_sub(value.len()).ok_or(tr!(
                            "模板展开后内容过长",
                            "Expanded template is too large.",
                            "展開したテンプレートが大きすぎます。"
                        ))?;
                        out.push_str(value);
                        rest = &rest[token.len()..];
                    } else {
                        out.push('{');
                        rest = &rest[1..];
                    }
                }
                out.push_str(rest);
                *original = out;
            }
            _ => {}
        }
        Ok(())
    }
}

fn prepare(
    endpoint: &str,
    template: &str,
    path: &str,
    key: &str,
    source: &str,
    target: &str,
    text: &str,
) -> Result<Request, String> {
    let mut request = endpoint_request(endpoint)?;
    if !path.is_empty()
        && path.split('.').any(|part| {
            part.is_empty() || part.trim() != part || part.chars().any(char::is_control)
        })
    {
        return Err(tr!(
            "请检查结果路径，例如 data.0.text",
            "Check the result path, e.g. data.0.text.",
            "結果パスを確認してください（例 data.0.text）。"
        )
        .into());
    }
    let raw = if template.trim().is_empty() {
        DEFAULT_TEMPLATE
    } else {
        template
    };
    let mut body: Value = serde_json::from_str(raw).map_err(|_| {
        tr!(
            "请求模板不是有效的 JSON",
            "Invalid JSON request template.",
            "リクエストテンプレートの JSON が無効です。"
        )
    })?;
    let mut vars = Template {
        values: [
            ("{text}", text),
            ("{source}", source),
            ("{target}", target),
            ("{key}", key),
        ],
        uses_text: false,
        uses_key: false,
        remaining: 1024 * 1024,
    };
    vars.fill(&mut body)?;
    if !vars.uses_text {
        return Err(tr!(
            "请求模板的字符串值中必须包含 {text}",
            "Include {text} in a JSON string value.",
            "JSON の文字列値に {text} を含めてください。"
        )
        .into());
    }
    if vars.uses_key && key.is_empty() {
        return Err(tr!(
            "模板使用了 {key}，请填写 API 密钥",
            "Set the API key for {key}.",
            "{key} の API キーを設定してください。"
        )
        .into());
    }
    if !vars.uses_key && !key.is_empty() {
        validate_key(key)?;
        request
            .headers
            .push_str(&format!("Authorization: Bearer {key}\r\n"));
    }
    request.body = Some(body.to_string());
    Ok(request)
}

pub fn validate_custom(endpoint: &str, template: &str, path: &str) -> Result<(), String> {
    // Reuse the actual request builder without reading credentials or connecting.
    prepare(endpoint, template, path, "key", "en", "zh", "text").map(|_| ())
}

fn extract<'a>(data: &'a Value, path: &str) -> Option<&'a Value> {
    if !path.is_empty() {
        return path.split('.').try_fold(data, |value, part| {
            if let Some(items) = value.as_array() {
                items.get(part.parse::<usize>().ok()?)
            } else {
                value.get(part)
            }
        });
    }
    if data.is_string() || data.is_array() {
        return Some(data);
    }
    for parent in [data, &data["data"], &data["responseData"], &data["result"]] {
        for field in [
            "translation",
            "translatedText",
            "translations",
            "translated_text",
        ] {
            if let Some(value) = parent.get(field).filter(|v| v.is_array() || v.is_string()) {
                return Some(value);
            }
        }
        if parent.is_array() || parent.is_string() {
            return Some(parent);
        }
    }
    data.get("text")
}

pub fn custom(
    endpoint: &str,
    template: &str,
    path: &str,
    key: &str,
    source: &str,
    target: &str,
    text: &str,
) -> Result<Vec<String>, String> {
    validate_input(source, target, text)?;
    let data = prepare(endpoint, template, path, key, source, target, text)?.send()?;
    let mut results = Vec::new();
    if let Some(value) = extract(&data, path) {
        let entries = value
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(std::slice::from_ref(value));
        for entry in entries {
            let value = entry.as_str().or_else(|| {
                ["translatedText", "translation", "text"]
                    .iter()
                    .find_map(|k| entry[*k].as_str())
            });
            if let Some(s) = value
                .map(str::trim)
                .filter(|s| !s.is_empty() && !s.contains('\0'))
            {
                if !results.iter().any(|r| r == s) {
                    results.push(s.to_owned());
                }
                if results.len() == 16 {
                    break;
                }
            }
        }
    }
    if results.is_empty() {
        return Err(tr!(
            "未找到译文，请检查自定义 API 的结果路径",
            "No translation. Check the custom API result path.",
            "訳文が見つかりません。カスタム API の結果パスを確認してください。"
        )
        .into());
    }
    Ok(results)
}
