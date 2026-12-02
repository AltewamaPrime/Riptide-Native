//! `d3d12_xs.dll`: the console graphics entry points.
//!
//! The first export the title calls is `D3D12ConfigureVirtualMemoryX`, before any
//! graphics allocation. Its contract is small: validate the configuration and
//! return the graphics-address range. On this port graphics addresses are host
//! user-space addresses, because the renderer maps its resources into the same
//! process. Device creation and root-signature work stay separate.
//!
//! Behavioural reference: `victory-gpu/src/device.rs:197-230` in the translator
//! checkout. That function does the same three things and creates no device.

use std::collections::HashSet;
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

use windows_sys::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};

use super::{HleExport, HleModule};

pub const S_OK: i32 = 0;
pub const S_FALSE: i32 = 1;
pub const E_INVALIDARG: i32 = 0x8007_0057_u32 as i32;
pub const E_NOINTERFACE: i32 = 0x8000_4002_u32 as i32;
pub const E_NOTIMPL: i32 = 0x8000_4001_u32 as i32;

/// The configuration the title passes to `D3D12ConfigureVirtualMemoryX`.
///
/// Inputs: `flags`, `page_table_pages` (4 MiB pages) and `preserved_bytes`.
/// Outputs: `lowest` and `highest`, the range graphics addresses fall in.
#[repr(C)]
#[derive(Debug, Default)]
pub struct VirtualMemory {
    flags: u32,
    page_table_pages: u32,
    preserved_bytes: u32,
    lowest: u64,
    highest: u64,
}

const _: () = assert!(std::mem::size_of::<VirtualMemory>() == 0x20);

fn user_space() -> (u64, u64) {
    // SAFETY: plain data, filled in by the call.
    let mut info: SYSTEM_INFO = unsafe { std::mem::zeroed() };
    // SAFETY: a valid out pointer.
    unsafe { GetSystemInfo(&mut info) };
    (
        info.lpMinimumApplicationAddress as u64,
        info.lpMaximumApplicationAddress as u64,
    )
}

extern "system" fn configure_virtual_memory(config: *mut VirtualMemory) -> i32 {
    if config.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: the title passes room for the whole structure; checked non-null.
    let Some(config) = (unsafe { config.as_mut() }) else {
        return E_INVALIDARG;
    };
    tracing::info!(
        flags = config.flags,
        page_table_pages = config.page_table_pages,
        preserved_bytes = config.preserved_bytes,
        "graphics virtual memory"
    );
    let (lowest, highest) = user_space();
    if lowest == 0 || highest == 0 || highest <= lowest {
        tracing::error!(lowest, highest, "graphics virtual memory range is invalid");
        return E_INVALIDARG;
    }
    config.lowest = lowest;
    config.highest = highest;
    S_OK
}

/// The console device object. `out_of_line[0]` at `+0x18` is non-zero: the title
/// tests that byte before inlining a device call.
#[repr(C)]
struct DeviceObject {
    vtable: *const usize,
    _reserved: u64,
    _null_constant_buffer: u64,
    out_of_line: [u32; 16],
}

const _: () = assert!(std::mem::size_of::<DeviceObject>() == 0x58);
const _: () = assert!(std::mem::offset_of!(DeviceObject, out_of_line) == 0x18);

// SAFETY: the table is static and the object has no mutable state the title can see.
unsafe impl Send for DeviceObject {}
// SAFETY: as above.
unsafe impl Sync for DeviceObject {}

struct DeviceVTable([usize; 160]);
// SAFETY: function addresses only.
unsafe impl Sync for DeviceVTable {}

static DEVICE: OnceLock<DeviceObject> = OnceLock::new();
static DEVICE_VTABLE: OnceLock<DeviceVTable> = OnceLock::new();
static DEVICE_MISSING: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();

fn note_missing(method: &'static str) {
    let first = DEVICE_MISSING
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
        eprintln!("MISSING-D3D12 {method} from {from} -> E_NOTIMPL");
        tracing::error!(method, from = %from, "MISSING-D3D12");
    }
}

extern "system" fn device_query(
    _this: *const DeviceObject,
    iid: *const [u8; 16],
    out: *mut *mut c_void,
) -> i32 {
    if !out.is_null() {
        // SAFETY: checked non-null.
        unsafe { out.write(std::ptr::null_mut()) };
    }
    if !iid.is_null() {
        note_missing("Device.QueryInterface");
    }
    E_NOINTERFACE
}

extern "system" fn device_add_ref(_this: *const DeviceObject) -> u32 {
    1
}

extern "system" fn device_release(_this: *const DeviceObject) -> u32 {
    0
}

extern "system" fn device_node_count(_this: *const DeviceObject) -> u32 {
    1
}

macro_rules! missing_device {
    ($name:ident, $label:literal) => {
        extern "system" fn $name(
            _this: *const DeviceObject,
            _a: usize,
            _b: usize,
            _c: usize,
            _d: usize,
            _e: usize,
            _f: usize,
        ) -> u64 {
            note_missing($label);
            E_NOTIMPL as u32 as u64
        }
    };
}

