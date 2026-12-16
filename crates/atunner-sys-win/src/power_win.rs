use atunner_core::error::{AppError, Result};
use atunner_core::ports::{ActivePowerScheme, DpstAdapterState, PowerBackend, RegHive};
use windows::core::GUID;
use windows::Win32::Foundation::{LocalFree, HLOCAL, WIN32_ERROR};
use windows::Win32::System::Power::{
    PowerGetActiveScheme, PowerReadACValueIndex, PowerReadDCValueIndex, PowerReadFriendlyName,
    PowerSetActiveScheme, PowerWriteACValueIndex, PowerWriteDCValueIndex,
};

use crate::win_util::{
    format_guid, parse_guid, reg_enum_subkeys, reg_read_dword, reg_read_string, reg_write_dword,
};

const DISPLAY_CLASS_BASE: &str =
    r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";

struct LocalGuidGuard(*mut GUID);
impl Drop for LocalGuidGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = LocalFree(Some(HLOCAL(self.0.cast())));
            }
        }
    }
}

pub struct WinPowerBackend;

impl WinPowerBackend {
    fn read_friendly_name(scheme: &GUID) -> String {
        let mut size: u32 = 0;
        let probe = unsafe {
            PowerReadFriendlyName(None, Some(scheme), None, None, None, &mut size)
        };
        if probe.is_err() || size == 0 {
            return "Balanced".into();
        }
        let mut buf = vec![0u8; size as usize];
        let ok = unsafe {
            PowerReadFriendlyName(
                None,
                Some(scheme),
                None,
                None,
                Some(buf.as_mut_ptr()),
                &mut size,
            )
        };
        if ok.is_err() {
            return "Balanced".into();
        }
        let u16s: Vec<u16> = buf
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&[lo, hi]| u16::from_le_bytes([lo, hi]))
            .collect();
        let len = u16s.iter().position(|&c| c == 0).unwrap_or(u16s.len());
        let name = String::from_utf16_lossy(&u16s[..len]).trim().to_string();
        if name.is_empty() {
            "Balanced".into()
        } else {
            name
        }
    }

    fn enumerate_intel_display_adapters() -> Result<Vec<DpstAdapterState>> {
        let subkeys = reg_enum_subkeys(RegHive::LocalMachine, DISPLAY_CLASS_BASE)?;
        let mut found = Vec::new();
        for sub in subkeys {
            if sub.len() != 4 || !sub.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let idx = sub.parse::<u32>().unwrap_or(99);
            if idx > 15 {
                continue;
            }
            let full_path = format!(r"{}\{}", DISPLAY_CLASS_BASE, sub);
            let provider = reg_read_string(RegHive::LocalMachine, &full_path, "ProviderName")?
                .unwrap_or_default();
            if !provider.to_ascii_lowercase().contains("intel") {
                continue;
            }
            if let Some(ftc) =
                reg_read_dword(RegHive::LocalMachine, &full_path, "FeatureTestControl")?
            {
                found.push(DpstAdapterState {
                    subkey: sub,
                    provider_name: provider,
                    feature_test_control: ftc,
                    dpst_enabled: (ftc & 0x10) == 0,
                });
            }
        }
        Ok(found)
    }
}

impl PowerBackend for WinPowerBackend {
    fn get_active_scheme(&self) -> Result<ActivePowerScheme> {
        let mut guid_ptr: *mut GUID = std::ptr::null_mut();
        unsafe { PowerGetActiveScheme(None, &mut guid_ptr) }
            .ok()
            .map_err(|e| AppError::platform("PowerGetActiveScheme", e.to_string()))?;
        let _guard = LocalGuidGuard(guid_ptr);
        if guid_ptr.is_null() {
            return Err(AppError::platform(
                "PowerGetActiveScheme",
                "Returned null GUID pointer",
            ));
        }
        let guid = unsafe { *guid_ptr };
        let friendly_name = Self::read_friendly_name(&guid);
        Ok(ActivePowerScheme {
            guid: format_guid(&guid),
            friendly_name,
        })
    }

    fn read_value(&self, scheme: &str, subgroup: &str, setting: &str, ac: bool) -> Result<u32> {
        let scheme_g = parse_guid(scheme)?;
        let sub_g = parse_guid(subgroup)?;
        let set_g = parse_guid(setting)?;
        let mut val: u32 = 0;
        let res = if ac {
            unsafe {
                PowerReadACValueIndex(None, Some(&scheme_g), Some(&sub_g), Some(&set_g), &mut val)
            }
        } else {
            WIN32_ERROR(unsafe {
                PowerReadDCValueIndex(None, Some(&scheme_g), Some(&sub_g), Some(&set_g), &mut val)
            })
        };
        res.ok()
            .map_err(|e| AppError::platform("PowerReadValueIndex", e.to_string()))?;
        Ok(val)
    }

    fn write_value(
        &self,
        scheme: &str,
        subgroup: &str,
        setting: &str,
        ac: bool,
        value: u32,
    ) -> Result<()> {
        let scheme_g = parse_guid(scheme)?;
        let sub_g = parse_guid(subgroup)?;
        let set_g = parse_guid(setting)?;
        let res = if ac {
            unsafe { PowerWriteACValueIndex(None, &scheme_g, Some(&sub_g), Some(&set_g), value) }
        } else {
            WIN32_ERROR(unsafe {
                PowerWriteDCValueIndex(None, &scheme_g, Some(&sub_g), Some(&set_g), value)
            })
        };
        res.ok()
            .map_err(|e| AppError::platform("PowerWriteValueIndex", e.to_string()))?;
        Ok(())
    }

    fn set_active_scheme(&self, scheme: &str) -> Result<()> {
        let scheme_g = parse_guid(scheme)?;
        unsafe { PowerSetActiveScheme(None, Some(&scheme_g)) }
            .ok()
            .map_err(|e| AppError::platform("PowerSetActiveScheme", e.to_string()))?;
        Ok(())
    }

    fn read_intel_dpst(&self) -> Result<Vec<DpstAdapterState>> {
        Self::enumerate_intel_display_adapters()
    }

    fn write_intel_dpst(&self, enable: bool) -> Result<Vec<DpstAdapterState>> {
        let mut adapters = Self::enumerate_intel_display_adapters()?;
        for adapter in &mut adapters {
            let updated = if enable {
                adapter.feature_test_control & !0x10
            } else {
                adapter.feature_test_control | 0x10
            };
            let full_path = format!(r"{}\{}", DISPLAY_CLASS_BASE, adapter.subkey);
            reg_write_dword(
                RegHive::LocalMachine,
                &full_path,
                "FeatureTestControl",
                updated,
            )?;
            adapter.feature_test_control = updated;
            adapter.dpst_enabled = (updated & 0x10) == 0;
        }
        Ok(adapters)
    }

    fn write_intel_dpst_raw(&self, subkey: &str, feature_test_control: u32) -> Result<()> {
        if subkey.len() != 4 || !subkey.chars().all(|c| c.is_ascii_digit()) {
            return Err(AppError::Validation(format!(
                "Invalid display subkey '{}'",
                subkey
            )));
        }
        let full_path = format!(r"{}\{}", DISPLAY_CLASS_BASE, subkey);
        reg_write_dword(
            RegHive::LocalMachine,
            &full_path,
            "FeatureTestControl",
            feature_test_control,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_active_power_scheme_natively_without_powercfg() {
        let scheme = WinPowerBackend.get_active_scheme().unwrap();
        assert_eq!(scheme.guid.len(), 36);
        assert!(!scheme.friendly_name.is_empty());
        assert!(!scheme.friendly_name.starts_with('@'));
    }
}
