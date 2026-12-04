//! The Windows loader calls the title makes, with our console modules behind
//! them.
//!
//! The title does not import `xgameruntime.dll`; it calls
//! `LoadLibraryExW("xgameruntime.dll")` and `GetProcAddress` for the exports it
//! needs. Left to the host, that load fails and the title asserts. This module
//! answers console DLL names with a pseudo handle, resolves HLE exports from
//! that handle, and logs every name we do not implement as
//! `MISSING-EXPORT <dll>!<name> from <module>+0x<rva>` before returning null.
//!
//! A null is the right failure shape for `GetProcAddress`: the title decides
//! whether an export it asked for is optional. A non-null stub would let it
//! call a function that does not exist and move the failure away from the name.
//!
//! Behavioural reference: `victory-hle/src/modules/kernel.rs:107-178, 302-330`.

use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

use super::text::{MAX_TEXT_UNITS, narrow_text, wide_text};

use windows_sys::Win32::System::LibraryLoader::{
    GetModuleHandleA as HostGetModuleHandleA, GetModuleHandleW as HostGetModuleHandleW,
    GetProcAddress as HostGetProcAddress, LoadLibraryExA as HostLoadLibraryExA,
    LoadLibraryExW as HostLoadLibraryExW,
};

// `windows-sys` 0.61 does not declare `FreeLibrary`; the host call is here so
// the console-module and title-image paths can answer without unloading.
#[link(name = "kernel32")]
unsafe extern "system" {
    #[link_name = "FreeLibrary"]
    fn host_free_library(module: *mut c_void) -> i32;
}

use super::{HleExport, HleModule};

#[derive(Default)]
struct PseudoModules {
    by_name: HashMap<String, usize>,
    by_handle: HashMap<usize, String>,
}

static PSEUDO: OnceLock<Mutex<PseudoModules>> = OnceLock::new();
static MISSING: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

fn pseudo_modules() -> std::sync::MutexGuard<'static, PseudoModules> {
    PSEUDO
        .get_or_init(|| Mutex::new(PseudoModules::default()))
        .lock()
        .unwrap_or_else(|error| error.into_inner())
}

/// `name.dll`, lower-case, as the loader compares module names.
fn module_file(name: &str) -> Option<String> {
    let file = name.rsplit(['\\', '/']).next()?.trim();
    if file.is_empty() {
        return None;
    }
    let file = if file.contains('.') {
        file.to_owned()
    } else {
        format!("{file}.dll")
    };
    Some(file.to_ascii_lowercase())
}

/// A stable, non-null handle for one of our modules. It is a leaked one-byte
/// allocation, so it can never collide with a mapped image and is never freed.
fn pseudo_for(file: &str) -> usize {
    let mut pseudo = pseudo_modules();
    if let Some(handle) = pseudo.by_name.get(file) {
        return *handle;
    }
    let handle = Box::leak(Box::new(0u8)) as *mut u8 as usize;
    pseudo.by_name.insert(file.to_owned(), handle);
    pseudo.by_handle.insert(handle, file.to_owned());
    handle
}

fn pseudo_name(handle: usize) -> Option<String> {
    pseudo_modules().by_handle.get(&handle).cloned()
}

/// Whether `address` is one of the stable pseudo handles this layer handed out.
pub fn is_pseudo_handle(address: usize) -> bool {
    pseudo_modules().by_handle.contains_key(&address)
}

/// Resolves a console DLL name to a pseudo handle or one of our title images.
fn console_module(name: &str) -> Option<usize> {
    let file = module_file(name)?;
    if super::serves(&file) {
        return Some(pseudo_for(&file));
    }
    crate::boot::module_base(&file)
}

fn note_missing_export(dll: &str, name: &str) {
    let key = format!("{dll}!{name}");
    let first = MISSING
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .insert(key);
    if first {
        let caller = crate::thunks::caller();
        let from = if crate::boot::describe(caller).starts_with("0x") {
            "unknown".to_string()
        } else {
            crate::boot::describe(caller)
        };
        eprintln!("MISSING-EXPORT {dll}!{name} from {from} -> null");
        tracing::error!(dll, name, from = %from, "MISSING-EXPORT");
    }
}

extern "system" fn load_library_ex_w(
    name: *const u16,
    reserved: *mut c_void,
    flags: u32,
) -> *mut c_void {
    if !name.is_null() {
        // SAFETY: checked non-null; the helper caps the NUL walk.
        let Some(text) = (unsafe { wide_text(name, MAX_TEXT_UNITS) }) else {
            return std::ptr::null_mut();
        };
        if let Some(module) = console_module(&text) {
            return module as *mut c_void;
        }
    }
    // SAFETY: the title's own arguments, passed to the host loader unchanged.
    unsafe { HostLoadLibraryExW(name, reserved, flags) }
}

extern "system" fn load_library_ex_a(
    name: *const u8,
    reserved: *mut c_void,
    flags: u32,
) -> *mut c_void {
    if !name.is_null() {
        // SAFETY: checked non-null; the helper caps the NUL walk.
        let Some(text) = (unsafe { narrow_text(name, MAX_TEXT_UNITS) }) else {
            return std::ptr::null_mut();
        };
        if let Some(module) = console_module(&text) {
            return module as *mut c_void;
        }
    }
    // SAFETY: the title's own arguments, passed to the host loader unchanged.
    unsafe { HostLoadLibraryExA(name, reserved, flags) }
}

