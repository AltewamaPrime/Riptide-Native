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

pub type HRESULT = i32;
pub const S_OK: HRESULT = 0;
/// `HRESULT_FROM_WIN32(ERROR_NOT_SUPPORTED)`.
pub const NOT_SUPPORTED: HRESULT = 0x8007_0032_u32 as i32;

/// A runtime interface/provider id. The title passes these by pointer.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Guid {
        Guid {
            data1,
            data2,
            data3,
            data4,
        }
    }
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

/// A runtime object as title code calls it: its first word points at the
/// method table. Ours are static, so reference counting is a no-op.
#[repr(C)]
pub struct Object {
    vtable: *const *const (),
    /// Named in the log when a title calls a method we lack.
    area: &'static str,
}

// SAFETY: the table is a static array of function addresses.
unsafe impl Sync for Object {}

impl Object {
    pub const fn new<const N: usize>(area: &'static str, methods: &'static Methods<N>) -> Object {
        Object {
            vtable: methods.0.as_ptr(),
            area,
        }
    }
}

/// An object's method table, by slot (`QueryInterface`, `AddRef`,
/// `Release`, then the area's methods from offset 0x18).
pub struct Methods<const N: usize>(pub [*const (); N]);

// SAFETY: function addresses only.
unsafe impl<const N: usize> Sync for Methods<N> {}

/// A (provider, interface id) pair a title may ask for, and our object.
pub type Interface = (Guid, Guid, &'static Object);

/// `AddRef` and `Release`.
pub extern "system" fn add_ref(_: *const Object) -> u32 {
    1
}

/// A slot nobody has needed yet; logged with its area.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub extern "system" fn missing<const SLOT: usize>(this: *const Object) -> HRESULT {
    // SAFETY: title code calls methods on objects we handed out.
    let area = unsafe { (*this).area };
    tracing::warn!(
        area,
        slot = format_args!("{:#x}", SLOT * 8),
        "runtime method not implemented"
    );
    super::xasync::E_NOTIMPL
}

/// Calls method `slot` (byte offset) of `object` as title code would.
#[cfg(test)]
pub(crate) fn method<F: Copy>(object: &Object, slot: usize) -> F {
    // SAFETY: the caller names the slot's signature; tables cover the slots
    // tests use.
    unsafe { std::mem::transmute_copy(&*object.vtable.add(slot / 8)) }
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
    if let Some((_, _, object)) = super::xasync::INTERFACES
        .iter()
        .chain(XSYSTEM_INTERFACES.iter())
        .find(|(p, i, _)| *p == provider && *i == iid)
    {
        if out.is_null() {
            return super::xasync::E_INVALIDARG;
        }
        // SAFETY: checked non-null; the object is a static with our table.
        unsafe { out.write(*object as *const Object as *mut c_void) };
        return S_OK;
    }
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

/// The `XSystem` provider and the `IXSystemImpl5` interface id the title asks
/// for (the same class the title's sandbox check reads).
pub const XSYSTEM_PROVIDER: Guid = Guid::new(
    0xe349_bd1a,
    0xfc20,
    0x4e40,
    [0xb9, 0x9c, 0x41, 0x78, 0xcc, 0x6b, 0x40, 0x9f],
);
pub const XSYSTEM_SANDBOX_IID: Guid = Guid::new(
    0x1861_cf2e,
    0xe18b,
    0x4834,
    [0xa9, 0xf5, 0xb4, 0xa4, 0xe6, 0xef, 0xb4, 0xcf],
);

/// The retail sandbox id. The GDK documents that a missing or inaccessible
/// sandbox id defaults to `RETAIL`, which is also what a retail console
/// reports. The title's tag check accepts it.
const RETAIL_SANDBOX_ID: &[u8] = b"RETAIL\0";

extern "system" fn xsystem_get_xbox_live_sandbox_id(
    _: *const Object,
    size: usize,
    buffer: *mut c_char,
    used: *mut usize,
) -> HRESULT {
    if buffer.is_null() || size < RETAIL_SANDBOX_ID.len() {
        return super::xasync::E_NOT_SUFFICIENT_BUFFER;
    }
    // SAFETY: the caller passes a buffer of `size` bytes and an optional
    // `used` pointer, as `XSystemGetXboxLiveSandboxId` documents.
    unsafe {
        std::ptr::copy_nonoverlapping(
            RETAIL_SANDBOX_ID.as_ptr().cast::<c_char>(),
            buffer,
            RETAIL_SANDBOX_ID.len(),
        );
        if !used.is_null() {
            used.write(RETAIL_SANDBOX_ID.len());
        }
    }
    S_OK
}

pub static XSYSTEM_OBJECT: Object = Object::new("system", &XSYSTEM_VTABLE);

/// `IXSystemImpl5`'s base layout: `XSystemGetConsoleId`,
/// `XSystemGetXboxLiveSandboxId` and `XSystemGetAppSpecificDeviceId` at slots
/// 3, 4 and 5. Only the sandbox id is implemented; the others log their slot.
static XSYSTEM_VTABLE: Methods<6> = Methods([
    missing::<0> as *const (),                     // QueryInterface
    add_ref as *const (),                          // AddRef
    add_ref as *const (),                          // Release: the object is static
    missing::<3> as *const (),                     // XSystemGetConsoleId
    xsystem_get_xbox_live_sandbox_id as *const (), // XSystemGetXboxLiveSandboxId
    missing::<5> as *const (),                     // XSystemGetAppSpecificDeviceId
]);

pub const XSYSTEM_INTERFACES: &[Interface] =
    &[(XSYSTEM_PROVIDER, XSYSTEM_SANDBOX_IID, &XSYSTEM_OBJECT)];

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
    fn the_task_queue_provider_is_returned() {
        let provider = crate::hle::xasync::PROVIDER;
        let mut out: *mut c_void = std::ptr::null_mut();
        assert_eq!(query_api_impl(&provider, &provider, &mut out), S_OK);
        assert!(!out.is_null());
    }

    #[test]
    fn the_system_provider_returns_the_sandbox_object() {
        let mut out: *mut c_void = std::ptr::null_mut();
        assert_eq!(
            query_api_impl(&XSYSTEM_PROVIDER, &XSYSTEM_SANDBOX_IID, &mut out),
            S_OK
        );
        assert!(!out.is_null());
    }

    #[test]
    fn the_sandbox_id_is_the_retail_default() {
        let get: extern "system" fn(*const Object, usize, *mut c_char, *mut usize) -> HRESULT =
            method(&XSYSTEM_OBJECT, 0x20);
        let mut buffer = [0i8; 32];
        let mut used = 0usize;
        assert_eq!(
            get(
                &XSYSTEM_OBJECT,
                buffer.len(),
                buffer.as_mut_ptr(),
                &mut used
            ),
            S_OK
        );
        let written: Vec<u8> = buffer[..7].iter().map(|&byte| byte as u8).collect();
        assert_eq!(written, b"RETAIL\0");
        assert_eq!(used, 7);
    }

    #[test]
    fn a_short_sandbox_buffer_is_refused() {
        let get: extern "system" fn(*const Object, usize, *mut c_char, *mut usize) -> HRESULT =
            method(&XSYSTEM_OBJECT, 0x20);
        let mut buffer = [0i8; 4];
        assert_eq!(
            get(
                &XSYSTEM_OBJECT,
                buffer.len(),
                buffer.as_mut_ptr(),
                std::ptr::null_mut()
            ),
            crate::hle::xasync::E_NOT_SUFFICIENT_BUFFER
        );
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
