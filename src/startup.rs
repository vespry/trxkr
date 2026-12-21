use std::path::PathBuf;
use windows_sys::Win32::{
    Foundation::ERROR_FILE_NOT_FOUND,
    System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
    },
};

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "TRXKR";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn open_run_key(access: u32) -> Option<HKEY> {
    let subkey = wide(RUN_KEY);
    let mut key: HKEY = std::ptr::null_mut();
    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, access, &mut key) };
    if status == 0 {
        Some(key)
    } else {
        None
    }
}

pub fn is_enabled() -> bool {
    let Some(key) = open_run_key(KEY_QUERY_VALUE) else {
        return false;
    };
    let name = wide(VALUE_NAME);
    let mut size = 0u32;
    let status = unsafe {
        RegQueryValueExW(
            key,
            name.as_ptr(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        )
    };
    unsafe {
        RegCloseKey(key);
    }
    status == 0
}

pub fn executable() -> Option<PathBuf> {
    std::env::current_exe().ok()
}

pub fn enabled_command() -> Option<String> {
    let exe = executable()?;
    Some(format!("\"{}\" --startup", exe.display()))
}

pub fn enable() -> Result<(), String> {
    let command = enabled_command().ok_or("Could not find the TRXKR executable.")?;
    let key =
        open_run_key(KEY_SET_VALUE).ok_or("Could not open the Windows startup registry key.")?;
    let name = wide(VALUE_NAME);
    let value = wide(&command);
    let bytes = (value.len() * 2) as u32;
    let status = unsafe {
        RegSetValueExW(
            key,
            name.as_ptr(),
            0,
            REG_SZ,
            value.as_ptr() as *const u8,
            bytes,
        )
    };
    unsafe {
        RegCloseKey(key);
    }
    if status == 0 {
        Ok(())
    } else {
        Err("Windows rejected the startup entry.".into())
    }
}

pub fn disable() -> Result<(), String> {
    let key =
        open_run_key(KEY_SET_VALUE).ok_or("Could not open the Windows startup registry key.")?;
    let name = wide(VALUE_NAME);
    let status = unsafe { RegDeleteValueW(key, name.as_ptr()) };
    unsafe {
        RegCloseKey(key);
    }
    if status == 0 || status == ERROR_FILE_NOT_FOUND {
        Ok(())
    } else {
        Err("Could not remove the startup entry.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_is_quoted_and_has_startup_flag() {
        let cmd = enabled_command().unwrap();
        assert!(cmd.starts_with('"'));
        assert!(cmd.ends_with("\" --startup"));
    }
}
