//! `acphal.dll`: the console APU heap — host memory with 32-bit device
//! addresses, which the title allocates its audio buffers from.
//!
//! Reference: `victory-hle/src/modules/audio.rs:39-227` (public-v082). The
//! title calls `ApuCreateHeap(cached, non_cached)` during init (title
//! `+0x43ad938`), then `ApuAlloc`; the host pointer and its device address
//! round-trip through `ApuMapVirtualAddress`/`ApuMapApuAddress`. Playback
//! (XMA, SHAPE units, WASAPI) is not implemented here: a later device or
//! stream call is a named `MISSING-CALL` until it is real.
#![allow(non_snake_case)]
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::alloc::Layout;
use std::collections::{BTreeMap, VecDeque};
use std::ffi::c_void;
use std::sync::{Mutex, MutexGuard};

use super::HleExport;
use super::HleModule;
use super::xasync::E_INVALIDARG;
use super::xgameruntime::{HRESULT, S_OK};

const E_OUTOFMEMORY: HRESULT = 0x8007_000E_u32 as i32;
const ALREADY_ALLOCATED: HRESULT = 0x8ACA_0001_u32 as i32;

/// Device addresses start above 0, which means "none" to the title.
const APU_BASE: u32 = 0x0001_0000;

struct Block {
    size: usize,
    apu: u32,
    layout: Layout,
}

#[derive(Default)]
struct Heap {
    /// By host address.
    blocks: BTreeMap<usize, Block>,
    /// Host address by device address.
    by_apu: BTreeMap<u32, usize>,
    /// Free device address ranges, start to end.
    free: BTreeMap<u32, u32>,
    /// Set by `ApuCreateHeap` or the first allocation.
    created: bool,
    /// The sizes the title asked for (recorded, not enforced as limits).
    cached: u32,
    non_cached: u32,
}

static HEAP: Mutex<Heap> = Mutex::new(Heap {
    blocks: BTreeMap::new(),
    by_apu: BTreeMap::new(),
    free: BTreeMap::new(),
    created: false,
    cached: 0,
    non_cached: 0,
});

fn lock() -> MutexGuard<'static, Heap> {
    HEAP.lock().unwrap_or_else(|error| error.into_inner())
}

impl Heap {
    /// First fit in the free ranges.
    fn take(&mut self, size: u32, align: u32) -> Option<u32> {
        if self.free.is_empty() && !self.created {
            self.free.insert(APU_BASE, u32::MAX);
        }
        self.created = true;
        let (start, end, apu) = self.free.iter().find_map(|(&start, &end)| {
            let apu = start.checked_next_multiple_of(align)?;
            (apu.checked_add(size)? <= end).then_some((start, end, apu))
        })?;
        self.free.remove(&start);
        if start < apu {
            self.free.insert(start, apu);
        }
        if apu + size < end {
            self.free.insert(apu + size, end);
        }
        Some(apu)
    }

    fn give_back(&mut self, mut start: u32, mut end: u32) {
        if let Some((&before, &before_end)) = self.free.range(..start).next_back()
            && before_end == start
        {
            self.free.remove(&before);
            start = before;
        }
        if let Some(after_end) = self.free.remove(&end) {
            end = after_end;
        }
        self.free.insert(start, end);
    }
}

/// Zeroed host memory and its device address.
fn heap_alloc(size: usize, align: usize) -> Option<(*mut u8, u32)> {
    let layout = Layout::from_size_align(size.max(1), align.max(16)).ok()?;
    let mut heap = lock();
    let apu = heap.take(u32::try_from(layout.size()).ok()?, align as u32)?;
    // SAFETY: non-zero size.
    let ptr = unsafe { std::alloc::alloc_zeroed(layout) };
    if ptr.is_null() {
        heap.give_back(apu, apu + layout.size() as u32);
        return None;
    }
    heap.blocks
        .insert(ptr as usize, Block { size, apu, layout });
    heap.by_apu.insert(apu, ptr as usize);
    Some((ptr, apu))
}

