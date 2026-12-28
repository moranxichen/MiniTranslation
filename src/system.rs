//! Windows integration for user preferences and clipboard.

use std::ffi::{OsStr, OsString};
use std::mem::size_of_val;
use std::os::windows::ffi::OsStrExt;
use std::ptr::null_mut;

use windows_sys::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{
            GetLastError, GlobalFree, ERROR_FILE_NOT_FOUND, ERROR_NOT_FOUND, ERROR_SUCCESS, HWND,
        },
        Security::Credentials::*,
        System::{DataExchange::*, Memory::*, Registry::*},
    },
};

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const NAME: PCWSTR = w!("MiniTranslation");

fn startup_command(exe: &OsStr) -> Result<Vec<u16>, String> {
    let mut command = OsString::from("\"");
    command.push(exe);
    command.push("\" --background\0");
    let command: Vec<u16> = command.encode_wide().collect();
    if command.len() > 260 {
        return Err(tr!(
            "程序路径太长，请移到较短的路径后再开启自启动。",
            "Move the app to a shorter path to launch at sign-in.",
            "自動起動するにはアプリを短いパスに移動してください"
        )
        .into());
    }
    Ok(command)
}

pub fn startup_enabled() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let Ok(expected) = startup_command(exe.as_os_str()) else {
        return false;
    };
    let mut data = [0u16; 260];
    let mut len = size_of_val(&data) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            NAME,
            RRF_RT_REG_SZ,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut len,
        )
    };
    status == ERROR_SUCCESS && data[..len as usize / 2] == expected
}

pub fn set_startup(enabled: bool) -> Result<(), String> {
    let status = if enabled {
        let exe = std::env::current_exe().map_err(|_| {
            tr!(
                "无法获取程序路径。",
                "Can't find the app path.",
                "アプリのパスを取得できません"
            )
        })?;
        let command = startup_command(exe.as_os_str())?;
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                NAME,
                REG_SZ,
                command.as_ptr().cast(),
                size_of_val(command.as_slice()) as u32,
            )
        }
    } else {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME) }
    };
    if status == ERROR_SUCCESS || (!enabled && status == ERROR_FILE_NOT_FOUND) {
        Ok(())
    } else {
        Err(trf!(
            "无法更改开机自启动设置（系统错误 {status}）。",
            "Can't change startup settings (Windows error {status}).",
            "自動起動の設定を変更できません（Windows エラー {status}）"
        ))
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// # Safety
/// hwnd must be a live window belonging to this process.
pub unsafe fn copy(hwnd: HWND, text: &str) -> Result<(), String> {
    const CF_UNICODETEXT: u32 = 13;
    let text = wide(&text.replace("\r\n", "\n").replace('\n', "\r\n"));
    let mem = GlobalAlloc(GMEM_MOVEABLE, size_of_val(text.as_slice()));
    if mem.is_null() {
        return Err(tr!(
            "内存不足，无法复制。",
            "Not enough memory to copy.",
            "メモリ不足でコピーできません"
        )
        .into());
    }
    let dest = GlobalLock(mem).cast::<u16>();
    if dest.is_null() {
        GlobalFree(mem);
        return Err(tr!(
            "无法写入剪贴板。",
            "Can't write to the clipboard.",
            "クリップボードに書き込めません"
        )
        .into());
    }
    dest.copy_from_nonoverlapping(text.as_ptr(), text.len());
    GlobalUnlock(mem);
    if OpenClipboard(hwnd) == 0 {
        GlobalFree(mem);
        return Err(tr!(
            "剪贴板正忙，请重试。",
            "Clipboard busy. Try again.",
            "クリップボードは使用中です。再試行してください"
        )
        .into());
    }
    let copied = EmptyClipboard() != 0 && !SetClipboardData(CF_UNICODETEXT, mem).is_null();
    CloseClipboard();
    // On success Windows takes ownership of the allocation.
    if !copied {
        GlobalFree(mem);
        return Err(tr!(
            "复制失败，请重试。",
            "Copy failed. Try again.",
            "コピーに失敗しました。再試行してください"
        )
        .into());
    }
    Ok(())
}

pub fn save_key(provider: &str, key: &str) -> Result<(), String> {
    let mut target = wide(&format!("MiniTranslation/{provider}"));
    if key.is_empty() {
        if unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0
            && unsafe { GetLastError() } != ERROR_NOT_FOUND
        {
            return Err(tr!(
                "无法从 Windows 凭据管理器删除密钥。",
                "Can't remove the key from Windows Credential Manager.",
                "Windows 資格情報マネージャーからキーを削除できません"
            )
            .into());
        }
        return Ok(());
    }
    if key.len() > CRED_MAX_CREDENTIAL_BLOB_SIZE as usize || key.contains(['\0', '\r', '\n']) {
        return Err(tr!(
            "密钥过长或包含无效字符。",
            "Key too long or contains invalid characters.",
            "キーが長すぎるか、無効な文字が含まれています"
        )
        .into());
    }
    let mut user = wide(provider);
    let credential = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: target.as_mut_ptr(),
        UserName: user.as_mut_ptr(),
        CredentialBlobSize: key.len() as u32,
        CredentialBlob: key.as_ptr().cast_mut(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    if unsafe { CredWriteW(&credential, 0) } == 0 {
        return Err(tr!(
            "无法将密钥保存到 Windows 凭据管理器。",
            "Can't save the key in Windows Credential Manager.",
            "Windows 資格情報マネージャーにキーを保存できません"
        )
        .into());
    }
    Ok(())
}

pub fn load_key(provider: &str) -> Result<String, String> {
    let target = wide(&format!("MiniTranslation/{provider}"));
    let mut ptr = null_mut();
    unsafe {
        if CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut ptr) == 0 {
            if GetLastError() == ERROR_NOT_FOUND {
                return Ok(String::new());
            }
            return Err(tr!(
                "无法读取 Windows 凭据管理器中的密钥。",
                "Can't read the key from Windows Credential Manager.",
                "Windows 資格情報マネージャーからキーを読み取れません"
            )
            .into());
        }
        let credential = &*ptr;
        let len = credential.CredentialBlobSize as usize;
        let bytes = if len == 0 {
            Vec::new()
        } else {
            std::slice::from_raw_parts(credential.CredentialBlob, len).to_vec()
        };
        CredFree(ptr.cast());
        String::from_utf8(bytes).map_err(|_| {
            tr!(
                "密钥格式无效，请重新设置。",
                "Invalid key format. Enter the key again.",
                "キーの形式が無効です。再入力してください"
            )
            .into()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_unicode_paths_and_checks_run_length_without_writing_registry() {
        let command = startup_command(OsStr::new(r"C:\工具 箱\翻译.exe")).unwrap();
        assert_eq!(command, wide(r#""C:\工具 箱\翻译.exe" --background"#));
        assert!(startup_command(OsStr::new(&"a".repeat(260))).is_err());
    }
}
