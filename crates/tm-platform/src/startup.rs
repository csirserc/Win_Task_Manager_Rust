//! Startup apps: per-user and machine Run keys plus Startup folders, with
//! enabled/disabled state stored in Explorer's StartupApproved keys.

use tm_core::{StartupEntry, StartupSource};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, REG_BINARY,
    REG_CREATE_KEY_DISPOSITION, REG_OPEN_CREATE_OPTIONS, REG_OPTION_NON_VOLATILE, REG_SAM_FLAGS,
    REG_VALUE_TYPE, RegCloseKey, RegCreateKeyExW, RegEnumValueW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW,
};
use windows::core::PCWSTR;

use crate::win::{from_wide_buf, wide};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32_KEY: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROVED_RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const APPROVED_RUN32: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32";
const APPROVED_STARTUP_FOLDER: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder";

struct RegKey(HKEY);

impl Drop for RegKey {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

fn open_key(root: HKEY, subkey: &str, access: REG_SAM_FLAGS) -> Option<RegKey> {
    let sub_w = wide(subkey);
    let mut key = HKEY::default();
    let status = unsafe { RegOpenKeyExW(root, PCWSTR(sub_w.as_ptr()), None, access, &mut key) };
    (status == ERROR_SUCCESS && !key.is_invalid()).then_some(RegKey(key))
}

fn create_key(root: HKEY, subkey: &str, access: REG_SAM_FLAGS) -> Result<RegKey, WIN32_ERROR> {
    let sub_w = wide(subkey);
    let mut key = HKEY::default();
    let mut disposition = REG_CREATE_KEY_DISPOSITION(0);
    let status = unsafe {
        RegCreateKeyExW(
            root,
            PCWSTR(sub_w.as_ptr()),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            access,
            None,
            &mut key,
            Some(&mut disposition),
        )
    };
    if status == ERROR_SUCCESS && !key.is_invalid() {
        Ok(RegKey(key))
    } else {
        Err(status)
    }
}

fn query_value_bytes(key: &RegKey, name: &str) -> Option<Vec<u8>> {
    let name_w = wide(name);
    let mut data_len = 0u32;
    let mut value_type = REG_VALUE_TYPE(0);
    let status = unsafe {
        RegQueryValueExW(
            key.0,
            PCWSTR(name_w.as_ptr()),
            None,
            Some(&mut value_type),
            None,
            Some(&mut data_len),
        )
    };
    if status != ERROR_SUCCESS || data_len == 0 || data_len > 1024 * 1024 {
        return None;
    }
    let mut data = vec![0u8; data_len as usize];
    let status = unsafe {
        RegQueryValueExW(
            key.0,
            PCWSTR(name_w.as_ptr()),
            None,
            Some(&mut value_type),
            Some(data.as_mut_ptr()),
            Some(&mut data_len),
        )
    };
    if status == ERROR_SUCCESS {
        data.truncate(data_len as usize);
        Some(data)
    } else {
        None
    }
}

fn query_string(key: &RegKey, name: &str) -> Option<String> {
    let data = query_value_bytes(key, name)?;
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

fn is_approved_enabled(root: HKEY, approved_subkey: &str, value_name: &str) -> bool {
    let Some(key) = open_key(root, approved_subkey, KEY_READ) else {
        return true;
    };
    match query_value_bytes(&key, value_name) {
        Some(data) if !data.is_empty() => !matches!(data[0], 0x03 | 0x06 | 0x07),
        _ => true,
    }
}

fn set_approved(
    root: HKEY,
    approved_subkey: &str,
    value_name: &str,
    enabled: bool,
) -> Result<(), String> {
    let key = create_key(root, approved_subkey, KEY_SET_VALUE).map_err(|status| {
        if status.0 == 5 {
            "Administrator rights are required to change this startup item.".to_owned()
        } else {
            format!(
                "Could not open the StartupApproved registry key (Windows error {}).",
                status.0
            )
        }
    })?;
    let mut blob = [0u8; 12];
    blob[0] = if enabled { 0x02 } else { 0x03 };
    let name_w = wide(value_name);
    let status = unsafe {
        RegSetValueExW(
            key.0,
            PCWSTR(name_w.as_ptr()),
            None,
            REG_BINARY,
            Some(&blob),
        )
    };
    if status == ERROR_SUCCESS {
        Ok(())
    } else if status.0 == 5 {
        Err("Administrator rights are required to change this startup item.".to_owned())
    } else {
        Err(format!(
            "Could not update startup state (Windows error {}).",
            status.0
        ))
    }
}

struct RunLocation {
    root: HKEY,
    id_prefix: &'static str,
    scope: &'static str,
    run_key: &'static str,
    approved_key: &'static str,
    requires_admin: bool,
    location: &'static str,
}

pub fn list_startup() -> Vec<StartupEntry> {
    let mut out = Vec::new();

    let run_locations = [
        RunLocation {
            root: HKEY_CURRENT_USER,
            id_prefix: "run:hkcu",
            scope: "Current user",
            run_key: RUN_KEY,
            approved_key: APPROVED_RUN,
            requires_admin: false,
            location: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
        },
        RunLocation {
            root: HKEY_LOCAL_MACHINE,
            id_prefix: "run:hklm",
            scope: "All users",
            run_key: RUN_KEY,
            approved_key: APPROVED_RUN,
            requires_admin: true,
            location: r"HKLM\Software\Microsoft\Windows\CurrentVersion\Run",
        },
        RunLocation {
            root: HKEY_LOCAL_MACHINE,
            id_prefix: "run:hklm32",
            scope: "All users (32-bit)",
            run_key: RUN32_KEY,
            approved_key: APPROVED_RUN32,
            requires_admin: true,
            location: r"HKLM\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run",
        },
    ];

    for loc in &run_locations {
        let Some(key) = open_key(loc.root, loc.run_key, KEY_READ) else {
            continue;
        };
        let mut index = 0u32;
        loop {
            let mut name_buf = [0u16; 512];
            let mut name_len = name_buf.len() as u32;
            let mut data_len = 0u32;
            let mut value_type = 0u32;
            let status = unsafe {
                RegEnumValueW(
                    key.0,
                    index,
                    Some(windows::core::PWSTR(name_buf.as_mut_ptr())),
                    &mut name_len,
                    None,
                    Some(&mut value_type),
                    None,
                    Some(&mut data_len),
                )
            };
            if status == WIN32_ERROR(259) || status != ERROR_SUCCESS {
                break;
            }
            index += 1;
            if name_len == 0 || data_len == 0 || data_len > 1024 * 1024 {
                continue;
            }
            let name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
            let Some(command) = query_string(&key, &name) else {
                continue;
            };
            let enabled = is_approved_enabled(loc.root, loc.approved_key, &name);
            out.push(StartupEntry {
                id: format!("{}:{}", loc.id_prefix, name.to_ascii_lowercase()),
                name: name.clone(),
                command,
                source: StartupSource::RegistryRun,
                scope: loc.scope.to_owned(),
                location: loc.location.to_owned(),
                enabled,
                requires_admin: loc.requires_admin,
                approved_name: name,
            });
        }
    }

    // Startup folders.
    let folder_locations = [
        (
            std::env::var_os("APPDATA").map(std::path::PathBuf::from),
            "startup:hkcu",
            "Current user",
            HKEY_CURRENT_USER,
            false,
        ),
        (
            std::env::var_os("ProgramData").map(std::path::PathBuf::from),
            "startup:hklm",
            "All users",
            HKEY_LOCAL_MACHINE,
            true,
        ),
    ];
    for (base, prefix, scope, root, requires_admin) in folder_locations {
        let Some(base) = base else { continue };
        let dir = base
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Startup");
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.eq_ignore_ascii_case("desktop.ini") || name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let enabled = is_approved_enabled(root, APPROVED_STARTUP_FOLDER, &name);
            out.push(StartupEntry {
                id: format!("{prefix}:{}", name.to_ascii_lowercase()),
                name: name.clone(),
                command: path.to_string_lossy().to_string(),
                source: StartupSource::StartupFolder,
                scope: scope.to_owned(),
                location: dir.to_string_lossy().to_string(),
                enabled,
                requires_admin,
                approved_name: name,
            });
        }
    }

    out.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    out
}

pub fn set_startup_enabled(entry: &StartupEntry, enabled: bool) -> Result<(), String> {
    let (root, approved_key) = if entry.id.starts_with("run:hkcu:") || entry.id.starts_with("startup:hkcu:") {
        (HKEY_CURRENT_USER, if entry.source == StartupSource::RegistryRun { APPROVED_RUN } else { APPROVED_STARTUP_FOLDER })
    } else if entry.id.starts_with("run:hklm32:") {
        (HKEY_LOCAL_MACHINE, APPROVED_RUN32)
    } else if entry.id.starts_with("run:hklm:") {
        (HKEY_LOCAL_MACHINE, APPROVED_RUN)
    } else if entry.id.starts_with("startup:hklm:") {
        (HKEY_LOCAL_MACHINE, APPROVED_STARTUP_FOLDER)
    } else {
        return Err("Unrecognized startup entry.".to_owned());
    };
    set_approved(root, approved_key, &entry.approved_name, enabled)
}

#[allow(dead_code)]
fn _keep_error_import() -> WIN32_ERROR {
    ERROR_FILE_NOT_FOUND
}

#[allow(dead_code)]
fn _keep_buf_helper() -> String {
    from_wide_buf(&[0u16])
}

#[allow(dead_code)]
const _UNUSED_OPTIONS: (REG_OPEN_CREATE_OPTIONS, u32) = (REG_OPTION_NON_VOLATILE, 0);