fn heap_free(ptr: *mut u8) {
    let mut heap = lock();
    let Some(block) = heap.blocks.remove(&(ptr as usize)) else {
        return;
    };
    heap.by_apu.remove(&block.apu);
    heap.give_back(block.apu, block.apu + block.layout.size() as u32);
    drop(heap);
    // SAFETY: allocated by `heap_alloc` with this layout.
    unsafe { std::alloc::dealloc(ptr, block.layout) };
}

fn heap_map(ptr: usize) -> u32 {
    let heap = lock();
    match heap.blocks.range(..=ptr).next_back() {
        Some((&start, block)) if ptr < start + block.size.max(1) => {
            block.apu + (ptr - start) as u32
        }
        _ => 0,
    }
}

fn heap_unmap(apu: u32) -> Option<*mut u8> {
    let heap = lock();
    let (&start, &host) = heap.by_apu.range(..=apu).next_back()?;
    let block = &heap.blocks[&host];
    (apu < start.saturating_add(block.size.max(1) as u32))
        .then(|| (host + (apu - start) as usize) as *mut u8)
}

/// Sizes the heap once, before anything is allocated from it. The console
/// reserves both parts up front; this allocator allocates per block, so the
/// sizes are recorded but not enforced as limits (reference `audio.rs:140-154`).
pub extern "system" fn ApuCreateHeap(cached: u32, non_cached: u32) -> HRESULT {
    if cached == 0 {
        return E_INVALIDARG;
    }
    let mut heap = lock();
    if heap.created {
        eprintln!("D3D12-APU heap already created (cached={cached}); returning ALREADY_ALLOCATED");
        return ALREADY_ALLOCATED;
    }
    heap.created = true;
    heap.cached = cached;
    heap.non_cached = non_cached;
    heap.free.insert(APU_BASE, u32::MAX);
    eprintln!(
        "D3D12-APU heap created cached={cached} non_cached={non_cached} (block allocator; sizes recorded, not enforced)"
    );
    S_OK
}

/// `(out host pointer, optional out device address, size, alignment, flags)`.
pub extern "system" fn ApuAlloc(
    out: *mut *mut c_void,
    apu: *mut u32,
    size: u32,
    align: u32,
    _flags: u32,
) -> HRESULT {
    if out.is_null() || size == 0 || align < 4 || !align.is_power_of_two() {
        return E_INVALIDARG;
    }
    let Some((ptr, address)) = heap_alloc(size as usize, align as usize) else {
        return E_OUTOFMEMORY;
    };
    // SAFETY: checked non-null; optional out parameter checked below.
    unsafe {
        out.write(ptr.cast());
        if !apu.is_null() {
            apu.write(address);
        }
    }
    eprintln!("D3D12-APU alloc host={ptr:p} apu={address:#x} size={size} align={align}");
    S_OK
}

pub extern "system" fn ApuFree(ptr: *mut c_void) {
    heap_free(ptr.cast());
}

pub extern "system" fn ApuMapApuAddress(apu: u32) -> *mut c_void {
    heap_unmap(apu).map_or(std::ptr::null_mut(), |p| p.cast())
}

pub extern "system" fn ApuMapVirtualAddress(ptr: *const c_void) -> u32 {
    heap_map(ptr as usize)
}

pub extern "system" fn ApuIsVirtualAddressValid(ptr: *const c_void, align: u32) -> bool {
    let apu = heap_map(ptr as usize);
    apu != 0 && (align == 0 || apu.is_multiple_of(align))
}

/// Six counts (rate conversion, EQ/compression, filter/volume, DMA, XMA,
/// PCM), then the six host pointers and device addresses the title passes
/// back (reference `audio.rs:229-238`).
#[repr(C)]
pub struct ShapeContexts {
    counts: [u32; 6],
    arrays: [*mut c_void; 6],
    apu: [u32; 6],
}

const _: () = assert!(std::mem::size_of::<ShapeContexts>() == 96);
const _: () = assert!(std::mem::offset_of!(ShapeContexts, arrays) == 24);
const _: () = assert!(std::mem::offset_of!(ShapeContexts, apu) == 72);

