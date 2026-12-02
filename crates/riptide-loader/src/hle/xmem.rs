//! `xmem.dll`: the console memory ABI over host memory.
//!
//! This is the first HLE export layer. The address space is `riptide_mem`'s
//! `AddressSpace` (ADR 0002): reservations, commits, physical-page allocation,
//! page-number encoding, mappings and refcounts live there. Windows provides the
//! bytes: a placeholder for a 64 KiB reservation, a pagefile-backed section per
//! physical-page allocation, and `MapViewOfFile3` to put section pages over the
//! title's placeholders.
//!
//! The translator's `xmem.rs` is the behavioural reference. Deliberately not
//! ported yet: the 3 GiB page cache, lazy/soft views and the write-watch
//! shortcuts. Those are performance and observation machinery, not the ABI; N2
//! owns the policy that replaces them.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use riptide_mem::{AddressSpace, MAX_ADDRESS, PAGE_SIZE, PageNumber};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::LibraryLoader::GetProcAddress;
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, GetProcessHeap, HEAP_ZERO_MEMORY, HeapAlloc, HeapFree,
    MEM_ADDRESS_REQUIREMENTS, MEM_COMMIT, MEM_EXTENDED_PARAMETER, MEM_RELEASE,
    MEM_REPLACE_PLACEHOLDER, MEM_RESERVE, MEM_RESERVE_PLACEHOLDER, MEMORY_BASIC_INFORMATION,
    MapViewOfFile3, PAGE_NOACCESS, PAGE_READWRITE, SEC_RESERVE, VirtualAlloc2, VirtualFree,
    VirtualQueryEx,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use super::{HleExport, HleModule};

const PAGES_2M: u32 = 0x2000_0000;
const PAGES_64K_BIT: u32 = 0x40_0000;
const PAGES_64K: u32 = PAGES_2M | PAGES_64K_BIT;
const HOST_PROTECTION: u32 = 0x1ff;
const GRAPHICS: u64 = 3;
const ADDRESS_32BIT: u64 = 4;
const MEM_WRITE_WATCH: u32 = 0x20_0000;
const PAGE: usize = PAGE_SIZE as usize;
#[cfg(test)]
const FRAMES: usize = PAGE >> 12;

static MAIN_BASE: AtomicUsize = AtomicUsize::new(0);
static SPACE: OnceLock<Mutex<AddressSpace>> = OnceLock::new();
static PHYSICAL: OnceLock<Mutex<Physical>> = OnceLock::new();
/// Base -> size of every reservation this layer made, so `XMemFree*` can
/// release the model without asking Windows first.
static RESERVATIONS: OnceLock<Mutex<HashMap<usize, usize>>> = OnceLock::new();

struct Section {
    handle: HANDLE,
}

// SAFETY: a section handle is a process-wide handle; use from any thread is fine.
unsafe impl Send for Section {}
// SAFETY: as above; Section has no interior mutability.
unsafe impl Sync for Section {}

impl Drop for Section {
    fn drop(&mut self) {
        // SAFETY: the handle came from `CreateFileMappingW` and is dropped once.
        unsafe { CloseHandle(self.handle) };
    }
}

struct Physical {
    /// Emitted page number (frame) -> the section page that backs it.
    pages: HashMap<usize, (Arc<Section>, usize)>,
}

fn physical() -> std::sync::MutexGuard<'static, Physical> {
    PHYSICAL
        .get_or_init(|| {
            Mutex::new(Physical {
                pages: HashMap::new(),
            })
        })
        .lock()
        .unwrap_or_else(|error| error.into_inner())
}

fn space() -> std::sync::MutexGuard<'static, AddressSpace> {
    SPACE
        .get_or_init(|| Mutex::new(AddressSpace::new()))
        .lock()
        .unwrap_or_else(|error| error.into_inner())
}

/// The state of the page containing `address`, for the resource policy. The
/// page table is the source of truth; callers only read it.
pub fn query_page(address: u64) -> riptide_mem::PageState {
    space().query(address)
}

fn reservations() -> std::sync::MutexGuard<'static, HashMap<usize, usize>> {
    RESERVATIONS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|error| error.into_inner())
}

/// The loader calls this once the main image is mapped, so `XMemAlloc` can
/// find the title's own `__XMemAllocationHooks__` export.
pub fn set_main_base(base: usize) {
    MAIN_BASE.store(base, Ordering::Release);
}

