//! `d3d12_xs.dll`: the console graphics entry points.
//!
//! The title asks for graphics virtual memory, then a device, then a queue. This
//! module serves those three calls in one of two modes:
//!
//! - **instrument** (default): a console-shaped device whose methods are real
//!   `IUnknown` entries and whose unimplemented methods fail by name. It records
//!   what the title asks for and fabricates no GPU object.
//! - **real** (`RIPTIDE_D3D12_REAL=1`): a host `ID3D12Device` created with
//!   `D3D12CreateDevice` on the adapter the host picks. The same console-shaped
//!   slot table forwards the methods that are real and keeps naming every method
//!   that is not. The boot instrument stays available for comparison.
//!
//! The first real methods are `GetCustomHeapProperties` (a query, answered with
//! documented host defaults) and `CreateCommandQueue` (a real host
//! `ID3D12CommandQueue` behind the console queue shape). No resource, heap or
//! swapchain is created until the title asks for one by name.
//!
//! Behavioural reference: `victory-gpu/src/device.rs`, `queue.rs:491-580` and
//! `resource.rs:3859-3889` in the translator checkout.

use std::collections::HashSet;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};

use super::{HleExport, HleModule};

pub const S_OK: i32 = 0;
pub const S_FALSE: i32 = 1;
pub const E_FAIL: i32 = 0x8000_4005_u32 as i32;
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

/// A Windows GUID with its natural alignment. The host D3D12 calls take
/// pointers to it, so it must not be a byte array.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

/// `ID3D12Device` and `ID3D12CommandQueue`. The title passes console IIDs; the
/// host is asked for its own interfaces and the console-shaped wrapper is what
/// the title receives.
const IID_ID3D12_DEVICE: Guid = Guid {
    data1: 0x1898_19f1,
    data2: 0x1db6,
    data3: 0x4b57,
    data4: [0xbe, 0x54, 0x18, 0x21, 0x33, 0x9b, 0x85, 0xf7],
};
const IID_ID3D12_COMMAND_QUEUE: Guid = Guid {
    data1: 0x0ec8_70a6,
    data2: 0x5d7e,
    data3: 0x4c22,
    data4: [0x8c, 0xfc, 0x5b, 0xaa, 0xe0, 0x76, 0x16, 0xed],
};

const D3D_FEATURE_LEVEL_12_0: u32 = 0xc000;

/// The console device object. `out_of_line[0]` at `+0x18` is non-zero: the title
/// tests that byte before inlining a device call. `host` is outside the console
/// prefix and is null in instrument mode.
#[repr(C)]
struct DeviceObject {
    vtable: *const usize,
    _reserved: u64,
    _null_constant_buffer: u64,
    out_of_line: [u32; 16],
    host: *mut c_void,
    refs: AtomicUsize,
}

const _: () = assert!(std::mem::offset_of!(DeviceObject, out_of_line) == 0x18);
const _: () = assert!(std::mem::offset_of!(DeviceObject, host) == 0x58);

// SAFETY: the table is static and the count is atomic.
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

// ---- host COM calls -------------------------------------------------------

type HostRelease = unsafe extern "system" fn(*mut c_void) -> u32;

unsafe fn host_vtable(object: *mut c_void, slot: usize) -> usize {
    // SAFETY: a live COM object; its first word is the table.
    let vtable = unsafe { *(object as *mut *const usize) };
    // SAFETY: every D3D12 interface has at least this slot.
    unsafe { *vtable.add(slot) }
}

unsafe fn host_method<F>(object: *mut c_void, slot: usize) -> F {
    let address = unsafe { host_vtable(object, slot) };
    // SAFETY: the caller names the interface method (slot) and its signature.
    unsafe { std::mem::transmute_copy(&address) }
}

unsafe fn host_release(object: *mut c_void) {
    if object.is_null() {
        return;
    }
    // SAFETY: IUnknown::Release is slot 2 on every host interface.
    let release = unsafe { host_method::<HostRelease>(object, 2) };
    unsafe { release(object) };
}

type HostD3D12CreateDevice =
    unsafe extern "system" fn(*mut c_void, u32, *const Guid, *mut *mut c_void) -> i32;

