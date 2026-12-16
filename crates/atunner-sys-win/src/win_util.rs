use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use atunner_core::error::{AppError, Result};
use atunner_core::ports::RegHive;
use windows::core::{GUID, PCWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_ENUMERATE_SUB_KEYS,
    KEY_QUERY_VALUE, KEY_READ, KEY_SET_VALUE, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE,
    REG_SZ, REG_VALUE_TYPE,
};

pub fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

pub fn path_to_wide_null(p: &Path) -> Vec<u16> {
    p.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub fn from_wide_slice(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

pub fn parse_guid(s: &str) -> Result<GUID> {
    let cleaned = s.trim().trim_matches(|c| c == '{' || c == '}');
    let parts: Vec<&str> = cleaned.split('-').collect();
    if parts.len() != 5 {
        return Err(AppError::Validation(format!("Invalid GUID '{}'", s)));
    }
    let d1 = u32::from_str_radix(parts[0], 16)
        .map_err(|_| AppError::Validation(format!("Invalid GUID '{}'", s)))?;
    let d2 = u16::from_str_radix(parts[1], 16)
        .map_err(|_| AppError::Validation(format!("Invalid GUID '{}'", s)))?;
    let d3 = u16::from_str_radix(parts[2], 16)
        .map_err(|_| AppError::Validation(format!("Invalid GUID '{}'", s)))?;
    let d4_hi = u16::from_str_radix(parts[3], 16)
        .map_err(|_| AppError::Validation(format!("Invalid GUID '{}'", s)))?;
    let d4_lo = u64::from_str_radix(parts[4], 16)
        .map_err(|_| AppError::Validation(format!("Invalid GUID '{}'", s)))?;
    let mut d4 = [0u8; 8];
    d4[0] = (d4_hi >> 8) as u8;
    d4[1] = (d4_hi & 0xFF) as u8;
    d4[2] = ((d4_lo >> 40) & 0xFF) as u8;
    d4[3] = ((d4_lo >> 32) & 0xFF) as u8;
    d4[4] = ((d4_lo >> 24) & 0xFF) as u8;
    d4[5] = ((d4_lo >> 16) & 0xFF) as u8;
    d4[6] = ((d4_lo >> 8) & 0xFF) as u8;
    d4[7] = (d4_lo & 0xFF) as u8;
    Ok(GUID::from_values(d1, d2, d3, d4))
}

pub fn format_guid(g: &GUID) -> String {
    format!(
        "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        g.data1,
        g.data2,
        g.data3,
        g.data4[0],
        g.data4[1],
        g.data4[2],
        g.data4[3],
        g.data4[4],
        g.data4[5],
        g.data4[6],
        g.data4[7],
    )
}

fn hkey_from_hive(hive: RegHive) -> HKEY {
    match hive {
        RegHive::LocalMachine => HKEY_LOCAL_MACHINE,
        RegHive::CurrentUser => HKEY_CURRENT_USER,
    }
}

struct RegKeyGuard(HKEY);
impl Drop for RegKeyGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

pub fn reg_key_exists(hive: RegHive, path: &str) -> bool {
    let wpath = to_wide_null(path);
    let mut hkey = HKEY::default();
    let res = unsafe {
        RegOpenKeyExW(
            hkey_from_hive(hive),
            PCWSTR(wpath.as_ptr()),
            Some(0),
            KEY_READ,
            &mut hkey,
        )
    };
    if res.is_ok() {
        let _guard = RegKeyGuard(hkey);
        true
    } else {
        false
    }
}

pub fn reg_read_dword(hive: RegHive, path: &str, name: &str) -> Result<Option<u32>> {
    let wpath = to_wide_null(path);
    let wname = to_wide_null(name);
    let mut hkey = HKEY::default();
    let open = unsafe {
        RegOpenKeyExW(
            hkey_from_hive(hive),
            PCWSTR(wpath.as_ptr()),
            Some(0),
            KEY_QUERY_VALUE,
            &mut hkey,
        )
    };
    if open.is_err() {
        return Ok(None);
    }
    let _guard = RegKeyGuard(hkey);

    let mut val: u32 = 0;
    let mut val_len: u32 = std::mem::size_of::<u32>() as u32;
    let mut val_type = REG_VALUE_TYPE::default();
    let res = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(wname.as_ptr()),
            None,
            Some(&mut val_type),
            Some(&mut val as *mut u32 as *mut u8),
            Some(&mut val_len),
        )
    };
    if res.is_err() {
        return Ok(None);
    }
    Ok(Some(val))
}

