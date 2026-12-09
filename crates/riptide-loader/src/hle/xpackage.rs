//! `XPackage`: the title's own installation.
//!
//! The title asks the runtime which package it is running and whether that
//! package is installed and complete. This port answers for the running title
//! only: one package, its identifier is the title id from the game config, it
//! is packaged, and its progress is complete. Nothing is installed, mounted or
//! uninstalled through this module.
//!
//! Enabled by `RIPTIDE_XPACKAGE`; the provider is consulted from
//! `xgameruntime`'s `QueryApiImpl`, the same path the title uses.

use std::ffi::{c_char, c_void};

use super::xgameruntime::{Guid, HRESULT, Methods, Object, S_OK, add_ref};

/// The package provider the title asks for.
pub const PROVIDER: Guid = Guid::new(
    0xaf40_6016,
    0xe850,
    0x4aa8,
    [0xa8, 0x8d, 0x2f, 0x3d, 0xcb, 0x9d, 0xac, 0x7e],
);

/// The package interface as the 2026 title asks for it.
pub const IID_2026: Guid = Guid::new(
    0x0b9d_556e,
    0xab70,
    0x43f4,
    [0xba, 0xa0, 0x99, 0x99, 0xac, 0x4c, 0xb0, 0x40],
);

/// The documented "could not resolve an identifier for the package".
pub const NO_PACKAGE: HRESULT = 0x8924_5208_u32 as i32;
const E_POINTER: HRESULT = 0x8000_4003_u32 as i32;
const E_NOINTERFACE: HRESULT = 0x8000_4002_u32 as i32;
const E_NOTIMPL: HRESULT = 0x8000_4001_u32 as i32;
const IID_IUNKNOWN: Guid = Guid::new(
    0x0000_0000,
    0x0000,
    0x0000,
    [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);

pub static OBJECT: Object = Object::new("package", &VTABLE);
pub const INTERFACES: &[(Guid, Guid, &Object)] = &[(PROVIDER, IID_2026, &OBJECT)];

/// The package identifier: the title id in upper-case hex, as the console
/// reports it (eight characters, no `0x`).
fn identifier_for(title_id: Option<u32>) -> String {
    format!("{:08X}", title_id.unwrap_or(0))
}

fn identifier() -> String {
    identifier_for(crate::hle::xgameruntime::title_identifier())
}

/// Bytes to copy for a NUL-terminated string, or `E_POINTER` for a null `used`.
fn put_text(text: &[u8], size: usize, buffer: *mut c_char, used: *mut usize) -> HRESULT {
    if used.is_null() {
        return E_POINTER;
    }
    // SAFETY: the caller passes room for the size.
    unsafe { *used = text.len() };
    if buffer.is_null() {
        return S_OK;
    }
    if size < text.len() {
        return 0x8007_001a_u32 as i32; // ERROR_INSUFFICIENT_BUFFER
    }
    // SAFETY: the caller's buffer holds `size` bytes and size >= text.len().
    unsafe { std::ptr::copy_nonoverlapping(text.as_ptr().cast::<c_char>(), buffer, text.len()) };
    S_OK
}

fn is_ours(id: *const c_char) -> bool {
    if id.is_null() {
        return false;
    }
    // SAFETY: the caller passes a NUL-terminated identifier.
    let ours = identifier();
    let mut index = 0usize;
    loop {
        // SAFETY: bounded by the terminator; a hostile string just fails to match.
        let byte = unsafe { *id.add(index) } as u8;
        if byte == 0 {
            return index == ours.len();
        }
        if index >= ours.len() || ours.as_bytes()[index] != byte {
            return false;
        }
        index += 1;
    }
}

extern "system" fn query_interface(
    _: *const Object,
    iid: *const Guid,
    out: *mut *mut c_void,
) -> HRESULT {
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: the caller passes room for a pointer and a GUID.
    let iid = unsafe { iid.as_ref() }.copied();
    // SAFETY: checked non-null above.
    unsafe { out.write(std::ptr::null_mut()) };
    if iid.is_some_and(|iid| iid == IID_2026 || iid == IID_IUNKNOWN) {
        // SAFETY: the object is a static with our table.
        unsafe { out.write((&raw const OBJECT).cast_mut().cast()) };
        return S_OK;
    }
    E_NOINTERFACE
}

/// Slots this port does not serve answer `E_NOTIMPL` rather than reading a
/// table that is too short.
extern "system" fn not_implemented() -> HRESULT {
    E_NOTIMPL
}

extern "system" fn current_identifier(
    _: *const Object,
    size: usize,
    buffer: *mut c_char,
) -> HRESULT {
    let mut text = identifier().into_bytes();
    text.push(0);
    put_text(&text, size, buffer, &mut 0usize)
}

extern "system" fn is_packaged(_: *const Object) -> bool {
    true
}

static MONITOR: u8 = 0;

extern "system" fn create_monitor(
    _: *const Object,
    _: *const c_char,
    _: *const c_void,
    out: *mut *const c_void,
) -> HRESULT {
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: the caller passes room for a monitor handle.
    unsafe { out.write((&raw const MONITOR).cast()) };
    S_OK
}

extern "system" fn close_monitor(_: *const Object, _: *const c_void) {}

/// The installation is complete, so every byte is installed and launchable.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub total_bytes: u64,
    pub installed_bytes: u64,
    pub launch_bytes: u64,
    pub launchable: bool,
    pub completed: bool,
}

