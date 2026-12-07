//! The one host WinHTTP entry the loader replaces: `WinHttpConnect`.
//!
//! The title's breakpad handler uploads a crash minidump to
//! `submit.backtrace.io`. That host is refused by name; every other host and
//! every other WinHTTP call is the host's own. The replacement is installed as
//! a resolver special case for `WINHTTP.dll!WinHttpConnect`, so the DLL stays a
//! host module (`LoadLibraryW`/`GetModuleHandleW` still see the real one).
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::ffi::c_void;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::text::{MAX_TEXT_UNITS, wide_text};

use windows_sys::Win32::Foundation::SetLastError;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};

/// `ERROR_WINHTTP_NAME_NOT_RESOLVED` from `winhttp.h`.
const ERROR_WINHTTP_NAME_NOT_RESOLVED: u32 = 12_007;
/// `ERROR_INVALID_PARAMETER` from `winerror.h`.
const ERROR_INVALID_PARAMETER: u32 = 87;
const BLOCKED_HOST: &str = "submit.backtrace.io";

static REFUSED: AtomicUsize = AtomicUsize::new(0);

type HostConnect = unsafe extern "system" fn(*mut c_void, *const u16, u16, u32) -> *mut c_void;

/// Whether a server name is the crash-upload host. Exact host only, ignoring
/// case and a trailing dot; subdomains and lookalikes are not refused.
pub fn refuses(host: &str) -> bool {
    host.trim_end_matches('.')
        .eq_ignore_ascii_case(BLOCKED_HOST)
}

fn host_connect() -> Option<HostConnect> {
    static HOST: OnceLock<Option<usize>> = OnceLock::new();
    let address = *HOST.get_or_init(|| {
        let wide: Vec<u16> = "winhttp.dll\0".encode_utf16().collect();
        // SAFETY: a NUL-terminated module name. The loader binds the other
        // WinHTTP imports to the host, so it is normally already loaded.
        let mut module = unsafe { GetModuleHandleW(wide.as_ptr()) };
        if module.is_null() {
            // SAFETY: as above.
            module = unsafe { LoadLibraryW(wide.as_ptr()) };
        }
        if module.is_null() {
            return None;
        }
        // SAFETY: a valid module and a NUL-terminated export name.
        unsafe { GetProcAddress(module, c"WinHttpConnect".as_ptr().cast()) }
            .map(|address| address as usize)
    });
    // SAFETY: the host export has this exact signature.
    address.map(|address| unsafe { std::mem::transmute::<usize, HostConnect>(address) })
}

/// The replacement for `WINHTTP.dll!WinHttpConnect`.
///
/// A null handle plus `ERROR_WINHTTP_NAME_NOT_RESOLVED` is the failure breakpad
/// already handles; the upload never opens a request.
pub extern "system" fn connect(
    session: *mut c_void,
    server: *const u16,
    port: u16,
    reserved: u32,
) -> *mut c_void {
    // SAFETY: the title passes a server name; the helper caps the NUL walk.
    let Some(host) = (unsafe { wide_text(server, MAX_TEXT_UNITS) }) else {
        // A null handle is the failure shape this call already returns.
        // SAFETY: a plain thread-local error write.
        unsafe { SetLastError(ERROR_INVALID_PARAMETER) };
        return std::ptr::null_mut();
    };
    if refuses(&host) {
        let count = REFUSED.fetch_add(1, Ordering::Relaxed) + 1;
        eprintln!(
            "NET-REFUSE api=WinHttpConnect host={host:?} count={count} -> ERROR_WINHTTP_NAME_NOT_RESOLVED ({ERROR_WINHTTP_NAME_NOT_RESOLVED})"
        );
        if super::failure::enabled() {
            super::failure::note(
                "WinHttpConnect",
                0x8007_2ee7u32 as i32,
                crate::thunks::caller(),
            );
        }
        // SAFETY: a plain thread-local error write.
        unsafe { SetLastError(ERROR_WINHTTP_NAME_NOT_RESOLVED) };
        return std::ptr::null_mut();
    }
    match host_connect() {
        // SAFETY: the title's arguments, forwarded unchanged.
        Some(connect) => unsafe { connect(session, server, port, reserved) },
        None => {
            eprintln!("NET-REFUSE api=WinHttpConnect host={host:?} host-export-missing");
            if super::failure::enabled() {
                super::failure::note(
                    "WinHttpConnect",
                    0x8007_2ee7u32 as i32,
                    crate::thunks::caller(),
                );
            }
            // SAFETY: a plain thread-local error write.
            unsafe { SetLastError(ERROR_WINHTTP_NAME_NOT_RESOLVED) };
            std::ptr::null_mut()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_only_the_exact_upload_host() {
        assert!(refuses("submit.backtrace.io"));
        assert!(refuses("SUBMIT.BACKTRACE.IO"));
        assert!(refuses("submit.backtrace.io."));
        assert!(!refuses("backtrace.io"));
        assert!(!refuses("evil-submit.backtrace.io"));
        assert!(!refuses("submit.backtrace.io.example"));
        assert!(!refuses("submit.backtrace.io.evil"));
        assert!(!refuses(""));
    }

    #[test]
    fn connect_refuses_before_the_host_call() {
        let host: Vec<u16> = "submit.backtrace.io\0".encode_utf16().collect();
        // The refusal path does not touch the session, so a null session is safe.
        assert!(connect(std::ptr::null_mut(), host.as_ptr(), 443, 0).is_null());
    }

    #[test]
    fn connect_does_not_mistake_a_lookalike_for_the_upload_host() {
        // A non-blocked host would be forwarded; only assert the matcher here so
        // the test never needs the host DLL.
        let host: Vec<u16> = "example.com\0".encode_utf16().collect();
        assert!(!refuses(
            &unsafe { wide_text(host.as_ptr(), MAX_TEXT_UNITS) }.unwrap()
        ));
    }
}
