//! `XCRDAPI.dll`: the console DirectStorage factory.
//!
//! The title calls `DStorageGetFactory` during boot and treats a failed or null
//! factory as fatal. This module returns a real static COM object with the console's
//! 16-slot factory table. `QueryInterface`, `AddRef`, `Release` and
//! `SetStagingBufferSize` behave; every file, status-array and queue method returns a
//! named failure and is logged, never fabricated. See ADR 0010: this is a boot
//! instrument, not the streaming layer.
//!
//! Behavioural reference: `victory-hle/src/modules/dstorage.rs:38-64, 258-275`.

use std::collections::HashSet;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

use super::{HleExport, HleModule};

pub const S_OK: i32 = 0;
pub const E_INVALIDARG: i32 = 0x8007_0057_u32 as i32;
pub const E_NOINTERFACE: i32 = 0x8000_4002_u32 as i32;
pub const E_NOTIMPL: i32 = 0x8000_4001_u32 as i32;
const SLOTS: usize = 16;

/// The factory interface the title asks for.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const FACTORY: Guid = Guid {
    data1: 0x6295_9d11,
    data2: 0xd45f,
    data3: 0x4884,
    data4: [0xa0, 0xa3, 0xf7, 0x86, 0x2e, 0xa2, 0x43, 0xae],
};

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

#[repr(C)]
pub struct Object {
    vtable: *const usize,
}

// SAFETY: the table is a static array of function addresses; the object has no
// mutable state.
unsafe impl Send for Object {}
// SAFETY: as above.
unsafe impl Sync for Object {}

struct VTable([usize; SLOTS]);

// SAFETY: function addresses only.
unsafe impl Sync for VTable {}

static VTABLE: OnceLock<VTable> = OnceLock::new();
static OBJECT: OnceLock<Object> = OnceLock::new();
static MISSING: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
static STAGING_SIZE: AtomicU32 = AtomicU32::new(0);

fn note_missing(method: &'static str) {
    let first = MISSING
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .insert(method);
    if first {
        let caller = crate::thunks::caller();
        let from = if crate::boot::describe(caller).starts_with("0x") {
            "unknown".to_string()
        } else {
            crate::boot::describe(caller)
        };
        eprintln!("MISSING-DSTORAGE {method} from {from} -> failure");
        tracing::error!(method, from = %from, "MISSING-DSTORAGE");
    }
}

extern "system" fn query_interface(
    _this: *const Object,
    iid: *const Guid,
    out: *mut *mut c_void,
) -> i32 {
    if !out.is_null() {
        // SAFETY: checked non-null; the title passes room for a pointer.
        unsafe { out.write(std::ptr::null_mut()) };
    }
    if !iid.is_null() {
        // SAFETY: checked non-null; an IID is 16 bytes.
        let iid = unsafe { *iid };
        note_missing("QueryInterface");
        tracing::warn!(iid = %iid, "DStorage QueryInterface");
    }
    E_NOINTERFACE
}

extern "system" fn add_ref(_this: *const Object) -> u32 {
    1
}

extern "system" fn release(_this: *const Object) -> u32 {
    0
}

/// The one factory method that is real: it records the staging-buffer size.
extern "system" fn set_staging_buffer_size(_this: *const Object, size: u32) -> i32 {
    STAGING_SIZE.store(size, Ordering::Relaxed);
    tracing::info!(size, "DStorage SetStagingBufferSize");
    S_OK
}

macro_rules! missing_method {
    ($name:ident, $label:literal, $failure:expr) => {
        extern "system" fn $name(
            _this: *const Object,
            _a: usize,
            _b: usize,
            _c: usize,
            _d: usize,
            _e: usize,
            _f: usize,
        ) -> u64 {
            note_missing($label);
            $failure
        }
    };
}

const MISSING_HRESULT: u64 = E_NOTIMPL as u32 as u64;

missing_method!(
    create_queue_2020,
    "CreateQueue (legacy slot 3)",
    MISSING_HRESULT
);
missing_method!(open_file, "OpenFile", MISSING_HRESULT);
missing_method!(create_status_array, "CreateStatusArray", MISSING_HRESULT);
missing_method!(set_cpu_affinity, "SetCpuAffinity", MISSING_HRESULT);
missing_method!(set_debug_flags, "SetDebugFlags", MISSING_HRESULT);
missing_method!(missing_nine, "Slot9", MISSING_HRESULT);
missing_method!(create_queue, "CreateQueue", MISSING_HRESULT);
missing_method!(missing_eleven, "Slot11", MISSING_HRESULT);
missing_method!(missing_twelve, "Slot12", MISSING_HRESULT);
missing_method!(missing_thirteen, "Slot13", MISSING_HRESULT);
missing_method!(missing_fourteen, "Slot14", MISSING_HRESULT);
missing_method!(missing_fifteen, "Slot15", MISSING_HRESULT);