/// Bytes per context: rate conversion, DMA and XMA as fmod clears them; the
/// others (not seen yet) get a generous upper bound (`audio.rs:240-242`).
const CONTEXT_BYTES: [usize; 6] = [32, 256, 256, 16, 64, 256];

static CONTEXTS: Mutex<Option<[usize; 6]>> = Mutex::new(None);

const E_FAIL: HRESULT = 0x8000_4005_u32 as i32;

pub extern "system" fn AcpHalAllocateShapeContexts(contexts: *mut ShapeContexts) -> HRESULT {
    if contexts.is_null() {
        return E_INVALIDARG;
    }
    let mut allocated = CONTEXTS.lock().unwrap_or_else(|error| error.into_inner());
    if allocated.is_some() {
        return E_FAIL;
    }
    // SAFETY: the title passes its request; packed fields are copied out.
    let counts = unsafe { std::ptr::addr_of!((*contexts).counts).read_unaligned() };
    let mut arrays: [*mut c_void; 6] = [std::ptr::null_mut(); 6];
    let mut addresses = [0u32; 6];
    for i in 0..6 {
        if counts[i] == 0 {
            continue;
        }
        let Some((ptr, apu)) = heap_alloc(counts[i] as usize * CONTEXT_BYTES[i], 256) else {
            arrays.iter().for_each(|&p| heap_free(p.cast()));
            return E_OUTOFMEMORY;
        };
        (arrays[i], addresses[i]) = (ptr.cast(), apu);
    }
    // SAFETY: as above.
    unsafe {
        std::ptr::addr_of_mut!((*contexts).arrays).write_unaligned(arrays);
        std::ptr::addr_of_mut!((*contexts).apu).write_unaligned(addresses);
    }
    *allocated = Some(arrays.map(|p| p as usize));
    eprintln!("D3D12-APU shape contexts counts={counts:?} arrays={arrays:?} apu={addresses:?}");
    S_OK
}

pub extern "system" fn AcpHalReleaseShapeContexts() -> HRESULT {
    let mut allocated = CONTEXTS.lock().unwrap_or_else(|error| error.into_inner());
    match allocated.take() {
        Some(arrays) => {
            arrays.iter().for_each(|&p| heap_free(p as *mut u8));
            S_OK
        }
        None => E_FAIL,
    }
}

/// Coprocessor message: kind, dropped count, time, then 16 bytes of data
/// (reference `audio.rs:733-747`).
#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct Message {
    kind: u32,
    dropped: u32,
    usec: u32,
    data: [u8; 16],
}

const REGISTER_MESSAGES: u32 = 2;
const UNREGISTER_MESSAGES: u32 = 3;
const COMMAND_COMPLETED: u32 = 0x10;

struct AcpState {
    connected: bool,
    /// Message kinds the title registered for.
    mask: u32,
    messages: VecDeque<Message>,
    /// Queue size given to `connect`.
    capacity: usize,
    dropped: u32,
}

/// The audio coprocessor object: its method table, then our state. The object
/// is real and control/message commands are acknowledged; XMA decoding and the
/// SHAPE units are not emulated (the reference does those; here they are a
/// separate slice) and a playback command only logs that it was acknowledged
/// without output.
#[repr(C)]
pub struct Acp {
    vtable: &'static AcpMethods,
    state: Mutex<AcpState>,
}

#[repr(C)]
struct AcpMethods {
    connect: extern "system" fn(*mut Acp, u32, u32) -> HRESULT,
    disconnect: extern "system" fn(*mut Acp) -> HRESULT,
    submit: extern "system" fn(*mut Acp, u32, u64, u32, *const c_void, u32) -> HRESULT,
    pop_message: extern "system" fn(*mut Acp, *mut Message) -> bool,
    message_count: extern "system" fn(*mut Acp) -> u32,
    release: extern "system" fn(*mut Acp),
}

