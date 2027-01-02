//! What a crash report needs of Windows.

use std::ffi::c_void;
use std::ptr::{null, null_mut};

use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

#[repr(C)]
struct Version {
    size: u32,
    major: u32,
    minor: u32,
    build: u32,
    platform: u32,
    pack: [u16; 128],
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn RtlCaptureStackBackTrace(skip: u32, count: u32, to: *mut *mut c_void, hash: *mut u32) -> u16;
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn RtlGetVersion(v: *mut Version) -> i32;
}

/// Such as "Windows 11 (26300)". The usual ways tell a program an older one.
pub fn system() -> String {
    let mut v = Version { size: size_of::<Version>() as u32, major: 0, minor: 0, build: 0, platform: 0, pack: [0; 128] };
    unsafe { RtlGetVersion(&mut v) };
    // Windows 11 still says 10.
    let name = if v.major == 10 && v.build >= 22000 { 11 } else { v.major };
    format!("Windows {name} ({})", v.build) // not translated
}

/// The places in the program that were being called, the last first. Their names are in `hovirka.pdb`, kept with each
/// release: see `packaging/windows/where.ps1`.
pub fn calls() -> Vec<String> {
    let mut at = [null_mut(); 62];
    unsafe {
        let n = RtlCaptureStackBackTrace(0, at.len() as u32, at.as_mut_ptr(), null_mut());
        let base = GetModuleHandleW(null()) as usize;
        // The program's size in memory, from its own header.
        let header = base + *((base + 0x3c) as *const u32) as usize;
        let size = *((header + 0x50) as *const u32) as usize;
        at[..n as usize].iter().map(|&a| (a as usize).wrapping_sub(base)).filter(|&a| a < size).map(|a| format!("hovirka+{a:#x}")).collect()
    }
}
