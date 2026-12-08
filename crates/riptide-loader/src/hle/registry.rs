//! The console model registry answer.
//!
//! The title reads `ConsoleMode` from
//! `HKLM\Software\Microsoft\Windows NT\CurrentVersion\OEM` and maps it to the
//! device type. The value also selects the `gameconfig` platform masks: `0x60`
//! yields `0x41/0x83/0x0B`, anything else `0x47`, and entries tagged with bit
//! `0x08` survive only the former. A host PC registry has no `ConsoleMode`, so
//! every screen entry is filtered out and the scene host stays empty.
//!
//! This module answers only that key and value. Every other registry call is
//! forwarded to the host `advapi32.dll`, so nothing else changes.

#![allow(non_snake_case)] // the names are the advapi32 exports we replace

use std::ffi::c_void;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};

type Key = *mut c_void;
type Status = i32;

const HKEY_LOCAL_MACHINE: usize = 0xFFFF_FFFF_8000_0002;
const KEY: &str = r"Software\Microsoft\Windows NT\CurrentVersion\OEM";
const VALUE: &str = "ConsoleMode";
/// The value the title maps to the console device type (and to the `0x0B` mask).
/// `0x60` is Series S (Lockhart); `0x64` is Series X (Anaconda), the model the
/// reference runs by default. `RIPTIDE_CONSOLE=series-x` selects the latter.
const CONSOLE_MODE: u32 = 0x60;
const CONSOLE_MODE_SERIES_X: u32 = 0x64;

fn console_mode_for(choice: Option<&str>) -> u32 {
    match choice {
        Some(text) if text.eq_ignore_ascii_case("series-x") => CONSOLE_MODE_SERIES_X,
        _ => CONSOLE_MODE,
    }
}

fn console_mode() -> u32 {
    console_mode_for(std::env::var("RIPTIDE_CONSOLE").ok().as_deref())
}

const SUCCESS: Status = 0;
const FILE_NOT_FOUND: Status = 2;
const INVALID_PARAMETER: Status = 87;
const MORE_DATA: Status = 234;
const REG_DWORD: u32 = 4;

/// Stands for our key; never a host handle.
static OEM: u8 = 0;

fn oem() -> Key {
    (&raw const OEM).cast_mut().cast()
}

/// Whether `text` is the wide, NUL-terminated string `expected` (case-insensitive).
fn is(text: *const u16, expected: &str) -> bool {
    if text.is_null() {
        return false;
    }
    let mut chars = expected.chars();
    let mut index = 0usize;
    loop {
        if index > 512 {
            return false;
        }
        // SAFETY: the caller passes a NUL-terminated wide string; the walk stops
        // at its terminator or at the 512-unit bound.
        let unit = unsafe { *text.add(index) };
        match chars.next() {
            None => return unit == 0,
            Some(want) => {
                let want = u16::try_from(want as u32).unwrap_or(u16::MAX);
                let same =
                    unit < 0x80 && want < 0x80 && (unit as u8).eq_ignore_ascii_case(&(want as u8));
                if unit == 0 || !same {
                    return false;
                }
            }
        }
        index += 1;
    }
}

/// The host's own export, resolved once per name.
fn forward(name: &str) -> Option<usize> {
    static ADVAPI32: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let module = *ADVAPI32.get_or_init(|| {
        let wide = wide(b"advapi32.dll");
        // SAFETY: a plain LoadLibraryW of a system DLL.
        (unsafe { LoadLibraryW(wide.as_ptr()) }) as usize
    });
    let module = if module == 0 {
        let wide = wide(b"advapi32.dll");
        // SAFETY: a system DLL name is static ASCII.
        (unsafe { GetModuleHandleW(wide.as_ptr()) }) as usize
    } else {
        module
    };
    if module == 0 {
        return None;
    }
    let mut ascii: Vec<u8> = name.bytes().take(63).collect();
    ascii.push(0);
    // SAFETY: the name is NUL-terminated and the module handle is live.
    unsafe { GetProcAddress(module as _, ascii.as_ptr().cast()) }.map(|proc| proc as usize)
}

fn wide(bytes: &[u8]) -> Vec<u16> {
    bytes.iter().map(|&b| u16::from(b)).chain([0]).collect()
}