fn vtable() -> &'static VTable {
    VTABLE.get_or_init(|| {
        VTable([
            query_interface as *const () as usize,
            add_ref as *const () as usize,
            release as *const () as usize,
            create_queue_2020 as *const () as usize,
            open_file as *const () as usize,
            create_status_array as *const () as usize,
            set_cpu_affinity as *const () as usize,
            set_debug_flags as *const () as usize,
            set_staging_buffer_size as *const () as usize,
            missing_nine as *const () as usize,
            create_queue as *const () as usize,
            missing_eleven as *const () as usize,
            missing_twelve as *const () as usize,
            missing_thirteen as *const () as usize,
            missing_fourteen as *const () as usize,
            missing_fifteen as *const () as usize,
        ])
    })
}

extern "system" fn get_factory(iid: *const Guid, out: *mut *mut c_void) -> i32 {
    if out.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: checked non-null; the caller passes room for a pointer.
    unsafe { out.write(std::ptr::null_mut()) };
    if iid.is_null() {
        note_missing("DStorageGetFactory");
        return E_NOINTERFACE;
    }
    // SAFETY: checked non-null; an IID is 16 bytes.
    let iid = unsafe { *iid };
    if iid != FACTORY {
        note_missing("DStorageGetFactory");
        tracing::error!(iid = %iid, "DStorageGetFactory: unknown interface");
        return E_NOINTERFACE;
    }
    let object = OBJECT.get_or_init(|| Object {
        vtable: vtable().0.as_ptr(),
    });
    // SAFETY: checked non-null; writes our static object.
    unsafe { out.write(object as *const Object as *mut c_void) };
    S_OK
}

/// The static factory's address, once `DStorageGetFactory` has initialised it.
pub fn object_address() -> Option<usize> {
    OBJECT.get().map(|object| object as *const Object as usize)
}

/// The 16-slot table's address, for ownership checks in the breakpoint logger.
pub fn vtable_address() -> usize {
    vtable().0.as_ptr() as usize
}

pub fn module() -> HleModule {
    HleModule {
        dlls: &["xcrdapi.dll"],
        exports: vec![HleExport {
            name: "DStorageGetFactory",
            address: get_factory as *const () as usize,
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_factory_id_has_the_console_layout() {
        assert_eq!(std::mem::size_of::<Guid>(), 0x10);
        assert_eq!(FACTORY.data1, 0x6295_9d11);
    }

    #[test]
    fn a_null_out_pointer_is_invalid() {
        assert_eq!(get_factory(&FACTORY, std::ptr::null_mut()), E_INVALIDARG);
    }

    #[test]
    fn the_factory_iid_returns_an_object() {
        let mut object: *mut c_void = std::ptr::null_mut();
        assert_eq!(get_factory(&FACTORY, &mut object), S_OK);
        assert!(!object.is_null());
        // SAFETY: the object starts with the 16-slot table.
        let table = unsafe { *(object as *const *const usize) };
        // SAFETY: slot 8 is SetStagingBufferSize.
        unsafe {
            assert_eq!(*table.add(8), set_staging_buffer_size as *const () as usize);
        }
        assert_eq!(add_ref(std::ptr::null()), 1);
        assert_eq!(release(std::ptr::null()), 0);
    }

    #[test]
    fn an_unknown_iid_is_refused_and_cleared() {
        let iid = Guid {
            data1: 0,
            data2: 0,
            data3: 0,
            data4: [0; 8],
        };
        let mut object: *mut c_void = std::ptr::dangling_mut();
        assert_eq!(get_factory(&iid, &mut object), E_NOINTERFACE);
        assert!(object.is_null());
    }

    #[test]
    fn the_staging_size_is_real() {
        assert_eq!(set_staging_buffer_size(std::ptr::null(), 0x0200_0000), S_OK);
        assert_eq!(STAGING_SIZE.load(Ordering::Relaxed), 0x0200_0000);
    }

    #[test]
    fn the_export_has_a_claim() {
        let module = module();
        assert_eq!(module.exports.len(), 1);
        assert!(
            crate::bind::claim(module.exports[0].name).is_some(),
            "{} has no claim",
            module.exports[0].name
        );
    }
}
