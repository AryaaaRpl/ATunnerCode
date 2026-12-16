use atunner_core::error::{AppError, Result};
use atunner_core::ports::SecretStore;
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};

const V2_ENTROPY: &[u8] = b"ATunnerCode.v2.DPAPI.Entropy";

struct LocalMemGuard(*mut u8);
impl Drop for LocalMemGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = LocalFree(Some(HLOCAL(self.0.cast())));
            }
        }
    }
}

pub struct WinDpapiSecretStore;

impl WinDpapiSecretStore {
    fn unprotect_with_entropy(cipher: &[u8], entropy: Option<&[u8]>) -> Result<Vec<u8>> {
        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: cipher.len() as u32,
            pbData: cipher.as_ptr() as *mut u8,
        };
        let mut entropy_blob = entropy.map(|e| CRYPT_INTEGER_BLOB {
            cbData: e.len() as u32,
            pbData: e.as_ptr() as *mut u8,
        });
        let mut out_blob = CRYPT_INTEGER_BLOB::default();

        unsafe {
            CryptUnprotectData(
                &in_blob,
                None,
                entropy_blob.as_mut().map(|b| b as *const _),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        }
        .map_err(|e| AppError::Secret(format!("CryptUnprotectData failed: {}", e)))?;

        let _guard = LocalMemGuard(out_blob.pbData);
        let bytes = unsafe {
            std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize).to_vec()
        };
        Ok(bytes)
    }
}

impl SecretStore for WinDpapiSecretStore {
    fn encrypt(&self, plaintext: &str) -> Result<String> {
        let trimmed = plaintext.trim();
        if trimmed.is_empty() {
            return Ok(String::new());
        }
        let plain_bytes = trimmed.as_bytes();
        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: plain_bytes.len() as u32,
            pbData: plain_bytes.as_ptr() as *mut u8,
        };
        let entropy_blob = CRYPT_INTEGER_BLOB {
            cbData: V2_ENTROPY.len() as u32,
            pbData: V2_ENTROPY.as_ptr() as *mut u8,
        };
        let mut out_blob = CRYPT_INTEGER_BLOB::default();

        unsafe {
            CryptProtectData(
                &in_blob,
                None,
                Some(&entropy_blob),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        }
        .map_err(|e| AppError::Secret(format!("CryptProtectData failed: {}", e)))?;

        let _guard = LocalMemGuard(out_blob.pbData);
        let encrypted =
            unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) };
        Ok(BASE64.encode(encrypted))
    }

    fn decrypt(&self, ciphertext_b64: &str) -> Result<String> {
        let trimmed = ciphertext_b64.trim();
        if trimmed.is_empty() {
            return Ok(String::new());
        }
        let cipher = BASE64
            .decode(trimmed)
            .map_err(|e| AppError::Secret(format!("Invalid base64 DPAPI blob: {}", e)))?;

        // First try v2 app entropy; fallback to legacy C# .NET ProtectedData (no entropy).
        let plain_bytes = match Self::unprotect_with_entropy(&cipher, Some(V2_ENTROPY)) {
            Ok(b) => b,
            Err(_) => Self::unprotect_with_entropy(&cipher, None)?,
        };

        String::from_utf8(plain_bytes)
            .map_err(|e| AppError::Secret(format!("Decrypted secret is not valid UTF-8: {}", e)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpapi_round_trip_and_legacy_no_entropy_fallback() {
        let store = WinDpapiSecretStore;
        let secret = "AIzaSy-Test-RoundTrip-Key-12345";
        let enc = store.encrypt(secret).unwrap();
        assert_ne!(enc, secret);
        assert_eq!(store.decrypt(&enc).unwrap(), secret);

        // Simulate legacy C# ProtectedData.Protect(bytes, null, CurrentUser)
        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: secret.len() as u32,
            pbData: secret.as_ptr() as *mut u8,
        };
        let mut out_blob = CRYPT_INTEGER_BLOB::default();
        unsafe {
            CryptProtectData(
                &in_blob,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
            .unwrap();
        }
        let _guard = LocalMemGuard(out_blob.pbData);
        let legacy_b64 = BASE64.encode(unsafe {
            std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize)
        });

        assert_eq!(store.decrypt(&legacy_b64).unwrap(), secret);
    }
}