/// `RegOpenKeyW(HKEY, LPCWSTR, PHKEY)`.
///
/// # Safety
/// `out` must be writable when non-null; `sub` must be a wide NUL-terminated
/// string when non-null.
pub unsafe extern "system" fn RegOpenKeyW(root: Key, sub: *const u16, out: *mut Key) -> Status {
    if root as usize == HKEY_LOCAL_MACHINE && is(sub, KEY) {
        if out.is_null() {
            return INVALID_PARAMETER;
        }
        // SAFETY: checked non-null above.
        unsafe { out.write(oem()) };
        return SUCCESS;
    }
    let Some(proc) = forward("RegOpenKeyW") else {
        return FILE_NOT_FOUND;
    };
    // SAFETY: the host export has this signature.
    let call: unsafe extern "system" fn(Key, *const u16, *mut Key) -> Status =
        unsafe { std::mem::transmute(proc) };
    unsafe { call(root, sub, out) }
}

/// `RegOpenKeyExW(HKEY, LPCWSTR, DWORD, REGSAM, PHKEY)`.
///
/// # Safety
/// As [`RegOpenKeyW`], with the host's extra two arguments.
pub unsafe extern "system" fn RegOpenKeyExW(
    root: Key,
    sub: *const u16,
    options: u32,
    access: u32,
    out: *mut Key,
) -> Status {
    if root as usize == HKEY_LOCAL_MACHINE && is(sub, KEY) {
        if out.is_null() {
            return INVALID_PARAMETER;
        }
        // SAFETY: checked non-null above.
        unsafe { out.write(oem()) };
        return SUCCESS;
    }
    let Some(proc) = forward("RegOpenKeyExW") else {
        return FILE_NOT_FOUND;
    };
    // SAFETY: the host export has this signature.
    let call: unsafe extern "system" fn(Key, *const u16, u32, u32, *mut Key) -> Status =
        unsafe { std::mem::transmute(proc) };
    unsafe { call(root, sub, options, access, out) }
}

/// `RegQueryValueExW(HKEY, LPCWSTR, LPDWORD, LPDWORD, LPBYTE, LPDWORD)`.
///
/// # Safety
/// `data`/`size` follow the documented contract: `data` may be null to ask for
/// the size, and `size` must be writable.
pub unsafe extern "system" fn RegQueryValueExW(
    key: Key,
    name: *const u16,
    reserved: *mut u32,
    kind: *mut u32,
    data: *mut u8,
    size: *mut u32,
) -> Status {
    if key != oem() || !is(name, VALUE) {
        let Some(proc) = forward("RegQueryValueExW") else {
            return FILE_NOT_FOUND;
        };
        // SAFETY: the host export has this signature.
        let call: unsafe extern "system" fn(
            Key,
            *const u16,
            *mut u32,
            *mut u32,
            *mut u8,
            *mut u32,
        ) -> Status = unsafe { std::mem::transmute(proc) };
        return unsafe { call(key, name, reserved, kind, data, size) };
    }
    if size.is_null() {
        return INVALID_PARAMETER;
    }
    // SAFETY: the caller passes room for the size; read its capacity first.
    let available = unsafe { *size };
    // SAFETY: checked non-null above.
    unsafe { *size = std::mem::size_of::<u32>() as u32 };
    if !kind.is_null() {
        // SAFETY: checked non-null above.
        unsafe { *kind = REG_DWORD };
    }
    if data.is_null() {
        return SUCCESS;
    }
    if available < std::mem::size_of::<u32>() as u32 {
        return MORE_DATA;
    }
    // SAFETY: the caller passes a writable DWORD.
    unsafe { (data as *mut u32).write_unaligned(console_mode()) };
    SUCCESS
}

/// `RegCloseKey(HKEY)`.
///
/// # Safety
/// `key` is a handle the caller opened.
pub unsafe extern "system" fn RegCloseKey(key: Key) -> Status {
    if key == oem() {
        return SUCCESS;
    }
    let Some(proc) = forward("RegCloseKey") else {
        return FILE_NOT_FOUND;
    };
    // SAFETY: the host export has this signature.
    let call: unsafe extern "system" fn(Key) -> Status = unsafe { std::mem::transmute(proc) };
    unsafe { call(key) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    #[test]
    fn the_key_match_is_exact_and_case_insensitive() {
        let key = utf16(KEY);
        assert!(is(key.as_ptr(), KEY));
        assert!(is(key.as_ptr(), &KEY.to_ascii_lowercase()));
        assert!(!is(
            key.as_ptr(),
            "Software\\Microsoft\\Windows NT\\CurrentVersion"
        ));
        assert!(!is(key.as_ptr(), ""));
        assert!(!is(std::ptr::null(), KEY));
    }

    #[test]
    fn the_console_choice_maps_to_its_mode() {
        assert_eq!(console_mode_for(None), 0x60);
        assert_eq!(console_mode_for(Some("series-s")), 0x60);
        assert_eq!(console_mode_for(Some("series-x")), 0x64);
        assert_eq!(console_mode_for(Some("Series-X")), 0x64);
        assert_eq!(console_mode_for(Some("unknown")), 0x60);
    }
}