fn host_d3d12_create_device() -> Option<HostD3D12CreateDevice> {
    static ADDRESS: OnceLock<Option<usize>> = OnceLock::new();
    let address = *ADDRESS.get_or_init(|| {
        let name: Vec<u16> = "d3d12.dll\0".encode_utf16().collect();
        // SAFETY: a NUL-terminated wide name.
        let module = unsafe { LoadLibraryW(name.as_ptr()) };
        if module.is_null() {
            tracing::error!("d3d12.dll did not load");
            return None;
        }
        // SAFETY: a NUL-terminated export name.
        unsafe { GetProcAddress(module, c"D3D12CreateDevice".as_ptr().cast()) }
            .map(|function| function as usize)
    });
    // SAFETY: the export has the documented D3D12CreateDevice signature.
    address.map(|address| unsafe { std::mem::transmute::<usize, HostD3D12CreateDevice>(address) })
}

fn real_device_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var_os("RIPTIDE_D3D12_REAL")
            .and_then(|value| value.to_str().map(str::to_owned))
            .is_some_and(|value| value == "1")
    })
}

// ---- the console device table ---------------------------------------------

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

extern "system" fn device_add_ref(this: *mut DeviceObject) -> u32 {
    if this.is_null() {
        return 0;
    }
    // SAFETY: checked non-null; the object lives for the call.
    let device = unsafe { &*this };
    if device.host.is_null() {
        return 1;
    }
    device.refs.fetch_add(1, Ordering::Relaxed) as u32 + 1
}

extern "system" fn device_release(this: *mut DeviceObject) -> u32 {
    if this.is_null() {
        return 0;
    }
    // SAFETY: checked non-null; the object lives for the call.
    let host = unsafe { (*this).host };
    if host.is_null() {
        return 0;
    }
    // SAFETY: as above.
    let left = unsafe { (*this).refs.fetch_sub(1, Ordering::AcqRel) } - 1;
    if left == 0 {
        // SAFETY: the last reference releases the host and the wrapper.
        unsafe {
            host_release(host);
            drop(Box::from_raw(this));
        }
    }
    left as u32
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

missing_device!(create_command_allocator, "Device.CreateCommandAllocator");
missing_device!(create_command_list, "Device.CreateCommandList");
missing_device!(check_feature_support, "Device.CheckFeatureSupport");
missing_device!(create_descriptor_heap, "Device.CreateDescriptorHeap");
missing_device!(create_root_signature, "Device.CreateRootSignature");
missing_device!(create_committed_resource, "Device.CreateCommittedResource");
missing_device!(create_heap, "Device.CreateHeap");
missing_device!(create_fence, "Device.CreateFence");
missing_device!(create_query_heap, "Device.CreateQueryHeap");
missing_device!(create_command_queue_x, "Device.CreateCommandQueueX");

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

/// The console `GetCustomHeapProperties` result: 20 bytes, returned through
/// the hidden first argument as the title's caller expects.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CustomHeapProperties {
    kind: u32,
    cpu_pages: u32,
    pool: u32,
    creation_nodes: u32,
    visible_nodes: u32,
}

const _: () = assert!(std::mem::size_of::<CustomHeapProperties>() == 20);

const D3D12_HEAP_TYPE_CUSTOM: u32 = 4;
const D3D12_CPU_PAGE_PROPERTY_WRITE_BACK: u32 = 3;

/// Answer the heap query with host defaults rather than a placeholder. The
/// memory is CPU-visible and has no L0 preference; heap alignment (the 64 KiB
/// `riptide-mem` page) is chosen when a heap is actually created, not here.
extern "system" fn get_custom_heap_properties(
    out: *mut CustomHeapProperties,
    _this: *mut DeviceObject,
    nodes: u32,
    kind: u32,
) -> *mut CustomHeapProperties {
    let nodes = nodes.max(1);
    let properties = CustomHeapProperties {
        kind: D3D12_HEAP_TYPE_CUSTOM,
        cpu_pages: D3D12_CPU_PAGE_PROPERTY_WRITE_BACK,
        pool: 0,
        creation_nodes: nodes,
        visible_nodes: nodes,
    };
    eprintln!(
        "D3D12-HEAP nodes={nodes} kind={kind} -> kind={} cpu_pages={} pool={} creation_nodes={} visible_nodes={}",
        properties.kind,
        properties.cpu_pages,
        properties.pool,
        properties.creation_nodes,
        properties.visible_nodes
    );
    if !out.is_null() {
        // SAFETY: the title passes room for the result.
        unsafe { out.write(properties) };
    }
    out
}

/// The console queue description at device slot 8: a list type, priority,
/// flags and node mask, the same 16 bytes as the host descriptor.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CommandQueueDesc {
    kind: u32,
    priority: i32,
    flags: u32,
    node_mask: u32,
}