fn complete_progress() -> Progress {
    Progress {
        total_bytes: 0,
        installed_bytes: 0,
        launch_bytes: 0,
        launchable: true,
        completed: true,
    }
}

extern "system" fn progress(_: *const Object, _: *const c_void, out: *mut Progress) -> HRESULT {
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: the caller passes room for the progress record.
    unsafe { out.write(complete_progress()) };
    S_OK
}

fn token() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    1 + NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

extern "system" fn register_progress(
    _: *const Object,
    _: *const c_void,
    _: *mut c_void,
    _: *const c_void,
    out: *mut u64,
) -> HRESULT {
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: the caller passes room for the token.
    unsafe { out.write(token()) };
    S_OK
}

/// Zero means the chunk is installed and ready.
extern "system" fn find_availability(
    _: *const Object,
    id: *const c_char,
    _: u32,
    _: *const c_void,
    out: *mut u32,
) -> HRESULT {
    if !is_ours(id) {
        return NO_PACKAGE;
    }
    if !out.is_null() {
        // SAFETY: the caller passes room for the state.
        unsafe { out.write(0) };
    }
    S_OK
}

extern "system" fn change_order(
    _: *const Object,
    id: *const c_char,
    _: u32,
    _: *const c_void,
) -> HRESULT {
    if is_ours(id) { S_OK } else { NO_PACKAGE }
}

static VTABLE: Methods<40> = Methods([
    query_interface as *const (),    // 0x00 QueryInterface
    add_ref as *const (),            // 0x08 AddRef
    add_ref as *const (),            // 0x10 Release
    current_identifier as *const (), // 0x18 XPackageGetCurrentProcessPackageIdentifier
    is_packaged as *const (),        // 0x20 XPackageIsPackagedProcess
    create_monitor as *const (),     // 0x28 XPackageCreateInstallationMonitor
    close_monitor as *const (),      // 0x30 XPackageCloseInstallationMonitorHandle
    progress as *const (),           // 0x38 XPackageGetInstallationProgress
    not_implemented as *const (),    // 0x40 update monitor
    register_progress as *const (),  // 0x48 XPackageRegisterInstallationProgressChanged
    not_implemented as *const (),    // 0x50 unregister
    not_implemented as *const (),    // 0x58 user locale
    find_availability as *const (),  // 0x60 XPackageFindChunkAvailability
    not_implemented as *const (),    // 0x68 enumerate chunk availability
    change_order as *const (),       // 0x70 XPackageChangeChunkInstallOrder
    not_implemented as *const (),    // 0x78 install chunks
    not_implemented as *const (),    // 0x80 install chunks async
    not_implemented as *const (),    // 0x88 install chunks result
    not_implemented as *const (),    // 0x90 estimate download
    not_implemented as *const (),    // 0x98 uninstall chunks
    not_implemented as *const (),    // 0xa0
    not_implemented as *const (),    // 0xa8
    not_implemented as *const (),    // 0xb0
    not_implemented as *const (),    // 0xb8
    not_implemented as *const (),    // 0xc0
    not_implemented as *const (),    // 0xc8 mount path
    not_implemented as *const (),    // 0xd0
    not_implemented as *const (),    // 0xd8
    not_implemented as *const (),    // 0xe0
    not_implemented as *const (),    // 0xe8
    not_implemented as *const (),    // 0xf0
    not_implemented as *const (),    // 0xf8
    not_implemented as *const (),    // 0x100
    not_implemented as *const (),    // 0x108
    not_implemented as *const (),    // 0x110
    not_implemented as *const (),    // 0x118
    not_implemented as *const (),    // 0x120
    not_implemented as *const (),    // 0x128
    not_implemented as *const (),    // 0x130
    not_implemented as *const (),    // 0x138
]);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_identifier_is_the_title_id_in_upper_hex() {
        assert_eq!(identifier_for(Some(0x7952_987a)), "7952987A");
        assert_eq!(identifier_for(Some(0x0000_00ff)), "000000FF");
        assert_eq!(identifier_for(None), "00000000");
    }

    #[test]
    fn a_complete_install_is_launchable_and_completed() {
        let progress = complete_progress();
        assert!(progress.launchable);
        assert!(progress.completed);
        assert_eq!(progress.installed_bytes, progress.total_bytes);
    }
}