missing_device!(create_command_queue, "Device.CreateCommandQueue");
missing_device!(create_command_allocator, "Device.CreateCommandAllocator");
missing_device!(create_command_list, "Device.CreateCommandList");
missing_device!(check_feature_support, "Device.CheckFeatureSupport");
missing_device!(create_descriptor_heap, "Device.CreateDescriptorHeap");
missing_device!(create_root_signature, "Device.CreateRootSignature");
missing_device!(create_committed_resource, "Device.CreateCommittedResource");
missing_device!(create_heap, "Device.CreateHeap");
missing_device!(create_fence, "Device.CreateFence");
missing_device!(create_query_heap, "Device.CreateQueryHeap");
missing_device!(get_custom_heap_properties, "Device.GetCustomHeapProperties");

extern "system" fn device_missing_unknown(
    _this: *const DeviceObject,
    _a: usize,
    _b: usize,
    _c: usize,
    _d: usize,
    _e: usize,
    _f: usize,
) -> u64 {
    note_missing("Device.Unknown");
    E_NOTIMPL as u32 as u64
}

fn device_vtable() -> &'static DeviceVTable {
    DEVICE_VTABLE.get_or_init(|| {
        let mut table = [device_missing_unknown as *const () as usize; 160];
        table[0] = device_query as *const () as usize;
        table[1] = device_add_ref as *const () as usize;
        table[2] = device_release as *const () as usize;
        table[7] = device_node_count as *const () as usize;
        table[8] = create_command_queue as *const () as usize;
        table[9] = create_command_allocator as *const () as usize;
        table[12] = create_command_list as *const () as usize;
        table[13] = check_feature_support as *const () as usize;
        table[14] = create_descriptor_heap as *const () as usize;
        table[16] = create_root_signature as *const () as usize;
        table[26] = get_custom_heap_properties as *const () as usize;
        table[27] = create_committed_resource as *const () as usize;
        table[28] = create_heap as *const () as usize;
        table[36] = create_fence as *const () as usize;
        table[39] = create_query_heap as *const () as usize;
        DeviceVTable(table)
    })
}

fn device() -> &'static DeviceObject {
    DEVICE.get_or_init(|| DeviceObject {
        vtable: device_vtable().0.as_ptr(),
        _reserved: 0,
        _null_constant_buffer: 0,
        out_of_line: [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    })
}

extern "system" fn create_device(
    _adapter: *const c_void,
    parameters: *const u32,
    iid: *const [u8; 16],
    out: *mut *mut c_void,
) -> i32 {
    if parameters.is_null() || iid.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: checked non-null; the title passes its version word and IID.
    let (version, iid) = unsafe { (*parameters, *iid) };
    tracing::info!(
        version = format_args!("{version:#x}"),
        iid = ?iid,
        "D3D12.X device (boot instrument)"
    );
    if out.is_null() {
        return S_FALSE;
    }
    let object = device() as *const DeviceObject as *mut c_void;
    // SAFETY: checked non-null; writes our static device object.
    unsafe { out.write(object) };
    S_OK
}

pub fn module() -> HleModule {
    HleModule {
        dlls: &["d3d12_xs.dll"],
        exports: vec![
            HleExport {
                name: "D3D12ConfigureVirtualMemoryX",
                address: configure_virtual_memory as *const () as usize,
            },
            HleExport {
                name: "D3D12XboxCreateDevice",
                address: create_device as *const () as usize,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_configuration_has_the_console_layout() {
        assert_eq!(std::mem::size_of::<VirtualMemory>(), 0x20);
        assert_eq!(std::mem::offset_of!(VirtualMemory, lowest), 0x10);
        assert_eq!(std::mem::offset_of!(VirtualMemory, highest), 0x18);
    }

    #[test]
    fn a_null_configuration_is_invalid() {
        assert_eq!(configure_virtual_memory(std::ptr::null_mut()), E_INVALIDARG);
    }

    #[test]
    fn a_configuration_comes_back_with_the_user_space_range() {
        let mut config = VirtualMemory::default();
        assert_eq!(configure_virtual_memory(&mut config), S_OK);
        assert!(config.lowest > 0);
        assert!(config.highest > config.lowest);
    }

    #[test]
    fn the_exports_have_claims() {
        let module = module();
        assert_eq!(module.exports.len(), 2);
        for export in &module.exports {
            assert!(
                crate::bind::claim(export.name).is_some(),
                "{} has no claim",
                export.name
            );
        }
    }

    #[test]
    fn device_creation_returns_the_boot_device() {
        let version = 0x0002_0004u32;
        let iid = [0u8; 16];
        let mut device: *mut c_void = std::ptr::null_mut();
        assert_eq!(
            create_device(std::ptr::null(), &version, &iid, &mut device),
            S_OK
        );
        assert!(!device.is_null());
        // SAFETY: `create_device` wrote our static device object.
        unsafe {
            let object = device as *const DeviceObject;
            assert_ne!((*object).out_of_line[0], 0, "byte +0x18 must be non-zero");
            assert_eq!((*object).vtable, device_vtable().0.as_ptr());
            assert_eq!(device_node_count(object), 1);
            assert_eq!(device_add_ref(object), 1);
            assert_eq!(device_release(object), 0);
        }
    }

    #[test]
    fn device_creation_rejects_null_arguments() {
        let version = 0x0002_0004u32;
        let iid = [0u8; 16];
        assert_eq!(
            create_device(
                std::ptr::null(),
                std::ptr::null(),
                &iid,
                std::ptr::null_mut()
            ),
            E_INVALIDARG
        );
        assert_eq!(
            create_device(
                std::ptr::null(),
                &version,
                std::ptr::null(),
                std::ptr::null_mut()
            ),
            E_INVALIDARG
        );
    }
}