const _: () = assert!(std::mem::size_of::<CommandQueueDesc>() == 16);

/// The console queue object header: table, bits, references; the title reads
/// the list type at `+0x10`.
#[repr(C)]
struct QueueObject {
    vtable: *const usize,
    bits: u32,
    refs: AtomicU32,
    kind: u32,
    _pad: u32,
    desc: CommandQueueDesc,
    host: *mut c_void,
    device: *mut DeviceObject,
}

const _: () = assert!(std::mem::offset_of!(QueueObject, kind) == 0x10);
const _: () = assert!(std::mem::offset_of!(QueueObject, desc) == 0x18);

struct QueueVTable([usize; 64]);
// SAFETY: function addresses only.
unsafe impl Sync for QueueVTable {}

static QUEUE_VTABLE: OnceLock<QueueVTable> = OnceLock::new();

type HostCreateCommandQueue = unsafe extern "system" fn(
    *mut c_void,
    *const CommandQueueDesc,
    *const Guid,
    *mut *mut c_void,
) -> i32;
type HostTimestampFrequency = unsafe extern "system" fn(*mut c_void, *mut u64) -> i32;

extern "system" fn queue_query(
    _this: *mut QueueObject,
    iid: *const [u8; 16],
    out: *mut *mut c_void,
) -> i32 {
    if !out.is_null() {
        // SAFETY: checked non-null.
        unsafe { out.write(std::ptr::null_mut()) };
    }
    if !iid.is_null() {
        note_missing("Queue.QueryInterface");
    }
    E_NOINTERFACE
}

extern "system" fn queue_add_ref(this: *mut QueueObject) -> u32 {
    if this.is_null() {
        return 0;
    }
    // SAFETY: checked non-null; the object lives for the call.
    (unsafe { (*this).refs.fetch_add(1, Ordering::Relaxed) }) + 1
}

extern "system" fn queue_release(this: *mut QueueObject) -> u32 {
    if this.is_null() {
        return 0;
    }
    // SAFETY: checked non-null; the object lives for the call.
    let previous = unsafe { (*this).refs.fetch_sub(1, Ordering::AcqRel) };
    let left = previous - 1;
    if left == 0 {
        // SAFETY: the last reference releases the host queue and the wrapper.
        let host = unsafe { (*this).host };
        if !host.is_null() {
            unsafe { host_release(host) };
        }
        unsafe { drop(Box::from_raw(this)) };
    }
    left
}

extern "system" fn queue_parent_device(this: *mut QueueObject) -> *mut c_void {
    if this.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: checked non-null.
    let device = unsafe { (*this).device };
    if device.is_null() {
        return std::ptr::null_mut();
    }
    device_add_ref(device);
    device as *mut c_void
}

/// No console command list is a host list yet: `Device.CreateCommandList` still
/// fails by name, so forwarding a console pointer to the host queue would crash.
/// Name the gap instead of pretending a submission ran.
extern "system" fn queue_execute(_this: *mut QueueObject, count: u32, lists: *const *mut c_void) {
    if count == 0 || lists.is_null() {
        return;
    }
    note_missing("Queue.ExecuteCommandLists");
}

/// Fences are still a named gap (`Device.CreateFence` is not implemented), so a
/// non-null fence cannot be a host fence yet. Do not pass it to the host queue.
extern "system" fn queue_signal(_this: *mut QueueObject, fence: *mut c_void, _value: u64) -> i32 {
    if fence.is_null() {
        return E_INVALIDARG;
    }
    note_missing("Queue.Signal");
    E_NOTIMPL
}

extern "system" fn queue_wait(_this: *mut QueueObject, fence: *mut c_void, _value: u64) -> i32 {
    if fence.is_null() {
        return E_INVALIDARG;
    }
    note_missing("Queue.Wait");
    E_NOTIMPL
}

extern "system" fn queue_timestamp_frequency(this: *mut QueueObject, out: *mut u64) -> i32 {
    if this.is_null() || out.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: checked non-null.
    let host = unsafe { (*this).host };
    if host.is_null() {
        note_missing("Queue.GetTimestampFrequency");
        return E_NOTIMPL;
    }
    let frequency = unsafe { host_method::<HostTimestampFrequency>(host, 16) };
    unsafe { frequency(host, out) }
}

