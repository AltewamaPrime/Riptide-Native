//! `xgameruntime.dll`: the dynamically loaded console game runtime.
//!
//! The title does not import this DLL; a stub inside the image loads it with
//! `LoadLibraryExW` and resolves six exports with `GetProcAddress`:
//! `QueryApiImpl`, `InitializeApiImpl`, `InitializeApiImplEx`,
//! `InitializeApiImplEx2`, `XErrorReport` and `UninitializeApiImpl`. Live run 3
//! showed the stub resolves the whole set before it uses any of them, so all six
//! must exist for initialisation to pass.
//!
//! This file implements the initialisation surface only. Runtime areas (users,
//! async, storage, …) are reached through `QueryApiImpl`; until an area exists it
//! returns `NOT_SUPPORTED` and logs the provider/interface pair once, with the
//! caller. That names the next area to implement without pretending it exists.
//!
//! Behavioural reference: `victory-hle/src/modules/xgameruntime.rs:193-286`.

use std::ffi::{CStr, c_char, c_void};
use std::sync::{Mutex, OnceLock};

use super::{HleExport, HleModule};

pub const S_OK: i32 = 0;
/// `HRESULT_FROM_WIN32(ERROR_NOT_SUPPORTED)`.
pub const NOT_SUPPORTED: i32 = 0x8007_0032_u32 as i32;

/// A runtime interface/provider id. The title passes these by pointer.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

impl std::fmt::Display for Guid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let d = self.data4;
        write!(
            f,
            "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            self.data1, self.data2, self.data3, d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]
        )
    }
}

extern "system" fn initialize_api_impl(version: u64, build: u64) -> i32 {
    tracing::info!(version, build, "InitializeApiImpl");
    S_OK
}

extern "system" fn initialize_api_impl_ex(version: u64, build: u64, flags: u64) -> i32 {
    tracing::info!(version, build, flags, "InitializeApiImplEx");
    S_OK
}

extern "system" fn initialize_api_impl_ex2(
    version: u64,
    build: u64,
    flags: u64,
    options: *const c_void,
) -> i32 {
    tracing::info!(version, build, flags, ?options, "InitializeApiImplEx2");
    S_OK
}

extern "system" fn uninitialize_api_impl() {
    tracing::info!("UninitializeApiImpl");
}

/// A runtime area nobody implements yet. Logs the pair once, then fails with a
/// non-success HRESULT; the object out pointer is cleared so a caller cannot
/// mistake it for one.
extern "system" fn query_api_impl(
    provider: *const Guid,
    iid: *const Guid,
    out: *mut *mut c_void,
) -> i32 {
    if !out.is_null() {
        // SAFETY: checked non-null; the title passes room for a pointer.
        unsafe { out.write(std::ptr::null_mut()) };
    }
    // SAFETY: the title passes pointers to GUIDs; null is tolerated.
    let (Some(&provider), Some(&iid)) = (unsafe { provider.as_ref() }, unsafe { iid.as_ref() })
    else {
        return NOT_SUPPORTED;
    };
    static QUERIED: OnceLock<Mutex<Vec<(Guid, Guid)>>> = OnceLock::new();
    let mut queried = QUERIED
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if !queried.iter().any(|&(p, i)| p == provider && i == iid) {
        queried.push((provider, iid));
        let caller = crate::thunks::caller();
        let from = if crate::boot::describe(caller).starts_with("0x") {
            "unknown".to_string()
        } else {
            crate::boot::describe(caller)
        };
        eprintln!("MISSING-QAPI provider={provider} iid={iid} from {from} -> NOT_SUPPORTED");
        tracing::error!(%provider, %iid, from = %from, "MISSING-QAPI");
    }
    NOT_SUPPORTED
}

extern "system" fn x_error_report(hr: i32, message: *const c_char) {
    let message = if message.is_null() {
        String::new()
    } else {
        // SAFETY: a non-null message is a NUL-terminated string.
        unsafe { CStr::from_ptr(message) }
            .to_string_lossy()
            .into_owned()
    };
    eprintln!("XErrorReport hr={hr:#010x} message={message}");
    tracing::warn!(hr = format_args!("{hr:#010x}"), %message, "XErrorReport");
}

pub fn module() -> HleModule {
    HleModule {
        dlls: &["xgameruntime.dll", "xgameRuntime.dll"],
        exports: vec![
            HleExport {
                name: "QueryApiImpl",
                address: query_api_impl as *const () as usize,
            },
            HleExport {
                name: "InitializeApiImpl",
                address: initialize_api_impl as *const () as usize,
            },
            HleExport {
                name: "InitializeApiImplEx",
                address: initialize_api_impl_ex as *const () as usize,
            },
            HleExport {
                name: "InitializeApiImplEx2",
                address: initialize_api_impl_ex2 as *const () as usize,
            },
            HleExport {
                name: "UninitializeApiImpl",
                address: uninitialize_api_impl as *const () as usize,
            },
            HleExport {
                name: "XErrorReport",
                address: x_error_report as *const () as usize,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_interface_id_has_the_console_layout() {
        assert_eq!(std::mem::size_of::<Guid>(), 0x10);
    }

    #[test]
    fn initialization_succeeds() {
        assert_eq!(initialize_api_impl(1, 2), S_OK);
        assert_eq!(initialize_api_impl_ex(1, 2, 3), S_OK);
        assert_eq!(initialize_api_impl_ex2(1, 2, 3, std::ptr::null()), S_OK);
    }

    #[test]
    fn an_unimplemented_area_clears_its_out_pointer_and_fails() {
        let provider = Guid {
            data1: 1,
            data2: 2,
            data3: 3,
            data4: [4; 8],
        };
        let iid = Guid {
            data1: 5,
            data2: 6,
            data3: 7,
            data4: [8; 8],
        };
        let mut out: *mut c_void = std::ptr::dangling_mut::<c_void>();
        assert_eq!(query_api_impl(&provider, &iid, &mut out), NOT_SUPPORTED);
        assert!(out.is_null());
    }

    #[test]
    fn all_six_resolved_exports_have_claims() {
        let module = module();
        assert_eq!(module.exports.len(), 6);
        for export in &module.exports {
            assert!(
                crate::bind::claim(export.name).is_some(),
                "{} has no claim",
                export.name
            );
        }
    }
}