pub fn reg_read_string(hive: RegHive, path: &str, name: &str) -> Result<Option<String>> {
    let wpath = to_wide_null(path);
    let wname = to_wide_null(name);
    let mut hkey = HKEY::default();
    let open = unsafe {
        RegOpenKeyExW(
            hkey_from_hive(hive),
            PCWSTR(wpath.as_ptr()),
            Some(0),
            KEY_QUERY_VALUE,
            &mut hkey,
        )
    };
    if open.is_err() {
        return Ok(None);
    }
    let _guard = RegKeyGuard(hkey);

    let mut byte_len: u32 = 0;
    let mut val_type = REG_VALUE_TYPE::default();
    let probe = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(wname.as_ptr()),
            None,
            Some(&mut val_type),
            None,
            Some(&mut byte_len),
        )
    };
    if probe.is_err() || byte_len == 0 {
        return Ok(None);
    }

    let mut buf = vec![0u16; (byte_len as usize).div_ceil(2) + 1];
    let mut actual = (buf.len() * 2) as u32;
    let read = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(wname.as_ptr()),
            None,
            Some(&mut val_type),
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut actual),
        )
    };
    if read.is_err() {
        return Ok(None);
    }
    if val_type != REG_SZ && val_type.0 != 2 && val_type.0 != 7 {
        return Ok(None);
    }
    let val = if val_type.0 == 7 {
        let char_len = (actual as usize / 2).min(buf.len());
        buf[..char_len]
            .split(|&c| c == 0)
            .filter(|part| !part.is_empty())
            .map(|part| String::from_utf16_lossy(part).trim().to_string())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(",")
    } else {
        from_wide_slice(&buf).trim().to_string()
    };
    if val.is_empty() {
        Ok(None)
    } else {
        Ok(Some(val))
    }
}

pub fn reg_write_dword(hive: RegHive, path: &str, name: &str, val: u32) -> Result<()> {
    let wpath = to_wide_null(path);
    let wname = to_wide_null(name);
    let mut hkey = HKEY::default();
    unsafe {
        RegCreateKeyExW(
            hkey_from_hive(hive),
            PCWSTR(wpath.as_ptr()),
            Some(0),
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
    }
    .ok()
    .map_err(|e| AppError::platform("RegCreateKeyExW", format!("{}: {}", path, e)))?;
    let _guard = RegKeyGuard(hkey);

    let bytes = val.to_le_bytes();
    unsafe { RegSetValueExW(hkey, PCWSTR(wname.as_ptr()), Some(0), REG_DWORD, Some(&bytes)) }
        .ok()
        .map_err(|e| AppError::platform("RegSetValueExW", format!("{}\\{}: {}", path, name, e)))?;
    Ok(())
}

pub fn reg_delete_value(hive: RegHive, path: &str, name: &str) -> Result<()> {
    let wpath = to_wide_null(path);
    let wname = to_wide_null(name);
    let mut hkey = HKEY::default();
    let open = unsafe {
        RegOpenKeyExW(
            hkey_from_hive(hive),
            PCWSTR(wpath.as_ptr()),
            Some(0),
            KEY_SET_VALUE,
            &mut hkey,
        )
    };
    if open == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    if open.is_err() {
        return Err(AppError::platform(
            "RegOpenKeyExW(delete)",
            format!("{}: {:?}", path, open),
        ));
    }
    let _guard = RegKeyGuard(hkey);
    let del = unsafe { RegDeleteValueW(hkey, PCWSTR(wname.as_ptr())) };
    if del == ERROR_SUCCESS || del == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    Err(AppError::platform(
        "RegDeleteValueW",
        format!("{}\\{}: {:?}", path, name, del),
    ))
}

pub fn reg_enum_subkeys(hive: RegHive, path: &str) -> Result<Vec<String>> {
    let wpath = to_wide_null(path);
    let mut hkey = HKEY::default();
    let open = unsafe {
        RegOpenKeyExW(
            hkey_from_hive(hive),
            PCWSTR(wpath.as_ptr()),
            Some(0),
            KEY_ENUMERATE_SUB_KEYS,
            &mut hkey,
        )
    };
    if open.is_err() {
        return Ok(Vec::new());
    }
    let _guard = RegKeyGuard(hkey);

    let mut out = Vec::new();
    let mut idx = 0u32;
    let mut name_buf = [0u16; 256];
    loop {
        let mut len = name_buf.len() as u32;
        let res = unsafe {
            RegEnumKeyExW(
                hkey,
                idx,
                Some(windows::core::PWSTR(name_buf.as_mut_ptr())),
                &mut len,
                None,
                None,
                None,
                None,
            )
        };
        if res.is_err() {
            break;
        }
        out.push(String::from_utf16_lossy(&name_buf[..len as usize]));
        idx += 1;
    }
    Ok(out)
}
