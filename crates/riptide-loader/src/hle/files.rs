//! Path-taking file APIs, logged and forwarded to the host.
//!
//! G: and T: are per-process DOS devices (ADR 0011), so the host resolves them; this
//! layer does not rewrite paths. It logs the first use of each `(api, path)` with the
//! caller's module+RVA, which is how the failing `appdata0.rpf` root is traced.
//!
//! Only the path-taking calls the title imports are wrapped. Non-path calls
//! (`ReadFile`, `WriteFile`, …) stay on the host.

use std::collections::HashSet;
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

use windows_sys::Win32::Storage::FileSystem::{
    CreateDirectoryW as HostCreateDirectoryW, CreateFileW as HostCreateFileW,
    DeleteFileW as HostDeleteFileW, FindFirstFileW as HostFindFirstFileW,
    GetFileAttributesExW as HostGetFileAttributesExW, GetFileAttributesW as HostGetFileAttributesW,
    MoveFileExW as HostMoveFileExW,
};
use windows_sys::Win32::System::Diagnostics::Debug::RtlCaptureStackBackTrace;

use super::text::{MAX_TEXT_UNITS, wide_text};
use super::{HleExport, HleModule};

/// Logs a path once per API and string, with the caller.
fn note(api: &'static str, path: &str) {
    static SEEN: OnceLock<Mutex<HashSet<(&'static str, String)>>> = OnceLock::new();
    let first = SEEN
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .insert((api, path.to_owned()));
    if first {
        let caller = crate::thunks::caller();
        let from = if crate::boot::describe(caller).starts_with("0x") {
            "unknown".to_string()
        } else {
            crate::boot::describe(caller)
        };
        eprintln!("TITLE-PATH {api} {path:?} from {from}");
        tracing::info!(api, path, from = %from, "TITLE-PATH");
    }
}

/// A crash dump opens once, right after the title catches a fatal throw. The
/// stack under it names the catch handler, which the throw alone cannot.
fn dump_backtrace(tag: &str) {
    let mut frames = [std::ptr::null_mut(); 20];
    // SAFETY: twenty frames into our own stack; the array has room.
    let captured = unsafe {
        RtlCaptureStackBackTrace(
            0,
            frames.len() as u32,
            frames.as_mut_ptr(),
            std::ptr::null_mut(),
        )
    };
    for (index, frame) in frames.iter().take(captured as usize).enumerate() {
        let address = *frame as usize;
        let text = crate::eh::module_of(address)
            .map(|module| module.describe())
            .unwrap_or_else(|| format!("{address:#x}"));
        eprintln!("{tag} frame {index} {text}");
    }
}

extern "system" fn create_file_w(
    name: *const u16,
    access: u32,
    share: u32,
    security: *const c_void,
    disposition: u32,
    flags: u32,
    template: *mut c_void,
) -> *mut c_void {
    if !name.is_null() {
        // SAFETY: checked non-null; the helper caps the NUL walk.
        let Some(path) = (unsafe { wide_text(name, MAX_TEXT_UNITS) }) else {
            return std::ptr::null_mut();
        };
        if path.to_ascii_lowercase().ends_with(".dmp") {
            dump_backtrace("DUMP-WRITE");
        }
        note("CreateFileW", &path);
    }
    // SAFETY: the title's own arguments, forwarded unchanged.
    unsafe {
        HostCreateFileW(
            name,
            access,
            share,
            security.cast(),
            disposition,
            flags,
            template,
        )
    }
}

extern "system" fn get_file_attributes_w(name: *const u16) -> u32 {
    if !name.is_null() {
        // SAFETY: checked non-null; the helper caps the NUL walk.
        let Some(path) = (unsafe { wide_text(name, MAX_TEXT_UNITS) }) else {
            return u32::MAX;
        };
        note("GetFileAttributesW", &path);
    }
    // SAFETY: the title's own argument, forwarded unchanged.
    unsafe { HostGetFileAttributesW(name) }
}

extern "system" fn get_file_attributes_ex_w(
    name: *const u16,
    level: i32,
    information: *mut c_void,
) -> i32 {
    if !name.is_null() {
        // SAFETY: checked non-null; the helper caps the NUL walk.
        let Some(path) = (unsafe { wide_text(name, MAX_TEXT_UNITS) }) else {
            return 0;
        };
        note("GetFileAttributesExW", &path);
    }
    // SAFETY: the title's own arguments, forwarded unchanged.
    unsafe { HostGetFileAttributesExW(name, level, information) }
}

extern "system" fn find_first_file_w(name: *const u16, data: *mut c_void) -> *mut c_void {
    if !name.is_null() {
        // SAFETY: checked non-null; the helper caps the NUL walk.
        let Some(path) = (unsafe { wide_text(name, MAX_TEXT_UNITS) }) else {
            return std::ptr::null_mut();
        };
        note("FindFirstFileW", &path);
    }
    // SAFETY: the title's own arguments, forwarded unchanged.
    unsafe { HostFindFirstFileW(name, data.cast()) }
}

extern "system" fn create_directory_w(name: *const u16, security: *const c_void) -> i32 {
    if !name.is_null() {
        // SAFETY: checked non-null; the helper caps the NUL walk.
        let Some(path) = (unsafe { wide_text(name, MAX_TEXT_UNITS) }) else {
            return 0;
        };
        note("CreateDirectoryW", &path);
    }
    // SAFETY: the title's own arguments, forwarded unchanged.
    unsafe { HostCreateDirectoryW(name, security.cast()) }
}

extern "system" fn delete_file_w(name: *const u16) -> i32 {
    if !name.is_null() {
        // SAFETY: checked non-null; the helper caps the NUL walk.
        let Some(path) = (unsafe { wide_text(name, MAX_TEXT_UNITS) }) else {
            return 0;
        };
        note("DeleteFileW", &path);
    }
    // SAFETY: the title's own argument, forwarded unchanged.
    unsafe { HostDeleteFileW(name) }
}

extern "system" fn move_file_ex_w(from: *const u16, to: *const u16, flags: u32) -> i32 {
    if !from.is_null() {
        // SAFETY: checked non-null; the helper caps each NUL walk.
        let Some(from_text) = (unsafe { wide_text(from, MAX_TEXT_UNITS) }) else {
            return 0;
        };
        let to_text = if to.is_null() {
            String::new()
        } else {
            let Some(text) = (unsafe { wide_text(to, MAX_TEXT_UNITS) }) else {
                return 0;
            };
            text
        };
        note("MoveFileExW", &format!("{from_text} -> {to_text}"));
    }
    // SAFETY: the title's own arguments, forwarded unchanged.
    unsafe { HostMoveFileExW(from, to, flags) }
}

pub fn module() -> HleModule {
    HleModule {
        dlls: &[
            "api-ms-win-core-file-l1-1-0.dll",
            "api-ms-win-core-file-l2-1-0.dll",
            "kernel32.dll",
        ],
        exports: vec![
            HleExport {
                name: "CreateFileW",
                address: create_file_w as *const () as usize,
            },
            HleExport {
                name: "GetFileAttributesW",
                address: get_file_attributes_w as *const () as usize,
            },
            HleExport {
                name: "GetFileAttributesExW",
                address: get_file_attributes_ex_w as *const () as usize,
            },
            HleExport {
                name: "FindFirstFileW",
                address: find_first_file_w as *const () as usize,
            },
            HleExport {
                name: "CreateDirectoryW",
                address: create_directory_w as *const () as usize,
            },
            HleExport {
                name: "DeleteFileW",
                address: delete_file_w as *const () as usize,
            },
            HleExport {
                name: "MoveFileExW",
                address: move_file_ex_w as *const () as usize,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_path_exports_have_claims() {
        let module = module();
        assert_eq!(module.exports.len(), 7);
        for export in &module.exports {
            assert!(
                crate::bind::claim(export.name).is_some(),
                "{} has no claim",
                export.name
            );
        }
    }
}