static ACP_METHODS: AcpMethods = AcpMethods {
    connect: acp_connect,
    disconnect: acp_disconnect,
    submit: acp_submit,
    pop_message: acp_pop_message,
    message_count: acp_message_count,
    release: acp_release,
};

fn acp_state(this: *mut Acp) -> MutexGuard<'static, AcpState> {
    // SAFETY: the title calls methods on the object `AcpHalCreate` made, which
    // lives until `release`.
    unsafe {
        (*this)
            .state
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }
}

extern "system" fn acp_connect(this: *mut Acp, commands: u32, messages: u32) -> HRESULT {
    if commands == 0 {
        return E_INVALIDARG;
    }
    let mut state = acp_state(this);
    state.connected = true;
    state.capacity = messages as usize;
    eprintln!("D3D12-ACP connect commands={commands} messages={messages}");
    S_OK
}

extern "system" fn acp_disconnect(this: *mut Acp) -> HRESULT {
    let mut state = acp_state(this);
    if !state.connected {
        return E_FAIL;
    }
    state.connected = false;
    S_OK
}

extern "system" fn acp_submit(
    this: *mut Acp,
    command: u32,
    id: u64,
    frame: u32,
    data: *const c_void,
    notification: u32,
) -> HRESULT {
    let mut state = acp_state(this);
    let word = |at: usize| -> Option<u32> {
        // SAFETY: the command's data starts with these u32 fields.
        (!data.is_null()).then(|| unsafe { data.cast::<u32>().add(at).read_unaligned() })
    };
    match command {
        REGISTER_MESSAGES => state.mask |= word(0).unwrap_or(0),
        UNREGISTER_MESSAGES => state.mask &= !word(0).unwrap_or(0),
        _ => {}
    }
    if id != 0 && state.mask & COMMAND_COMPLETED != 0 {
        let mut done = [0u8; 16];
        done[..4].copy_from_slice(&command.to_le_bytes());
        done[4..12].copy_from_slice(&id.to_le_bytes());
        done[12..].copy_from_slice(&frame.to_le_bytes());
        if state.messages.len() < state.capacity {
            state.messages.push_back(Message {
                kind: COMMAND_COMPLETED,
                dropped: 0,
                usec: 0,
                data: done,
            });
        } else {
            state.dropped = state.dropped.saturating_add(1);
        }
    }
    let dropped = state.dropped;
    drop(state);
    if notification != 0
        && let Some(word) = heap_unmap(notification)
    {
        // SAFETY: a u32 in a heap block, which the title reads as volatile.
        unsafe { word.cast::<u32>().write_volatile(1) };
    }
    eprintln!(
        "D3D12-ACP submit command={command} id={id} frame={frame} dropped={dropped} (control acknowledged; XMA/playback is a separate slice)"
    );
    S_OK
}

extern "system" fn acp_pop_message(this: *mut Acp, out: *mut Message) -> bool {
    let mut state = acp_state(this);
    let Some(message) = state.messages.pop_front() else {
        return false;
    };
    if !out.is_null() {
        // SAFETY: the title passes room for one message.
        unsafe { out.write_unaligned(message) };
    }
    true
}

extern "system" fn acp_message_count(this: *mut Acp) -> u32 {
    acp_state(this).messages.len() as u32
}

extern "system" fn acp_release(this: *mut Acp) {
    // SAFETY: made by `AcpHalCreate` with `Box::into_raw`; released once.
    drop(unsafe { Box::from_raw(this) });
}

pub extern "system" fn AcpHalCreate(out: *mut *mut Acp) -> HRESULT {
    if out.is_null() {
        return E_INVALIDARG;
    }
    let acp = Box::new(Acp {
        vtable: &ACP_METHODS,
        state: Mutex::new(AcpState {
            connected: false,
            mask: 0,
            messages: VecDeque::new(),
            capacity: 0,
            dropped: 0,
        }),
    });
    // SAFETY: checked non-null.
    unsafe { out.write(Box::into_raw(acp)) };
    eprintln!("D3D12-ACP create object (control/messages only; XMA/playback is a separate slice)");
    S_OK
}

