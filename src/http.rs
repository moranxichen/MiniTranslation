//! Synchronous WinHTTP transport. Plain HTTP is limited to local custom services.
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::{
    w,
    Win32::{Foundation::GetLastError, Networking::WinHttp::*},
};

use super::Request;

struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Result<Self, String> {
        if raw.is_null() {
            Err(last_error())
        } else {
            Ok(Self(raw))
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // Constructed only from successful WinHTTP calls. Each handle has a single owner.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn last_error() -> String {
    match unsafe { GetLastError() } {
        ERROR_WINHTTP_TIMEOUT => tr!(
            "连接超时，请稍后重试",
            "Connection timed out. Try later.",
            "接続がタイムアウトしました。後でお試しください。"
        )
        .into(),
        ERROR_WINHTTP_NAME_NOT_RESOLVED | ERROR_WINHTTP_CANNOT_CONNECT => tr!(
            "无法连接翻译服务，请检查网络或代理",
            "Cannot connect. Check your network or proxy.",
            "接続できません。ネットワークやプロキシを確認してください。"
        )
        .into(),
        ERROR_WINHTTP_SECURE_FAILURE | ERROR_WINHTTP_SECURE_FAILURE_PROXY => tr!(
            "无法验证服务证书，请检查网络和系统时间",
            "Invalid certificate. Check the network and clock.",
            "証明書を検証できません。接続とシステム時刻を確認してください。"
        )
        .into(),
        code => trf!(
            "网络请求失败（WinHTTP {code}）",
            "Network error (WinHTTP {code}).",
            "ネットワークエラー（WinHTTP {code}）。"
        ),
    }
}

fn check(ok: i32) -> Result<(), String> {
    if ok == 0 {
        Err(last_error())
    } else {
        Ok(())
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

pub(super) fn send(req: &Request) -> Result<Vec<u8>, String> {
    let host = wide(&req.host);
    let path = wide(&req.path);
    let headers = wide(&format!("Accept: application/json\r\n{}", req.headers));
    let (verb, payload, len) = match &req.body {
        Some(body) => {
            let len = u32::try_from(body.len()).map_err(|_| {
                tr!(
                    "请求内容过长",
                    "Request is too long.",
                    "リクエストが長すぎます。"
                )
            })?;
            (w!("POST"), body.as_ptr().cast(), len)
        }
        None => (w!("GET"), null(), 0),
    };
    let start = Instant::now();
    // These calls are synchronous. UTF-16 strings and the JSON buffer live until
    // the request closes; declaration order keeps the parent handles alive.
    unsafe {
        let local = matches!(req.host.as_str(), "localhost" | "127.0.0.1");
        let session = Handle::new(WinHttpOpen(
            w!("MiniTranslation"),
            if local {
                WINHTTP_ACCESS_TYPE_NO_PROXY
            } else {
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY
            },
            null(),
            null(),
            0,
        ))?;
        check(WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 12000))?;
        let connection = Handle::new(WinHttpConnect(session.0, host.as_ptr(), req.port, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            verb,
            path.as_ptr(),
            null(),
            null(),
            null(),
            if req.secure { WINHTTP_FLAG_SECURE } else { 0 },
        ))?;
        // Never forward credentials or text to the destination of a redirect.
        let disabled = WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES;
        check(WinHttpSetOption(
            request.0,
            WINHTTP_OPTION_DISABLE_FEATURE,
            std::ptr::from_ref(&disabled).cast(),
            size_of::<u32>() as u32,
        ))?;
        check(WinHttpSendRequest(
            request.0,
            headers.as_ptr(),
            (headers.len() - 1) as u32,
            payload,
            len,
            len,
            0,
        ))?;
        check(WinHttpReceiveResponse(request.0, null_mut()))?;
        let mut status = 0u32;
        let mut size = size_of::<u32>() as u32;
        check(WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            std::ptr::from_mut(&mut status).cast(),
            &mut size,
            null_mut(),
        ))?;
        // A remote error body can echo credentials or text. Only expose status codes.
        match status {
            200..=299 => (),
            400 => {
                return Err(tr!(
                    "翻译请求无效，请检查语言和服务配置",
                    "Invalid request. Check languages and service settings.",
                    "リクエストが無効です。言語とサービス設定を確認してください。"
                )
                .into())
            }
            401 | 403 => {
                return Err(tr!(
                    "访问被拒绝，请检查 API 密钥、区域及权限",
                    "Access denied. Check API key, region and permissions.",
                    "アクセス拒否。API キー、リージョン、権限を確認してください。"
                )
                .into())
            }
            407 => {
                return Err(tr!(
                    "代理要求身份验证，请检查系统代理设置",
                    "Proxy login required. Check system proxy settings.",
                    "プロキシ認証が必要です。プロキシ設定を確認してください。"
                )
                .into())
            }
            413 | 414 => {
                return Err(tr!(
                    "翻译请求过长，请分段翻译",
                    "Request too long. Split the text.",
                    "リクエストが長すぎます。分割してください。"
                )
                .into())
            }
            429 | 456 => {
                return Err(tr!(
                    "请求过于频繁或额度已用完，请稍后重试或切换服务",
                    "Rate or quota limit. Try later or switch services.",
                    "上限に達しました。後で試すかサービスを変更してください。"
                )
                .into())
            }
            _ => {
                return Err(trf!(
                    "翻译服务请求失败（HTTP {status}）",
                    "Translation failed (HTTP {status}).",
                    "翻訳に失敗しました（HTTP {status}）。"
                ))
            }
        }
        let mut bytes = Vec::new();
        let mut buffer = [0u8; 8192];
        loop {
            if start.elapsed() > Duration::from_secs(30) {
                return Err(tr!(
                    "翻译超时，请稍后重试",
                    "Translation timed out. Try later.",
                    "翻訳がタイムアウトしました。後でお試しください。"
                )
                .into());
            }
            let mut read = 0;
            check(WinHttpReadData(
                request.0,
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                &mut read,
            ))?;
            if read == 0 {
                return Ok(bytes);
            }
            if bytes.len() + read as usize > 1024 * 1024 {
                return Err(tr!(
                    "服务返回的内容过大，请分段翻译",
                    "Response too large. Split the text.",
                    "応答が大きすぎます。分割してください。"
                )
                .into());
            }
            bytes.extend_from_slice(&buffer[..read as usize]);
        }
    }
}