/// Records a reservation. Overlap is not an error here: the title may call
/// `XMemVirtualAlloc` again over a range it already reserved (a placeholder
/// replacement), and the model keeps the first reservation.
fn model_reserve(start: usize, size: usize) -> bool {
    let end = start.saturating_add(size);
    if end > MAX_ADDRESS as usize || size == 0 {
        return false;
    }
    let mut space = space();
    do_reserve(&mut space, start as u64..end as u64);
    drop(space);
    reservations().insert(start, size);
    true
}

fn do_reserve(space: &mut AddressSpace, range: std::ops::Range<u64>) {
    if let Err(error) = space.reserve(range.clone()) {
        // A second call over the same reservation is the normal placeholder
        // path. Anything else is a real model disagreement and gets logged.
        if !matches!(error, riptide_mem::MemError::OverlappingReservation { .. }) {
            tracing::error!(?error, ?range, "xmem: reserve rejected");
        }
    }
}

fn model_commit(start: usize, size: usize) {
    let end = start.saturating_add(size);
    if start >= end {
        return;
    }
    let mut space = space();
    if let Err(error) = space.commit(start as u64..end as u64) {
        // Already committed or already mapped is the expected repeat.
        if !matches!(
            error,
            riptide_mem::MemError::AlreadyCommitted(_) | riptide_mem::MemError::AlreadyMapped(_)
        ) {
            tracing::error!(?error, start, size, "xmem: commit rejected");
        }
    }
}

fn model_release(start: usize, size: usize) {
    let end = start.saturating_add(size);
    if start >= end {
        return;
    }
    let mut space = space();
    if let Err(error) = space.release(start as u64..end as u64) {
        tracing::error!(?error, start, size, "xmem: release rejected");
    }
    drop(space);
    reservations().remove(&start);
}

/// Mirrors a host mapping into the model. Any committed anonymous pages in the
/// target range are decommitted first: mapping physical pages replaces them.
fn model_map(address: usize, pages: &[PageNumber]) -> bool {
    if pages.is_empty() {
        return true;
    }
    let start = address as u64;
    let end = start.saturating_add(pages.len() as u64 * PAGE_SIZE);
    if end > MAX_ADDRESS {
        return false;
    }
    let mut space = space();
    do_reserve(&mut space, start..end);
    for page in (start..end).step_by(PAGE_SIZE as usize) {
        if matches!(space.query(page), riptide_mem::PageState::Committed { .. }) {
            let _ = space.decommit(page..page + PAGE_SIZE);
        }
    }
    match space.map(start, pages) {
        Ok(()) => true,
        Err(error) => {
            tracing::error!(?error, address, count = pages.len(), "xmem: map rejected");
            false
        }
    }
}

fn address_range(flags: u64) -> (usize, usize) {
    let bits = match (flags & ADDRESS_32BIT, flags >> 12 & 7) {
        (0, 0) => 40,
        (0, field) => 47 - field,
        _ => return (0, u32::MAX as usize),
    };
    (1 << 32, (1 << bits) - 1)
}

extern "system" fn xmem_virtual_alloc(
    base: *mut c_void,
    size: usize,
    kind: u32,
    flags: u64,
    protect: u32,
) -> *mut c_void {
    let (lowest, highest) = address_range(flags);
    let mut requirements = MEM_ADDRESS_REQUIREMENTS {
        LowestStartingAddress: lowest as *mut c_void,
        HighestEndingAddress: highest as *mut c_void,
        Alignment: if kind & (PAGES_2M | PAGES_64K_BIT) == PAGES_2M {
            2 << 20
        } else {
            0
        },
    };
    let asked = protect;
    let mut protect = match protect & HOST_PROTECTION {
        0 => PAGE_NOACCESS,
        protection => protection,
    };
    let placeholder = kind & PAGES_64K == PAGES_64K && kind & MEM_COMMIT == 0;
    if placeholder {
        if kind & MEM_REPLACE_PLACEHOLDER != 0 {
            return base;
        }
        protect = PAGE_NOACCESS;
    }
    let mut kind = kind & !(PAGES_2M | PAGES_64K_BIT);
    if placeholder {
        kind |= MEM_RESERVE | MEM_RESERVE_PLACEHOLDER;
    }
    let mut parameter = MEM_EXTENDED_PARAMETER::default();
    parameter.Anonymous1._bitfield =
        windows_sys::Win32::System::Memory::MemExtendedParameterAddressRequirements as u64;
    parameter.Anonymous2.Pointer = (&raw mut requirements).cast();
    let constrained = base.is_null();
    if constrained {
        kind |= MEM_RESERVE;
        if kind & MEM_RESERVE_PLACEHOLDER == 0 {
            kind |= MEM_WRITE_WATCH;
        }
    }
    // SAFETY: the title's own arguments, cleaned of console bits; the
    // parameter points at `requirements`, which outlives the call.
    let at = unsafe {
        VirtualAlloc2(
            GetCurrentProcess(),
            base,
            size,
            kind,
            protect,
            if constrained {
                &mut parameter
            } else {
                std::ptr::null_mut()
            },
            constrained as u32,
        )
    };
    if !at.is_null() {
        let start = at as usize;
        if model_reserve(start, size) && kind & MEM_COMMIT != 0 && !placeholder {
            model_commit(start, size);
        }
    }
    let _ = asked;
    at
}