pub fn module() -> HleModule {
    HleModule {
        dlls: &["acphal.dll"],
        exports: vec![
            HleExport {
                name: "ApuCreateHeap",
                address: ApuCreateHeap as *const () as usize,
            },
            HleExport {
                name: "ApuAlloc",
                address: ApuAlloc as *const () as usize,
            },
            HleExport {
                name: "ApuFree",
                address: ApuFree as *const () as usize,
            },
            HleExport {
                name: "ApuMapApuAddress",
                address: ApuMapApuAddress as *const () as usize,
            },
            HleExport {
                name: "ApuMapVirtualAddress",
                address: ApuMapVirtualAddress as *const () as usize,
            },
            HleExport {
                name: "ApuIsVirtualAddressValid",
                address: ApuIsVirtualAddressValid as *const () as usize,
            },
            HleExport {
                name: "AcpHalAllocateShapeContexts",
                address: AcpHalAllocateShapeContexts as *const () as usize,
            },
            HleExport {
                name: "AcpHalReleaseShapeContexts",
                address: AcpHalReleaseShapeContexts as *const () as usize,
            },
            HleExport {
                name: "AcpHalCreate",
                address: AcpHalCreate as *const () as usize,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn setup() -> MutexGuard<'static, ()> {
        let guard = TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner());
        // A panicking test must not leave a live allocation in the global slot
        // for the next test to trip over.
        let _ = AcpHalReleaseShapeContexts();
        *lock() = Heap::default();
        guard
    }

    #[test]
    fn apu_create_heap_rejects_zero_and_succeeds_once() {
        let _guard = setup();
        assert_eq!(ApuCreateHeap(0, 0), E_INVALIDARG);
        assert_eq!(ApuCreateHeap(64 << 20, 0x22_6e00), S_OK);
        assert_eq!(ApuCreateHeap(64 << 20, 0x22_6e00), ALREADY_ALLOCATED);
    }

    #[test]
    fn apu_alloc_round_trips_host_and_device_addresses() {
        let _guard = setup();
        assert_eq!(ApuCreateHeap(64 << 20, 0x22_6e00), S_OK);
        let mut host: *mut c_void = std::ptr::null_mut();
        let mut apu = 0u32;
        assert_eq!(ApuAlloc(&mut host, &mut apu, 0x100, 128, 1), S_OK);
        assert!(!host.is_null());
        assert_ne!(apu, 0);
        assert_eq!(apu % 128, 0);
        assert_eq!(ApuMapApuAddress(apu), host);
        assert_eq!(ApuMapVirtualAddress(host), apu);
        assert!(ApuIsVirtualAddressValid(host, 128));
        assert!(!ApuIsVirtualAddressValid(std::ptr::null(), 128));
        ApuFree(host);
        assert!(ApuMapApuAddress(apu).is_null());
    }

    #[test]
    fn apu_alloc_rejects_bad_arguments() {
        let _guard = setup();
        assert_eq!(ApuCreateHeap(64 << 20, 0), S_OK);
        let mut host: *mut c_void = std::ptr::null_mut();
        let mut apu = 0u32;
        assert_eq!(
            ApuAlloc(std::ptr::null_mut(), &mut apu, 0x100, 128, 1),
            E_INVALIDARG
        );
        assert_eq!(ApuAlloc(&mut host, &mut apu, 0, 128, 1), E_INVALIDARG);
        assert_eq!(ApuAlloc(&mut host, &mut apu, 0x100, 6, 1), E_INVALIDARG);
        assert_eq!(ApuAlloc(&mut host, &mut apu, 0x100, 3, 1), E_INVALIDARG);
    }

    #[test]
    fn two_allocations_get_distinct_device_addresses() {
        let _guard = setup();
        assert_eq!(ApuCreateHeap(64 << 20, 0), S_OK);
        let (mut first, mut second) = (std::ptr::null_mut(), std::ptr::null_mut());
        let (mut first_apu, mut second_apu) = (0u32, 0u32);
        assert_eq!(
            ApuAlloc(&mut first, &mut first_apu, 0x1000, 0x1000, 1),
            S_OK
        );
        assert_eq!(
            ApuAlloc(&mut second, &mut second_apu, 0x1000, 0x1000, 1),
            S_OK
        );
        assert_ne!(first_apu, second_apu);
        ApuFree(first);
        ApuFree(second);
    }

    #[test]
    fn shape_contexts_allocate_from_the_apu_heap_and_release() {
        let _guard = setup();
        assert_eq!(ApuCreateHeap(64 << 20, 0), S_OK);
        let mut contexts = ShapeContexts {
            counts: [0, 0, 0, 0, 2, 0],
            arrays: [std::ptr::null_mut(); 6],
            apu: [0; 6],
        };
        assert_eq!(AcpHalAllocateShapeContexts(&mut contexts), S_OK);
        assert!(!contexts.arrays[4].is_null());
        assert_ne!(contexts.apu[4], 0);
        assert_eq!(ApuMapApuAddress(contexts.apu[4]), contexts.arrays[4]);
        assert_eq!(AcpHalAllocateShapeContexts(&mut contexts), E_FAIL);
        assert_eq!(AcpHalReleaseShapeContexts(), S_OK);
        assert!(ApuMapApuAddress(contexts.apu[4]).is_null());
    }

    #[test]
    fn shape_contexts_reject_null_and_keep_the_slot_free() {
        let _guard = setup();
        assert_eq!(
            AcpHalAllocateShapeContexts(std::ptr::null_mut()),
            E_INVALIDARG
        );
        // The rejected call must not consume the one global allocation slot.
        assert_eq!(ApuCreateHeap(64 << 20, 0), S_OK);
        let mut contexts = ShapeContexts {
            counts: [0, 0, 0, 0, 2, 0],
            arrays: [std::ptr::null_mut(); 6],
            apu: [0; 6],
        };
        assert_eq!(AcpHalAllocateShapeContexts(&mut contexts), S_OK);
        assert!(!contexts.arrays[4].is_null());
        assert_ne!(contexts.apu[4], 0);
        assert_eq!(ApuMapApuAddress(contexts.apu[4]), contexts.arrays[4]);
        assert_eq!(AcpHalReleaseShapeContexts(), S_OK);
        assert!(ApuMapApuAddress(contexts.apu[4]).is_null());
    }

    #[test]
    fn shape_contexts_release_without_allocation_fails() {
        let _guard = setup();
        assert_eq!(AcpHalReleaseShapeContexts(), E_FAIL);
    }

    #[test]
    fn acp_object_connects_and_completes_a_registered_command() {
        let _guard = setup();
        let mut object: *mut Acp = std::ptr::null_mut();
        assert_eq!(AcpHalCreate(std::ptr::null_mut()), E_INVALIDARG);
        assert_eq!(AcpHalCreate(&mut object), S_OK);
        assert!(!object.is_null());
        // SAFETY: the object was just made and is released below.
        let methods = unsafe { (*object).vtable };
        assert_eq!((methods.connect)(object, 16, 8), S_OK);
        assert_eq!((methods.connect)(object, 0, 8), E_INVALIDARG);
        let register = COMMAND_COMPLETED.to_le_bytes();
        assert_eq!(
            (methods.submit)(object, REGISTER_MESSAGES, 0, 0, register.as_ptr().cast(), 0),
            S_OK
        );
        assert_eq!(
            (methods.submit)(object, 0x40, 5, 7, std::ptr::null(), 0),
            S_OK
        );
        assert_eq!((methods.message_count)(object), 1);
        let mut message = Message {
            kind: 0,
            dropped: 0,
            usec: 0,
            data: [0; 16],
        };
        assert!((methods.pop_message)(object, &mut message));
        let kind = message.kind;
        assert_eq!(kind, COMMAND_COMPLETED);
        assert!(!(methods.pop_message)(object, &mut message));
        assert_eq!((methods.disconnect)(object), S_OK);
        (methods.release)(object);
    }
}