extern "system" fn queue_desc(this: *mut QueueObject, out: *mut CommandQueueDesc) {
    if this.is_null() || out.is_null() {
        return;
    }
    // SAFETY: checked non-null; the description is copied out.
    unsafe { out.write((*this).desc) };
}

extern "system" fn queue_missing_unknown(
    _this: *mut QueueObject,
    _a: usize,
    _b: usize,
    _c: usize,
    _d: usize,
    _e: usize,
    _f: usize,
) -> u64 {
    note_missing("Queue.Unknown");
    E_NOTIMPL as u32 as u64
}

fn queue_vtable() -> &'static QueueVTable {
    QUEUE_VTABLE.get_or_init(|| {
        let mut table = [queue_missing_unknown as *const () as usize; 64];
        table[0] = queue_query as *const () as usize;
        table[1] = queue_add_ref as *const () as usize;
        table[2] = queue_release as *const () as usize;
        table[7] = queue_parent_device as *const () as usize;
        table[10] = queue_execute as *const () as usize;
        table[14] = queue_signal as *const () as usize;
        table[15] = queue_wait as *const () as usize;
        table[16] = queue_timestamp_frequency as *const () as usize;
        table[26] = queue_desc as *const () as usize;
        QueueVTable(table)
    })
}

extern "system" fn create_command_queue(
    this: *mut DeviceObject,
    desc: *const CommandQueueDesc,
    _iid: *const [u8; 16],
    out: *mut *mut c_void,
) -> i32 {
    if this.is_null() || desc.is_null() || out.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: checked non-null.
    unsafe { out.write(std::ptr::null_mut()) };
    // SAFETY: checked non-null; the description is copied out.
    let requested = unsafe { *desc };
    // SAFETY: checked non-null; the device lives for the call.
    let device = unsafe { &*this };
    eprintln!(
        "D3D12-QUEUE request kind={} priority={} flags={:#x} node_mask={}",
        requested.kind, requested.priority, requested.flags, requested.node_mask
    );
    if device.host.is_null() {
        note_missing("Device.CreateCommandQueue");
        return E_NOTIMPL;
    }
    let create = unsafe { host_method::<HostCreateCommandQueue>(device.host, 8) };
    let mut host_queue: *mut c_void = std::ptr::null_mut();
    // SAFETY: the host device and a host descriptor; the console IID is not
    // passed to the host because the host creates its own interface.
    let hr = unsafe {
        create(
            device.host,
            &requested,
            &IID_ID3D12_COMMAND_QUEUE,
            &mut host_queue,
        )
    };
    if hr < 0 || host_queue.is_null() {
        eprintln!("D3D12-QUEUE host create failed hr={:#x}", hr as u32);
        return if hr < 0 { hr } else { E_FAIL };
    }
    let queue = Box::new(QueueObject {
        vtable: queue_vtable().0.as_ptr(),
        bits: 0,
        refs: AtomicU32::new(1),
        kind: requested.kind,
        _pad: 0,
        desc: requested,
        host: host_queue,
        device: this,
    });
    let pointer = Box::into_raw(queue);
    // SAFETY: checked non-null.
    unsafe { out.write(pointer as *mut c_void) };
    eprintln!(
        "D3D12-QUEUE created host={host_queue:p} kind={} priority={} flags={:#x} node_mask={}",
        requested.kind, requested.priority, requested.flags, requested.node_mask
    );
    S_OK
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
        table[48] = create_command_queue_x as *const () as usize;
        DeviceVTable(table)
    })
}

fn device() -> &'static DeviceObject {
    DEVICE.get_or_init(|| DeviceObject {
        vtable: device_vtable().0.as_ptr(),
        _reserved: 0,
        _null_constant_buffer: 0,
        out_of_line: [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        host: std::ptr::null_mut(),
        refs: AtomicUsize::new(1),
    })
}