extern "system" fn xmem_alloc_default(size: usize, attributes: u64) -> *mut c_void {
    if attributes & (1 << 33) != 0 {
        return xmem_virtual_alloc(
            std::ptr::null_mut(),
            size,
            MEM_RESERVE | MEM_COMMIT,
            GRAPHICS | ADDRESS_32BIT,
            PAGE_READWRITE,
        );
    }
    // SAFETY: our own process heap; a zero size is a request for a valid block.
    unsafe { HeapAlloc(GetProcessHeap(), HEAP_ZERO_MEMORY, size.max(1)) }
}

extern "system" fn xmem_free_default(address: *mut c_void, attributes: u64) {
    if address.is_null() {
        return;
    }
    if attributes & (1 << 33) != 0 {
        let size = reservations().remove(&(address as usize));
        if let Some(size) = size {
            model_release(address as usize, size);
        }
        // SAFETY: a whole reservation from `xmem_virtual_alloc`.
        unsafe { VirtualFree(address, 0, MEM_RELEASE) };
        return;
    }
    // SAFETY: the block came from `xmem_alloc_default`.
    unsafe { HeapFree(GetProcessHeap(), 0, address) };
}

fn hooks() -> Option<(*const usize, *const usize)> {
    let base = MAIN_BASE.load(Ordering::Acquire);
    if base == 0 {
        return None;
    }
    // SAFETY: the mapped image and a NUL-terminated name.
    let export = unsafe { GetProcAddress(base as _, c"__XMemAllocationHooks__".as_ptr().cast()) }?;
    // SAFETY: the export is two routine pointers.
    let hooks = export as *const usize;
    Some((hooks, hooks.wrapping_add(1)))
}

extern "system" fn xmem_alloc(size: usize, attributes: u64) -> *mut c_void {
    if let Some((alloc, _)) = hooks() {
        // SAFETY: the title's own routine of this type.
        let alloc: extern "system" fn(usize, u64) -> *mut c_void =
            unsafe { std::mem::transmute(*alloc) };
        return alloc(size, attributes);
    }
    xmem_alloc_default(size, attributes)
}

extern "system" fn xmem_free(address: *mut c_void, attributes: u64) {
    if let Some((_, free)) = hooks() {
        // SAFETY: the title's own routine of this type.
        let free: extern "system" fn(*mut c_void, u64) = unsafe { std::mem::transmute(*free) };
        free(address, attributes);
        return;
    }
    xmem_free_default(address, attributes);
}

