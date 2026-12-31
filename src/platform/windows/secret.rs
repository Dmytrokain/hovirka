//! Passwords in the Windows Credential Manager.

use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{ERROR_NOT_FOUND, GetLastError};
use windows_sys::Win32::Security::Credentials::*;

use super::APP;
use crate::tr::{fill, tr};

/// Null-terminated UTF-16. The name says whose entry it is to whoever looks into the Credential Manager.
fn target(name: &str) -> Vec<u16> {
    format!("{APP}: {name}").encode_utf16().chain([0]).collect()
}

pub fn secret(name: &str) -> Option<String> {
    let target = target(name);
    let mut found: *mut CREDENTIALW = null_mut();
    unsafe {
        if CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut found) == 0 {
            return None;
        }
        let credential = found.as_ref()?;
        let (blob, size) = (credential.CredentialBlob, credential.CredentialBlobSize as usize);
        // An empty one may come without a pointer.
        let bytes = if size == 0 || blob.is_null() { Vec::new() } else { std::slice::from_raw_parts(blob, size).to_vec() };
        CredFree(found.cast());
        String::from_utf8(bytes).ok()
    }
}

pub fn set_secret(name: &str, value: Option<&str>) -> Result<(), String> {
    let mut target = target(name);
    unsafe {
        let Some(value) = value else {
            if CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) != 0 {
                return Ok(());
            }
            return match GetLastError() {
                ERROR_NOT_FOUND => Ok(()),
                e => Err(fill("Windows couldn't remove the key (error {error})", &[("error", &e.to_string())])),
            };
        };
        let mut credential: CREDENTIALW = std::mem::zeroed();
        credential.Type = CRED_TYPE_GENERIC;
        credential.TargetName = target.as_mut_ptr();
        credential.CredentialBlobSize = u32::try_from(value.len()).map_err(|_| tr("The key is too long"))?;
        credential.CredentialBlob = value.as_ptr().cast_mut(); // only read
        credential.Persist = CRED_PERSIST_LOCAL_MACHINE;
        if CredWriteW(&credential, 0) == 0 {
            return Err(fill("Windows couldn't save the key (error {error})", &[("error", &GetLastError().to_string())]));
        }
    }
    Ok(())
}
