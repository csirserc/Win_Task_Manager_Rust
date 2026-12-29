//! Start Rust Task Manager automatically when the current user signs in.
//!
//! The portable executable registers itself under
//! `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (no installer, no
//! scheduled task, no elevation required) and clears Explorer's
//! `StartupApproved` flag so the entry is actually launched at sign-in.

use tm_core::AutostartInfo;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SAM_FLAGS,
    REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW,
};
use windows::core::PCWSTR;

use crate::win::wide;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const VALUE_NAME: &str = "RustTaskManager";

struct RegKey(HKEY);

impl Drop for RegKey {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

fn open_key(subkey: &str, access: REG_SAM_FLAGS) -> Option<RegKey> {
    let sub_w = wide(subkey);
    let mut key = HKEY::default();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub_w.as_ptr()),
            None,
            access,
            &mut key,
        )
    };
    (status == ERROR_SUCCESS && !key.is_invalid()).then_some(RegKey(key))
}

fn create_key(subkey: &str, access: REG_SAM_FLAGS) -> Result<RegKey, u32> {
    let sub_w = wide(subkey);
    let mut key = HKEY::default();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub_w.as_ptr()),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            access,
            None,
            &mut key,
            None,
        )
    };
    if status == ERROR_SUCCESS && !key.is_invalid() {
        Ok(RegKey(key))
    } else {
        Err(status.0)
    }
}

fn query_bytes(key: &RegKey, name: &str) -> Option<Vec<u8>> {
    let name_w = wide(name);
    let mut len = 0u32;
    let status = unsafe {
        RegQueryValueExW(
            key.0,
            PCWSTR(name_w.as_ptr()),
            None,
            None,
            None,
            Some(&mut len),
        )
    };
    if status != ERROR_SUCCESS || len == 0 || len > 64 * 1024 {
        return None;
    }
    let mut data = vec![0u8; len as usize];
    let status = unsafe {
        RegQueryValueExW(
            key.0,
            PCWSTR(name_w.as_ptr()),
            None,
            None,
            Some(data.as_mut_ptr()),
            Some(&mut len),
        )
    };
    if status == ERROR_SUCCESS {
        data.truncate(len as usize);
        Some(data)
    } else {
        None
    }
}

fn query_string(key: &RegKey, name: &str) -> Option<String> {
    let data = query_bytes(key, name)?;
    if data.len() < 2 {
        return None;
    }
    let units: Vec<u16> = data
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&c| c != 0)
        .collect();
    Some(String::from_utf16_lossy(&units))
}

/// Explorer stores a 12-byte blob in `StartupApproved\Run`; the first byte
/// marks the item as enabled (0x02) or disabled (0x03 / 0x06 / 0x07).
fn is_approved() -> bool {
    let Some(key) = open_key(APPROVED_KEY, KEY_QUERY_VALUE) else {
        return true;
    };
    match query_bytes(&key, VALUE_NAME) {
        Some(data) if !data.is_empty() => !matches!(data[0], 0x03 | 0x06 | 0x07),
        _ => true,
    }
}

fn set_approved() {
    // Best effort: if this fails Explorer still launches the entry unless the
    // user explicitly disabled it, in which case the Run value would be
    // ignored. Writing 0x02 re-enables it.
    if let Ok(key) = create_key(APPROVED_KEY, KEY_SET_VALUE) {
        let blob = [0x02u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let name_w = wide(VALUE_NAME);
        unsafe {
            let _ = RegSetValueExW(
                key.0,
                PCWSTR(name_w.as_ptr()),
                None,
                windows::Win32::System::Registry::REG_BINARY,
                Some(&blob),
            );
        }
    }
}

fn delete_approved() {
    if let Some(key) = open_key(APPROVED_KEY, KEY_SET_VALUE) {
        let name_w = wide(VALUE_NAME);
        unsafe {
            let _ = RegDeleteValueW(key.0, PCWSTR(name_w.as_ptr()));
        }
    }
}

fn current_exe() -> String {
    std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn same_exe(command: &str, exe: &str) -> bool {
    if exe.is_empty() {
        return false;
    }
    let cmd = command.trim();
    let registered = if let Some(rest) = cmd.strip_prefix('"') {
        rest.split('"').next().unwrap_or("")
    } else {
        // Unquoted command: the executable ends at the first space unless the
        // whole string names an existing file.
        if std::path::Path::new(cmd).is_file() {
            cmd
        } else {
            cmd.split(" /").next().unwrap_or(cmd).trim()
        }
    };
    let a = registered.trim().replace('/', "\\").to_ascii_lowercase();
    let b = exe.trim().replace('/', "\\").to_ascii_lowercase();
    a == b
}

fn read_info() -> AutostartInfo {
    let exe_path = current_exe();
    let registered_command = open_key(RUN_KEY, KEY_QUERY_VALUE)
        .and_then(|key| query_string(&key, VALUE_NAME));
    let registered = registered_command.is_some();
    let approved = is_approved();
    let matches_current_exe = registered_command
        .as_deref()
        .is_some_and(|cmd| same_exe(cmd, &exe_path));
    AutostartInfo {
        enabled: registered && approved && matches_current_exe,
        registered,
        approved,
        matches_current_exe,
        registered_command,
        exe_path,
    }
}

/// Read this app's sign-in entry without changing anything.
pub fn query() -> AutostartInfo {
    read_info()
}

/// Register or remove this executable from the current user's sign-in items.
pub fn set_enabled(enabled: bool) -> Result<AutostartInfo, String> {
    let exe = current_exe();
    if enabled {
        if exe.is_empty() {
            return Err("Could not determine the path of the running executable.".to_owned());
        }
        let key = create_key(RUN_KEY, KEY_SET_VALUE)
            .map_err(|err| format!("Could not open the sign-in registry key (Windows error {err})."))?;
        let command = format!("\"{exe}\"");
        let data: Vec<u16> = command.encode_utf16().chain(std::iter::once(0)).collect();
        let name_w = wide(VALUE_NAME);
        let bytes: &[u8] =
            unsafe { std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 2) };
        let status = unsafe { RegSetValueExW(key.0, PCWSTR(name_w.as_ptr()), None, REG_SZ, Some(bytes)) };
        if status != ERROR_SUCCESS {
            return Err(format!(
                "Windows refused to register the sign-in entry (error {}).",
                status.0
            ));
        }
        set_approved();
    } else {
        match open_key(RUN_KEY, KEY_SET_VALUE) {
            Some(key) => {
                let name_w = wide(VALUE_NAME);
                let status = unsafe { RegDeleteValueW(key.0, PCWSTR(name_w.as_ptr())) };
                if status != ERROR_SUCCESS && status != ERROR_FILE_NOT_FOUND {
                    return Err(format!(
                        "Windows refused to remove the sign-in entry (error {}).",
                        status.0
                    ));
                }
            }
            // No Run key at all: nothing to remove.
            None => {}
        }
        delete_approved();
    }
    Ok(read_info())
}