extern "system" fn xmem_allocate_physical_pages(
    _flags: u64,
    count: *mut usize,
    pages: *mut usize,
) -> i32 {
    if count.is_null() || pages.is_null() {
        return 0;
    }
    // SAFETY: checked non-null.
    let n = unsafe { *count };
    let Some(size) = n.checked_mul(PAGE) else {
        return 0;
    };
    if size == 0 {
        return 0;
    }
    let numbers = match space().allocate_physical(n) {
        Ok(numbers) => numbers,
        Err(error) => {
            tracing::error!(?error, n, "xmem: physical allocation rejected");
            return 0;
        }
    };
    // SAFETY: plain section creation.
    let handle = unsafe {
        CreateFileMappingW(
            INVALID_HANDLE_VALUE,
            std::ptr::null(),
            PAGE_READWRITE | SEC_RESERVE,
            (size as u64 >> 32) as u32,
            size as u32,
            std::ptr::null(),
        )
    };
    if handle.is_null() {
        // SAFETY: checked non-null.
        unsafe { count.write(0) };
        return 0;
    }
    let section = Arc::new(Section { handle });
    let mut map = physical();
    for (index, number) in numbers.iter().enumerate() {
        map.pages
            .insert(number.frame() as usize, (section.clone(), index));
    }
    drop(map);
    for (index, number) in numbers.iter().enumerate() {
        // SAFETY: the title passes room for `n` page numbers.
        unsafe { pages.add(index).write(number.frame() as usize) };
    }
    1
}

extern "system" fn xmem_free_physical_pages(n: usize, pages: *const usize) -> i32 {
    if pages.is_null() {
        return 0;
    }
    // SAFETY: the title passes `n` page numbers.
    let frames = unsafe { std::slice::from_raw_parts(pages, n) };
    let numbers: Vec<PageNumber> = frames
        .iter()
        .filter_map(|frame| PageNumber::from_frame(*frame as u64).ok())
        .collect();
    let mut map = physical();
    for frame in frames {
        map.pages.remove(frame);
    }
    drop(map);
    match space().free_physical(&numbers) {
        Ok(()) => 1,
        Err(error) => {
            tracing::error!(?error, n, "xmem: physical free rejected");
            0
        }
    }
}

fn map_pages(address: *mut c_void, n: usize, pages: *const usize) -> *mut c_void {
    if pages.is_null() {
        return address;
    }
    // SAFETY: the title passes `n` page numbers.
    let frames = unsafe { std::slice::from_raw_parts(pages, n) };
    let numbers: Vec<PageNumber> = frames
        .iter()
        .filter_map(|frame| PageNumber::from_frame(*frame as u64).ok())
        .collect();
    if numbers.len() != n {
        return std::ptr::null_mut();
    }
    let map = physical();
    let mut index = 0;
    while index < n {
        let Some((section, first)) = map.pages.get(&frames[index]).cloned() else {
            return std::ptr::null_mut();
        };
        let mut run = 1;
        while index + run < n {
            let Some((next_section, next_index)) = map.pages.get(&frames[index + run]) else {
                break;
            };
            if !Arc::ptr_eq(&section, next_section) || *next_index != first + run {
                break;
            }
            run += 1;
        }
        let at = (address as usize + index * PAGE) as *mut c_void;
        // SAFETY: the title address and a section we own.
        let view = unsafe {
            MapViewOfFile3(
                section.handle,
                GetCurrentProcess(),
                at as *const c_void,
                (first * PAGE) as u64,
                run * PAGE,
                MEM_REPLACE_PLACEHOLDER,
                PAGE_READWRITE,
                std::ptr::null_mut(),
                0,
            )
        };
        if view.Value.is_null() || view.Value != at {
            return std::ptr::null_mut();
        }
        index += run;
    }
    drop(map);
    if !model_map(address as usize, &numbers) {
        return std::ptr::null_mut();
    }
    super::resource_watch::on_mapped(address as usize as u64, (n * PAGE) as u64);
    address
}

