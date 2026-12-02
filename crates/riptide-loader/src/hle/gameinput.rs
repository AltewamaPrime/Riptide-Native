//! `GameInput.dll`: the console input object.
//!
//! `GameInputCreate` is ordinal 1. The title calls it before the world and treats a
//! failed create as fatal, so the function returns `S_OK` and a real static COM
//! object with the console's 22-slot `IGameInput` layout. `QueryInterface`, `AddRef`,
//! `Release` and the timestamp behave; every input method returns a named failure and
//! is logged, never fabricated. See ADR 0009: this is a boot instrument, not the
//! input layer.
//!
//! Behavioural reference: `victory-hle/src/modules/gameinput.rs:765-777, 1099-1122`.

use std::collections::HashSet;
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

use windows_sys::Win32::System::SystemInformation::GetTickCount64;

use super::{HleExport, HleModule};

pub const S_OK: i32 = 0;
pub const E_INVALIDARG: i32 = 0x8007_0057_u32 as i32;
pub const E_NOINTERFACE: i32 = 0x8000_4002_u32 as i32;
pub const E_NOTIMPL: i32 = 0x8000_4001_u32 as i32;
const SLOTS: usize = 22;

/// The object the title sees: its first word is the method table.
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
        eprintln!("MISSING-GAMEINPUT {method} from {from} -> failure");
        tracing::error!(method, from = %from, "MISSING-GAMEINPUT");
    }
}

extern "system" fn query_interface(
    _this: *const Object,
    iid: *const [u8; 16],
    out: *mut *const c_void,
) -> i32 {
    if !out.is_null() {
        // SAFETY: checked non-null; the title passes room for a pointer.
        unsafe { out.write(std::ptr::null()) };
    }
    if !iid.is_null() {
        // SAFETY: checked non-null; a COM IID is 16 bytes.
        let iid = unsafe { *iid };
        note_missing("QueryInterface");
        let text: String = iid.iter().map(|byte| format!("{byte:02x}")).collect();
        tracing::warn!(iid = %text, "GameInput QueryInterface");
    }
    E_NOINTERFACE
}

extern "system" fn add_ref(_this: *const Object) -> u32 {
    1
}

extern "system" fn release(_this: *const Object) -> u32 {
    0
}

extern "system" fn timestamp(_this: *const Object) -> u64 {
    // SAFETY: plain monotonic tick counter; microseconds is the console's unit.
    (unsafe { GetTickCount64() }) * 1000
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

missing_method!(current_reading, "GetCurrentReading", MISSING_HRESULT);
missing_method!(next_reading, "GetNextReading", MISSING_HRESULT);
missing_method!(previous_reading, "GetPreviousReading", MISSING_HRESULT);
missing_method!(temporal_reading, "GetTemporalReading", MISSING_HRESULT);
missing_method!(register_reading, "RegisterReadingCallback", MISSING_HRESULT);
missing_method!(register_device, "RegisterDeviceCallback", MISSING_HRESULT);
missing_method!(
    register_guide,
    "RegisterSystemButtonCallback",
    MISSING_HRESULT
);
missing_method!(
    register_keyboard,
    "RegisterKeyboardLayoutCallback",
    MISSING_HRESULT
);
missing_method!(stop_callback, "StopCallback", 0);
missing_method!(unregister_callback, "UnregisterCallback", 0);
missing_method!(create_dispatcher, "CreateDispatcher", MISSING_HRESULT);
missing_method!(create_aggregate, "CreateAggregate", MISSING_HRESULT);
missing_method!(find_by_id, "FindDeviceFromId", MISSING_HRESULT);
missing_method!(find_by_object, "FindDeviceFromObject", 0);
missing_method!(find_by_handle, "FindDeviceFromPlatformHandle", 0);
missing_method!(find_by_string, "FindDeviceFromPlatformString", 0);
missing_method!(enable_oem, "EnableOemDevice", MISSING_HRESULT);
missing_method!(set_focus_policy, "SetFocusPolicy", 0);

fn vtable() -> &'static VTable {
    VTABLE.get_or_init(|| {
        VTable([
            query_interface as *const () as usize,
            add_ref as *const () as usize,
            release as *const () as usize,
            timestamp as *const () as usize,
            current_reading as *const () as usize,
            next_reading as *const () as usize,
            previous_reading as *const () as usize,
            temporal_reading as *const () as usize,
            register_reading as *const () as usize,
            register_device as *const () as usize,
            register_guide as *const () as usize,
            register_keyboard as *const () as usize,
            stop_callback as *const () as usize,
            unregister_callback as *const () as usize,
            create_dispatcher as *const () as usize,
            create_aggregate as *const () as usize,
            find_by_id as *const () as usize,
            find_by_object as *const () as usize,
            find_by_handle as *const () as usize,
            find_by_string as *const () as usize,
            enable_oem as *const () as usize,
            set_focus_policy as *const () as usize,
        ])
    })
}

/// Ordinal 1. Returns the shared input object.
extern "system" fn game_input_create(out: *mut *const Object) -> i32 {
    if out.is_null() {
        return E_INVALIDARG;
    }
    let object = OBJECT.get_or_init(|| Object {
        vtable: vtable().0.as_ptr(),
    });
    // SAFETY: checked non-null; the title passes room for a pointer.
    unsafe { out.write(object) };
    S_OK
}

/// The static object's address, once `GameInputCreate` has initialised it.
pub fn object_address() -> Option<usize> {
    OBJECT.get().map(|object| object as *const Object as usize)
}

/// The 22-slot table's address, for ownership checks in the breakpoint logger.
pub fn vtable_address() -> usize {
    vtable().0.as_ptr() as usize
}

pub fn module() -> HleModule {
    HleModule {
        dlls: &["gameinput.dll"],
        exports: vec![HleExport {
            name: "GameInputCreate",
            address: game_input_create as *const () as usize,
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_null_out_pointer_is_invalid() {
        assert_eq!(game_input_create(std::ptr::null_mut()), E_INVALIDARG);
    }

    #[test]
    fn create_returns_an_object_with_the_console_table() {
        let mut object: *const Object = std::ptr::null();
        assert_eq!(game_input_create(&mut object), S_OK);
        assert!(!object.is_null());
        // SAFETY: `create` wrote one of our static objects.
        let table = unsafe { (*object).vtable };
        assert!(!table.is_null());
        // SAFETY: the table has 22 entries; AddRef is slot 1, Release slot 2.
        unsafe {
            assert_eq!(*table.add(1), add_ref as *const () as usize);
            assert_eq!(*table.add(2), release as *const () as usize);
        }
    }

    #[test]
    fn reference_counting_is_static() {
        assert_eq!(add_ref(std::ptr::null()), 1);
        assert_eq!(release(std::ptr::null()), 0);
    }

    #[test]
    fn an_unknown_interface_is_refused_and_cleared() {
        let iid = [0u8; 16];
        let mut out: *const c_void = std::ptr::dangling::<c_void>();
        assert_eq!(
            query_interface(std::ptr::null(), &iid, &mut out),
            E_NOINTERFACE
        );
        assert!(out.is_null());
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