fn create_device_with(
    real: bool,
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
        real,
        "D3D12.X device"
    );
    if out.is_null() {
        return S_FALSE;
    }
    if !real {
        eprintln!("D3D12-DEVICE mode=instrument");
        let object = device() as *const DeviceObject as *mut c_void;
        // SAFETY: checked non-null.
        unsafe { out.write(object) };
        return S_OK;
    }
    let Some(create) = host_d3d12_create_device() else {
        eprintln!("D3D12-DEVICE mode=real d3d12.dll or D3D12CreateDevice missing");
        return E_FAIL;
    };
    let mut host: *mut c_void = std::ptr::null_mut();
    // SAFETY: the host picks the adapter; the out pointer is ours.
    let hr = unsafe {
        create(
            std::ptr::null_mut(),
            D3D_FEATURE_LEVEL_12_0,
            &IID_ID3D12_DEVICE,
            &mut host,
        )
    };
    if hr < 0 || host.is_null() {
        eprintln!("D3D12-DEVICE mode=real create failed hr={:#x}", hr as u32);
        return if hr < 0 { hr } else { E_FAIL };
    }
    let object = Box::new(DeviceObject {
        vtable: device_vtable().0.as_ptr(),
        _reserved: 0,
        _null_constant_buffer: 0,
        out_of_line: [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        host,
        refs: AtomicUsize::new(1),
    });
    let pointer = Box::into_raw(object);
    // SAFETY: checked non-null.
    unsafe { out.write(pointer as *mut c_void) };
    eprintln!("D3D12-DEVICE mode=real host={host:p} feature=12_0");
    S_OK
}

extern "system" fn create_device(
    _adapter: *const c_void,
    parameters: *const u32,
    iid: *const [u8; 16],
    out: *mut *mut c_void,
) -> i32 {
    create_device_with(real_device_enabled(), parameters, iid, out)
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
    fn the_console_prefixes_are_where_the_title_reads_them() {
        assert_eq!(std::mem::offset_of!(DeviceObject, out_of_line), 0x18);
        assert_eq!(std::mem::offset_of!(DeviceObject, host), 0x58);
        assert_eq!(std::mem::offset_of!(QueueObject, kind), 0x10);
        assert_eq!(std::mem::offset_of!(QueueObject, desc), 0x18);
        assert_eq!(std::mem::size_of::<CustomHeapProperties>(), 20);
        assert_eq!(std::mem::size_of::<CommandQueueDesc>(), 16);
    }

    #[test]
    fn device_creation_returns_the_boot_device() {
        let version = 0x0002_0004u32;
        let iid = [0u8; 16];
        let mut device: *mut c_void = std::ptr::null_mut();
        assert_eq!(create_device_with(false, &version, &iid, &mut device), S_OK);
        assert!(!device.is_null());
        // SAFETY: `create_device_with` wrote our static device object.
        unsafe {
            let object = device as *const DeviceObject;
            assert_ne!((*object).out_of_line[0], 0, "byte +0x18 must be non-zero");
            assert_eq!((*object).vtable, device_vtable().0.as_ptr());
            assert_eq!(device_node_count(object), 1);
            assert_eq!(device_add_ref(object.cast_mut()), 1);
            assert_eq!(device_release(object.cast_mut()), 0);
        }
    }

    #[test]
    fn device_creation_rejects_null_arguments() {
        let version = 0x0002_0004u32;
        let iid = [0u8; 16];
        assert_eq!(
            create_device_with(false, std::ptr::null(), &iid, std::ptr::null_mut()),
            E_INVALIDARG
        );
        assert_eq!(
            create_device_with(false, &version, std::ptr::null(), std::ptr::null_mut()),
            E_INVALIDARG
        );
    }

    #[test]
    fn custom_heap_properties_are_custom_and_cpu_visible() {
        let mut properties = CustomHeapProperties::default();
        let returned = get_custom_heap_properties(&mut properties, std::ptr::null_mut(), 0, 2);
        assert_eq!(returned, std::ptr::from_mut(&mut properties));
        assert_eq!(properties.kind, D3D12_HEAP_TYPE_CUSTOM);
        assert_eq!(properties.cpu_pages, D3D12_CPU_PAGE_PROPERTY_WRITE_BACK);
        assert_eq!(properties.pool, 0);
        assert_eq!(properties.creation_nodes, 1);
        assert_eq!(properties.visible_nodes, 1);
    }

    #[test]
    fn custom_heap_properties_tolerate_a_null_output() {
        assert!(
            get_custom_heap_properties(std::ptr::null_mut(), std::ptr::null_mut(), 1, 1).is_null()
        );
    }

    #[test]
    fn the_instrument_queue_creation_fails_by_name() {
        let desc = CommandQueueDesc {
            kind: 0,
            priority: 0,
            flags: 0,
            node_mask: 1,
        };
        let mut queue: *mut c_void = std::ptr::null_mut();
        let instrument = std::ptr::from_ref(device()).cast_mut();
        assert_eq!(
            create_command_queue(instrument, &desc, std::ptr::null(), &mut queue),
            E_NOTIMPL
        );
        assert!(queue.is_null());
    }
}