/// Commit the title's placement range for a descriptor heap. The console
/// backs a placed heap with graphics memory; on the host the reservation must
/// be committed before the title's first descriptor write. Try a plain commit
/// first, then a pagefile-backed section over a placeholder.
pub fn commit_range(address: u64, size: u64) -> bool {
    use windows_sys::Win32::System::Memory::{
        CreateFileMappingW, MEM_REPLACE_PLACEHOLDER, MapViewOfFile3,
    };
    fn host_mbi(address: usize) -> Option<(usize, usize, u32, u32)> {
        let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: a valid out structure and its size.
        let read = unsafe {
            VirtualQueryEx(
                GetCurrentProcess(),
                address as *const c_void,
                &mut info,
                std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        (read != 0).then_some((
            info.BaseAddress as usize,
            info.RegionSize,
            info.State,
            info.Protect,
        ))
    }
    let start = address as usize;
    let size = (size as usize).div_ceil(PAGE) * PAGE;
    if start == 0 || size == 0 || start >= MAX_ADDRESS as usize {
        return false;
    }
    // The placement is a run of console placeholders (the host reports them as
    // MEM_RESERVE regions). A section view must replace each placeholder at its
    // own size; a single view over the whole range is rejected.
    let section = unsafe {
        CreateFileMappingW(
            INVALID_HANDLE_VALUE,
            std::ptr::null(),
            PAGE_READWRITE,
            (size >> 32) as u32,
            size as u32,
            std::ptr::null(),
        )
    };
    if section.is_null() {
        eprintln!(
            "D3D12-DESC placement section failed address={start:#x} size={size} error={:?}",
            std::io::Error::last_os_error().raw_os_error()
        );
        return false;
    }
    let mut at = start;
    let mut mapped = 0usize;
    // The console placeholders are 64 KiB pages; each view must replace one
    // placeholder at that size. A larger view is rejected with
    // ERROR_INVALID_ADDRESS.
    while at < start + size {
        let Some((_base, _region, state, _protect)) = host_mbi(at) else {
            break;
        };
        if state == 0x1000 {
            mapped += PAGE;
        } else if state == 0x2000 {
            // SAFETY: the section and the title's 64 KiB placeholder.
            let view = unsafe {
                MapViewOfFile3(
                    section,
                    GetCurrentProcess(),
                    at as *const c_void,
                    (at - start) as u64,
                    PAGE,
                    MEM_REPLACE_PLACEHOLDER,
                    PAGE_READWRITE,
                    std::ptr::null_mut(),
                    0,
                )
            };
            if view.Value.is_null() {
                eprintln!(
                    "D3D12-DESC placement view failed address={at:#x} size={PAGE:#x} offset={:#x} error={:?}",
                    at - start,
                    std::io::Error::last_os_error().raw_os_error()
                );
                break;
            }
            mapped += PAGE;
        }
        at += PAGE;
    }
    unsafe { CloseHandle(section) };
    if mapped < size {
        eprintln!("D3D12-DESC placement incomplete address={start:#x} size={size} mapped={mapped}");
        return false;
    }
    model_commit(start, size);
    true
}

extern "system" fn xmem_map_physical_pages(
    address: *mut c_void,
    n: usize,
    pages: *const usize,
) -> *mut c_void {
    map_pages(address, n, pages)
}

extern "system" fn xmem_map_physical_pages_scatter(
    addresses: *const *mut c_void,
    n: usize,
    pages: *const usize,
) -> i32 {
    if addresses.is_null() {
        return 0;
    }
    for index in 0..n {
        // SAFETY: the title passes `n` addresses and, unless null, `n` pages.
        let (address, page) = unsafe {
            (
                *addresses.add(index),
                if pages.is_null() {
                    std::ptr::null()
                } else {
                    pages.add(index)
                },
            )
        };
        if map_pages(address, 1, page).is_null() {
            return 0;
        }
    }
    1
}

#[repr(C)]
pub struct BasicInformation {
    host: MEMORY_BASIC_INFORMATION,
    flags: u64,
    tag_code: u32,
    tag: [u8; 4],
}

extern "system" fn xmem_virtual_query(
    process: HANDLE,
    address: *const c_void,
    out: *mut BasicInformation,
) -> i32 {
    if out.is_null() {
        return 0;
    }
    let size = std::mem::size_of::<MEMORY_BASIC_INFORMATION>();
    // SAFETY: the title passes room for the whole structure.
    unsafe {
        if VirtualQueryEx(process, address, out.cast(), size) == 0 {
            return 0;
        }
        let info = &mut *out;
        info.flags = if info.host.State == MEM_COMMIT {
            GRAPHICS
        } else {
            0
        };
        info.tag_code = 0;
        info.tag = [0; 4];
    }
    1
}

#[repr(C)]
#[derive(Default)]
pub struct WorkingSet {
    title_limit: usize,
    title_used: usize,
    tools_limit: usize,
    tools_used: usize,
    stack_used: u32,
    physical_pages: u32,
    gpu_optimal_limit: usize,
    gpu_optimal_used: usize,
    tools_gpu_optimal_limit: usize,
    tools_gpu_optimal_used: usize,
    kernel_pool_used: u32,
    kernel_pool_limit: u32,
}

extern "system" fn xmem_get_working_set_statistics(_which: u32, out: *mut WorkingSet) -> i32 {
    if out.is_null() {
        return 0;
    }
    // Provisional: the title budgets from these numbers. Real process counters
    // and the N1 low-memory profile replace them before any performance claim.
    let stats = WorkingSet {
        title_limit: (10usize << 30) + (3usize << 29),
        gpu_optimal_limit: 10usize << 30,
        ..WorkingSet::default()
    };
    // SAFETY: checked non-null; the title passes room for the structure.
    unsafe { out.write(stats) };
    1
}

extern "system" fn xmem_transfer_memory(kind: u32, size: usize) -> i32 {
    // 0 is title-to-system. No tools memory is available, so only a zero-size
    // request succeeds; the translator's budget accounting arrives with N1.
    if kind != 0 || size != 0 {
        return 0;
    }
    1
}

extern "system" fn xmem_is_tools_mem_available() -> i32 {
    0
}

extern "system" fn xmem_virtual_alloc_export(
    base: *mut c_void,
    size: usize,
    kind: u32,
    flags: u64,
    protect: u32,
) -> *mut c_void {
    xmem_virtual_alloc(base, size, kind, flags, protect)
}

pub fn module() -> HleModule {
    HleModule {
        dlls: &["xmem.dll"],
        exports: vec![
            HleExport {
                name: "XMemAlloc",
                address: xmem_alloc as *const () as usize,
            },
            HleExport {
                name: "XMemFree",
                address: xmem_free as *const () as usize,
            },
            HleExport {
                name: "XMemAllocDefault",
                address: xmem_alloc_default as *const () as usize,
            },
            HleExport {
                name: "XMemFreeDefault",
                address: xmem_free_default as *const () as usize,
            },
            HleExport {
                name: "XMemIsToolsMemAvailable",
                address: xmem_is_tools_mem_available as *const () as usize,
            },
            HleExport {
                name: "XMemAllocatePhysicalPages",
                address: xmem_allocate_physical_pages as *const () as usize,
            },
            HleExport {
                name: "XMemFreePhysicalPages",
                address: xmem_free_physical_pages as *const () as usize,
            },
            HleExport {
                name: "XMemMapPhysicalPages",
                address: xmem_map_physical_pages as *const () as usize,
            },
            HleExport {
                name: "XMemMapPhysicalPagesScatter",
                address: xmem_map_physical_pages_scatter as *const () as usize,
            },
            HleExport {
                name: "XMemVirtualAlloc",
                address: xmem_virtual_alloc_export as *const () as usize,
            },
            HleExport {
                name: "XMemVirtualQuery",
                address: xmem_virtual_query as *const () as usize,
            },
            HleExport {
                name: "XMemGetWorkingSetStatistics",
                address: xmem_get_working_set_statistics as *const () as usize,
            },
            HleExport {
                name: "XMemTransferMemory",
                address: xmem_transfer_memory as *const () as usize,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_range_is_40_bits() {
        assert_eq!(address_range(0), (1 << 32, (1 << 40) - 1));
    }

    #[test]
    fn the_address_32bit_flag_caps_at_four_gibibytes() {
        assert_eq!(address_range(ADDRESS_32BIT), (0, u32::MAX as usize));
    }

    #[test]
    fn a_page_number_is_sixteen_frames() {
        let page = PageNumber::from_index(1).unwrap();
        assert_eq!(page.frame(), 16);
        assert_eq!(FRAMES, 16);
    }

    #[test]
    fn the_export_layer_covers_the_thirteen_xmem_names() {
        let module = module();
        assert_eq!(module.exports.len(), 13);
        for export in &module.exports {
            assert!(
                crate::bind::claim(export.name).is_some(),
                "{} has no claim",
                export.name
            );
        }
    }

    #[test]
    fn statistics_have_the_console_layout() {
        assert_eq!(std::mem::size_of::<WorkingSet>(), 0x50);
        assert_eq!(std::mem::size_of::<BasicInformation>(), 0x40);
        assert_eq!(std::mem::offset_of!(WorkingSet, gpu_optimal_limit), 0x28);
    }

    #[test]
    fn only_a_zero_size_title_to_system_transfer_succeeds() {
        assert_eq!(xmem_transfer_memory(0, 0), 1);
        assert_eq!(xmem_transfer_memory(2, 0), 0);
        assert_eq!(xmem_transfer_memory(0, 4096), 0);
    }
}
