//! Passwords in the Keychain.

use std::ffi::c_void;
use std::ptr::{null, null_mut};

use super::APP;
use crate::tr::fill;

/// Any Core Foundation object.
type Ref = *const c_void;

#[link(name = "CoreFoundation", kind = "framework")] // not translated
unsafe extern "C" {
    static kCFBooleanTrue: Ref;
    // Structures, of which only the address is needed.
    static kCFTypeDictionaryKeyCallBacks: Callbacks;
    static kCFTypeDictionaryValueCallBacks: Callbacks;
    fn CFStringCreateWithBytes(allocator: Ref, bytes: *const u8, length: isize, encoding: u32, external: u8) -> Ref;
    fn CFDataCreate(allocator: Ref, bytes: *const u8, length: isize) -> Ref;
    fn CFDataGetBytePtr(data: Ref) -> *const u8;
    fn CFDataGetLength(data: Ref) -> isize;
    fn CFDictionaryCreate(allocator: Ref, keys: *const Ref, values: *const Ref, count: isize, key_callbacks: *const Callbacks, value_callbacks: *const Callbacks) -> Ref;
    fn CFRelease(object: Ref);
}

#[link(name = "Security", kind = "framework")] // not translated
unsafe extern "C" {
    static kSecClass: Ref;
    static kSecClassGenericPassword: Ref;
    static kSecAttrService: Ref;
    static kSecAttrAccount: Ref;
    static kSecValueData: Ref;
    static kSecReturnData: Ref;
    fn SecItemCopyMatching(query: Ref, result: *mut Ref) -> i32;
    fn SecItemAdd(attributes: Ref, result: *mut Ref) -> i32;
    fn SecItemUpdate(query: Ref, changes: Ref) -> i32;
    fn SecItemDelete(query: Ref) -> i32;
}

#[repr(C)]
struct Callbacks {
    _private: [u8; 0],
}

const UTF8: u32 = 0x0800_0100;
const SUCCESS: i32 = 0;
const NOT_FOUND: i32 = -25300;

/// An object that we created, and so have to release.
struct Owned(Ref);

impl Drop for Owned {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CFRelease(self.0) }
        }
    }
}

fn string(s: &str) -> Owned {
    Owned(unsafe { CFStringCreateWithBytes(null(), s.as_ptr(), s.len() as isize, UTF8, 0) })
}

fn data(s: &str) -> Owned {
    Owned(unsafe { CFDataCreate(null(), s.as_ptr(), s.len() as isize) })
}

/// It keeps its own hold on what's in it.
fn dictionary(entries: &[(Ref, Ref)]) -> Owned {
    let (keys, values): (Vec<Ref>, Vec<Ref>) = entries.iter().copied().unzip();
    let count = entries.len() as isize;
    Owned(unsafe { CFDictionaryCreate(null(), keys.as_ptr(), values.as_ptr(), count, &raw const kCFTypeDictionaryKeyCallBacks, &raw const kCFTypeDictionaryValueCallBacks) })
}

pub fn secret(name: &str) -> Option<String> {
    let (service, account) = (string(APP), string(name));
    unsafe {
        let query = dictionary(&[(kSecClass, kSecClassGenericPassword), (kSecAttrService, service.0), (kSecAttrAccount, account.0), (kSecReturnData, kCFBooleanTrue)]);
        let mut found = null();
        if SecItemCopyMatching(query.0, &mut found) != SUCCESS || found.is_null() {
            return None;
        }
        let found = Owned(found);
        let (bytes, length) = (CFDataGetBytePtr(found.0), CFDataGetLength(found.0) as usize);
        let bytes = if length == 0 { Vec::new() } else { std::slice::from_raw_parts(bytes, length).to_vec() };
        String::from_utf8(bytes).ok()
    }
}

pub fn set_secret(name: &str, value: Option<&str>) -> Result<(), String> {
    let (service, account) = (string(APP), string(name));
    unsafe {
        // Which entry it is.
        let entry = [(kSecClass, kSecClassGenericPassword), (kSecAttrService, service.0), (kSecAttrAccount, account.0)];
        let query = dictionary(&entry);
        let Some(value) = value else {
            return match SecItemDelete(query.0) {
                SUCCESS | NOT_FOUND => Ok(()),
                e => Err(fill("The Keychain couldn't remove the key (error {error})", &[("error", &e.to_string())])),
            };
        };
        let value = data(value);
        let new = (kSecValueData, value.0);
        let mut status = SecItemUpdate(query.0, dictionary(&[new]).0);
        if status == NOT_FOUND {
            status = SecItemAdd(dictionary(&[entry[0], entry[1], entry[2], new]).0, null_mut());
        }
        if status == SUCCESS { Ok(()) } else { Err(fill("The Keychain couldn't save the key (error {error})", &[("error", &status.to_string())])) }
    }
}
