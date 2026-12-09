use crate::theme::ThemeMode;

#[cfg(windows)]
mod win_reg {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    const HKEY_CURRENT_USER: isize = -2147483647; // 0x80000001
    const KEY_WRITE: u32 = 0x20006;
    const REG_SZ: u32 = 1;
    const RRF_RT_REG_SZ: u32 = 0x00000002;
    const SUBKEY: &str = "Software\\Wizzymark";
    const VALUE_NAME: &str = "Theme";

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegCreateKeyExW(
            hkey: isize,
            subkey: *const u16,
            reserved: u32,
            class: *const u16,
            options: u32,
            sam_desired: u32,
            security_attributes: *const core::ffi::c_void,
            result: *mut isize,
            disposition: *mut u32,
        ) -> i32;
        fn RegSetValueExW(
            hkey: isize,
            value_name: *const u16,
            reserved: u32,
            value_type: u32,
            data: *const u8,
            data_len: u32,
        ) -> i32;
        fn RegGetValueW(
            hkey: isize,
            subkey: *const u16,
            value_name: *const u16,
            flags: u32,
            value_type: *mut u32,
            data: *mut core::ffi::c_void,
            data_len: *mut u32,
        ) -> i32;
        fn RegCloseKey(hkey: isize) -> i32;
    }

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    pub fn read_theme_str() -> Option<String> {
        let subkey = to_wide(SUBKEY);
        let value = to_wide(VALUE_NAME);
        let mut buf = [0u16; 32];
        let mut byte_len = (buf.len() * 2) as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                ptr::null_mut(),
                buf.as_mut_ptr().cast(),
                &mut byte_len,
            )
        };
        if status != 0 {
            return None;
        }
        let u16_len = (byte_len as usize / 2).saturating_sub(1);
        Some(String::from_utf16_lossy(&buf[..u16_len]))
    }

    pub fn write_theme_str(val: &str) {
        let subkey = to_wide(SUBKEY);
        let value = to_wide(VALUE_NAME);
        let data = to_wide(val);
        let mut hkey: isize = 0;
        let status = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                ptr::null(),
                0,
                KEY_WRITE,
                ptr::null(),
                &mut hkey,
                ptr::null_mut(),
            )
        };
        if status != 0 {
            return;
        }
        unsafe {
            let _ = RegSetValueExW(
                hkey,
                value.as_ptr(),
                0,
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * 2) as u32,
            );
            let _ = RegCloseKey(hkey);
        }
    }
}

pub fn load_saved_theme() -> ThemeMode {
    #[cfg(windows)]
    {
        match win_reg::read_theme_str().as_deref() {
            Some("light") => ThemeMode::Light,
            Some("dark") => ThemeMode::Dark,
            _ => ThemeMode::Dark,
        }
    }
    #[cfg(not(windows))]
    {
        ThemeMode::Dark
    }
}

pub fn save_theme(mode: ThemeMode) {
    #[cfg(windows)]
    {
        let value = match mode {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        };
        win_reg::write_theme_str(value);
    }
    #[cfg(not(windows))]
    {
        let _ = mode;
    }
}

fn recovery_file_path() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("APPDATA").map(std::path::PathBuf::from))?;
    Some(base.join("Wizzymark").join("recovery.json"))
}

pub fn load_recovery_json() -> Option<String> {
    let path = recovery_file_path()?;
    std::fs::read_to_string(path).ok()
}

pub fn save_recovery_json(json: &str) {
    let Some(path) = recovery_file_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, json).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

pub fn clear_recovery_file() {
    if let Some(path) = recovery_file_path() {
        let _ = std::fs::remove_file(path);
    }
}