extern "system" fn load_library_w(name: *const u16) -> *mut c_void {
    load_library_ex_w(name, std::ptr::null_mut(), 0)
}

extern "system" fn load_library_a(name: *const u8) -> *mut c_void {
    load_library_ex_a(name, std::ptr::null_mut(), 0)
}

extern "system" fn get_proc_address(module: *mut c_void, name: *const u8) -> *mut c_void {
    if let Some(dll) = pseudo_name(module as usize) {
        // Values below 0x10000 are ordinals; our modules export by name only.
        if (name as usize) < 0x1_0000 {
            note_missing_export(&dll, &format!("#{}", name as usize));
            return std::ptr::null_mut();
        }
        if name.is_null() {
            return std::ptr::null_mut();
        }
        // SAFETY: checked non-null; the helper caps the NUL walk.
        let Some(text) = (unsafe { narrow_text(name, MAX_TEXT_UNITS) }) else {
            return std::ptr::null_mut();
        };
        if let Some(address) = super::resolve_name(&dll, &text) {
            return address as *mut c_void;
        }
        note_missing_export(&dll, &text);
        return std::ptr::null_mut();
    }
    // SAFETY: a real module handle and a name/ordinal the title owns.
    match unsafe { HostGetProcAddress(module, name) } {
        Some(address) => address as *const () as *mut c_void,
        None => std::ptr::null_mut(),
    }
}

extern "system" fn get_module_handle_w(name: *const u16) -> *mut c_void {
    if !name.is_null() {
        // SAFETY: checked non-null; the helper caps the NUL walk.
        let Some(text) = (unsafe { wide_text(name, MAX_TEXT_UNITS) }) else {
            return std::ptr::null_mut();
        };
        if let Some(module) = console_module(&text) {
            return module as *mut c_void;
        }
    }
    // SAFETY: the title's own argument, passed to the host unchanged.
    unsafe { HostGetModuleHandleW(name) }
}

extern "system" fn get_module_handle_a(name: *const u8) -> *mut c_void {
    if !name.is_null() {
        // SAFETY: checked non-null; the helper caps the NUL walk.
        let Some(text) = (unsafe { narrow_text(name, MAX_TEXT_UNITS) }) else {
            return std::ptr::null_mut();
        };
        if let Some(module) = console_module(&text) {
            return module as *mut c_void;
        }
    }
    // SAFETY: the title's own argument, passed to the host unchanged.
    unsafe { HostGetModuleHandleA(name) }
}

extern "system" fn free_library(module: *mut c_void) -> i32 {
    if pseudo_name(module as usize).is_some() || crate::boot::is_loaded_module(module as usize) {
        // Console modules are static, and title images stay mapped: the
        // translator keeps both loaded for the life of the process.
        return 1;
    }
    // SAFETY: a real module handle the title loaded.
    unsafe { host_free_library(module) }
}

pub fn module() -> HleModule {
    HleModule {
        dlls: &[
            "api-ms-win-core-libraryloader-l1-2-0.dll",
            "api-ms-win-core-libraryloader-l1-2-1.dll",
            "kernel32.dll",
        ],
        exports: vec![
            HleExport {
                name: "LoadLibraryExW",
                address: load_library_ex_w as *const () as usize,
            },
            HleExport {
                name: "LoadLibraryExA",
                address: load_library_ex_a as *const () as usize,
            },
            HleExport {
                name: "LoadLibraryW",
                address: load_library_w as *const () as usize,
            },
            HleExport {
                name: "LoadLibraryA",
                address: load_library_a as *const () as usize,
            },
            HleExport {
                name: "GetProcAddress",
                address: get_proc_address as *const () as usize,
            },
            HleExport {
                name: "GetModuleHandleW",
                address: get_module_handle_w as *const () as usize,
            },
            HleExport {
                name: "GetModuleHandleA",
                address: get_module_handle_a as *const () as usize,
            },
            HleExport {
                name: "FreeLibrary",
                address: free_library as *const () as usize,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_compared_as_file_names() {
        assert_eq!(
            module_file("XGameRuntime.DLL").as_deref(),
            Some("xgameruntime.dll")
        );
        assert_eq!(
            module_file(r"C:\x\y\xgameruntime").as_deref(),
            Some("xgameruntime.dll")
        );
        assert_eq!(module_file(""), None);
    }

    #[test]
    fn a_console_module_gets_a_stable_pseudo_handle() {
        let first = console_module("xgameruntime.dll").expect("console module");
        let second = console_module("XGameRuntime").expect("console module");
        assert_eq!(first, second);
        assert_eq!(pseudo_name(first).as_deref(), Some("xgameruntime.dll"));
        assert_ne!(first, 0);
    }

    #[test]
    fn an_unknown_host_module_is_not_a_pseudo_handle() {
        assert!(console_module("definitely-not-a-console-module.dll").is_none());
    }
    #[test]
    fn load_library_refuses_an_unterminated_wide_name() {
        let name = vec![u16::from(b'x'); MAX_TEXT_UNITS];
        assert!(load_library_ex_w(name.as_ptr(), std::ptr::null_mut(), 0).is_null());
    }
}
