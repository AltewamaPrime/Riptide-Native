#![cfg(windows)]

use riptide_render::barrier::ResourceStates as State;
use riptide_render::present_stats::PresentStats;
use riptide_render::{Swapchain, SwapchainDesc};
use std::ffi::c_void;
use std::mem::transmute_copy;
use std::ptr::{null, null_mut};
use std::time::Instant;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, RECT, S_OK, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, IsWindowVisible, WS_OVERLAPPEDWINDOW,
};
use windows_sys::core::{GUID, HRESULT, w};

const IID_DEVICE: GUID = GUID::from_u128(0x189819f1_1db6_4b57_be54_1821339b85f7);
const IID_QUEUE: GUID = GUID::from_u128(0x0ec870a6_5d7e_4c22_8cfc_5baae07616ed);
const IID_ALLOCATOR: GUID = GUID::from_u128(0x6102dee4_af59_4b09_b999_b44d73f09b24);
const IID_LIST: GUID = GUID::from_u128(0x5b160d0f_ac1b_4185_8ba8_b3ae42a5a455);
const IID_FENCE: GUID = GUID::from_u128(0x0a753dcf_c4d8_4b91_adf6_be5a60d95a76);
const IID_DESCRIPTOR_HEAP: GUID = GUID::from_u128(0x8efb471d_616c_4f49_90f7_127bb763fa51);
const IID_RESOURCE: GUID = GUID::from_u128(0x696442be_a72e_4059_bc79_5b5c98040fad);
const D3D_FEATURE_LEVEL_12_0: u32 = 0xc000;
const DIRECT: u32 = 0; // D3D12_COMMAND_LIST_TYPE_DIRECT
const PRESENT: State = State::COMMON; // D3D12_RESOURCE_STATE_PRESENT is also zero.
const RGBA8: u32 = 28; // DXGI_FORMAT_R8G8B8A8_UNORM
const OCCLUDED: HRESULT = 0x087a_0001;
const WIDTH: u32 = 3840;
const HEIGHT: u32 = 2160;
const BUFFERS: u32 = 2;
const FRAMES: u64 = 10;
const ROW_BYTES: u32 = WIDTH * 4;
const ROW_PITCH: u32 = ROW_BYTES.next_multiple_of(256); // D3D12_TEXTURE_DATA_PITCH_ALIGNMENT
const BUFFER_BYTES: usize = ROW_PITCH as usize * HEIGHT as usize;

type Ptr = *mut c_void;
type Out = *mut Ptr;
type Status = unsafe extern "system" fn(Ptr) -> HRESULT;

// Test-local subset of d3d12.h; windows-sys does not expose these interfaces.
#[link(name = "d3d12")]
unsafe extern "system" {
    fn D3D12CreateDevice(adapter: Ptr, level: u32, iid: *const GUID, out: Out) -> HRESULT;
}

#[repr(C)]
struct QueueDesc {
    kind: u32,
    priority: i32,
    flags: u32,
    node_mask: u32,
}

#[repr(C)]
struct DescriptorHeapDesc {
    kind: u32,
    count: u32,
    flags: u32,
    node_mask: u32,
}

#[repr(transparent)]
#[derive(Clone, Copy)]
struct CpuDescriptor(usize);

#[repr(C)]
struct HeapProperties {
    kind: u32,
    cpu_page_property: u32,
    memory_pool_preference: u32,
    creation_node_mask: u32,
    visible_node_mask: u32,
}

#[repr(C)]
struct ResourceDesc {
    dimension: u32,
    alignment: u64,
    width: u64,
    height: u32,
    depth_or_array_size: u16,
    mip_levels: u16,
    format: u32,
    sample_count: u32,
    sample_quality: u32,
    layout: u32,
    flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PlacedFootprint {
    offset: u64,
    format: u32,
    width: u32,
    height: u32,
    depth: u32,
    row_pitch: u32,
}

#[repr(C)]
union CopyLocationData {
    footprint: PlacedFootprint,
    subresource: u32,
}

#[repr(C)]
struct CopyLocation {
    resource: Ptr,
    kind: u32,
    data: CopyLocationData,
}

#[repr(C)]
struct Transition {
    // D3D12_RESOURCE_BARRIER with its largest union arm, Transition.
    kind: u32,
    flags: u32,
    resource: Ptr,
    subresource: u32,
    before: u32,
    after: u32,
}

#[repr(C)]
struct Range {
    begin: usize,
    end: usize,
}

struct Com(Ptr);

impl Com {
    fn receive(create: impl FnOnce(Out) -> HRESULT) -> Result<Self, HRESULT> {
        let mut ptr = null_mut();
        let hr = create(&mut ptr);
        if hr < 0 {
            Err(hr)
        } else {
            assert!(
                !ptr.is_null(),
                "successful call returned a null COM pointer"
            );
            Ok(Self(ptr))
        }
    }

    fn create(operation: &str, create: impl FnOnce(Out) -> HRESULT) -> Self {
        must(Self::receive(create), operation)
    }

    /// The slot and signature must match this object's interface.
    unsafe fn method<F: Copy>(&self, slot: usize) -> F {
        // SAFETY: the pointer is live; the caller supplies the slot and signature.
        unsafe { transmute_copy(&(*self.0.cast::<*const Ptr>()).add(slot).read()) }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: this owns one reference and slot 2 is IUnknown::Release.
        unsafe { self.method::<unsafe extern "system" fn(Ptr) -> u32>(2)(self.0) };
    }
}

struct Window(HWND);

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: the test owns the window and runs on its creating thread.
        unsafe { DestroyWindow(self.0) };
    }
}

struct FenceEvent(HANDLE);

impl Drop for FenceEvent {
    fn drop(&mut self) {
        // SAFETY: the test owns the event handle.
        unsafe { CloseHandle(self.0) };
    }
}

fn must<T>(result: Result<T, HRESULT>, operation: &str) -> T {
    result.unwrap_or_else(|hr| panic!("{operation} failed: HRESULT {hr:#010x}"))
}

fn check(hr: HRESULT, operation: &str) {
    assert!(hr >= 0, "{operation} failed: HRESULT {hr:#010x}");
}

struct Commands {
    list: Com,
    allocator: Com,
    queue: Com,
    fence: Com,
    event: FenceEvent,
}

impl Commands {
    fn new(device: &Com) -> Self {
        type CreateQueue =
            unsafe extern "system" fn(Ptr, *const QueueDesc, *const GUID, Out) -> HRESULT;
        type CreateAllocator = unsafe extern "system" fn(Ptr, u32, *const GUID, Out) -> HRESULT;
        type CreateList =
            unsafe extern "system" fn(Ptr, u32, u32, Ptr, Ptr, *const GUID, Out) -> HRESULT;
        type CreateFence = unsafe extern "system" fn(Ptr, u64, u32, *const GUID, Out) -> HRESULT;
        let desc = QueueDesc {
            kind: DIRECT,
            priority: 0,
            flags: 0,
            node_mask: 0,
        };
        // SAFETY: the event starts nonsignaled and uses default security.
        let event = unsafe { CreateEventW(null(), 0, 0, null()) };
        assert!(
            !event.is_null(),
            "CreateEventW: {}",
            std::io::Error::last_os_error()
        );
        let event = FenceEvent(event);
        // SAFETY: device is an ID3D12Device, and the list and allocator are both direct.
        unsafe {
            let queue = Com::create("CreateCommandQueue", |out| {
                device.method::<CreateQueue>(8)(device.0, &desc, &IID_QUEUE, out)
            });
            let allocator = Com::create("CreateCommandAllocator", |out| {
                device.method::<CreateAllocator>(9)(device.0, DIRECT, &IID_ALLOCATOR, out)
            });
            let list = Com::create("CreateCommandList", |out| {
                device.method::<CreateList>(12)(
                    device.0,
                    0,
                    DIRECT,
                    allocator.0,
                    null_mut(),
                    &IID_LIST,
                    out,
                )
            });
            let fence = Com::create("CreateFence", |out| {
                device.method::<CreateFence>(36)(device.0, 0, 0, &IID_FENCE, out)
            });
            Self {
                queue,
                allocator,
                list,
                fence,
                event,
            }
        }
    }

    fn reset(&self) {
        type ResetList = unsafe extern "system" fn(Ptr, Ptr, Ptr) -> HRESULT;
        // SAFETY: the prior submission has passed its fence and the list is closed.
        unsafe {
            check(
                self.allocator.method::<Status>(8)(self.allocator.0),
                "allocator Reset",
            );
            check(
                self.list.method::<ResetList>(10)(self.list.0, self.allocator.0, null_mut()),
                "list Reset",
            );
        }
    }

    fn submit(&self) {
        type Execute = unsafe extern "system" fn(Ptr, u32, *const Ptr);
        // SAFETY: the list is open for Close and is closed before execution.
        // Its allocator and resources stay live through the fence.
        unsafe {
            check(self.list.method::<Status>(9)(self.list.0), "list Close");
            self.queue.method::<Execute>(10)(self.queue.0, 1, &self.list.0);
        }
    }

    fn wait(&self, value: u64) {
        type Signal = unsafe extern "system" fn(Ptr, Ptr, u64) -> HRESULT;
        type SetEvent = unsafe extern "system" fn(Ptr, u64, HANDLE) -> HRESULT;
        type Completed = unsafe extern "system" fn(Ptr) -> u64;
        // SAFETY: queue, fence and event are live. The fence value increases each wait.
        unsafe {
            check(
                self.queue.method::<Signal>(14)(self.queue.0, self.fence.0, value),
                "queue Signal",
            );
            check(
                self.fence.method::<SetEvent>(9)(self.fence.0, value, self.event.0),
                "SetEventOnCompletion",
            );
            assert_eq!(WaitForSingleObject(self.event.0, 10_000), WAIT_OBJECT_0);
            assert_eq!(self.fence.method::<Completed>(8)(self.fence.0), value); // MAX means removal.
        }
    }
}

fn render_target_heap(device: &Com) -> (Com, CpuDescriptor) {
    type CreateHeap =
        unsafe extern "system" fn(Ptr, *const DescriptorHeapDesc, *const GUID, Out) -> HRESULT;
    type GetCpuHandle = unsafe extern "system" fn(Ptr, *mut CpuDescriptor) -> *mut CpuDescriptor;
    let desc = DescriptorHeapDesc {
        kind: 2, // D3D12_DESCRIPTOR_HEAP_TYPE_RTV
        count: 1,
        flags: 0,
        node_mask: 0,
    };
    // SAFETY: the device is ID3D12Device. The native COM struct return for
    // GetCPUDescriptorHandleForHeapStart uses caller-provided storage.
    unsafe {
        let heap = Com::create("CreateDescriptorHeap", |out| {
            device.method::<CreateHeap>(14)(device.0, &desc, &IID_DESCRIPTOR_HEAP, out)
        });
        let mut handle = CpuDescriptor(0);
        heap.method::<GetCpuHandle>(9)(heap.0, &mut handle);
        assert_ne!(handle.0, 0);
        (heap, handle)
    }
}

fn readback_buffer(device: &Com) -> Com {
    type CreateResource = unsafe extern "system" fn(
        Ptr,
        *const HeapProperties,
        u32,
        *const ResourceDesc,
        u32,
        Ptr,
        *const GUID,
        Out,
    ) -> HRESULT;
    let heap = HeapProperties {
        kind: 3, // D3D12_HEAP_TYPE_READBACK
        cpu_page_property: 0,
        memory_pool_preference: 0,
        creation_node_mask: 1,
        visible_node_mask: 1,
    };
    let desc = ResourceDesc {
        dimension: 1, // D3D12_RESOURCE_DIMENSION_BUFFER
        alignment: 0,
        width: BUFFER_BYTES as u64,
        height: 1,
        depth_or_array_size: 1,
        mip_levels: 1,
        format: 0,
        sample_count: 1,
        sample_quality: 0,
        layout: 1, // D3D12_TEXTURE_LAYOUT_ROW_MAJOR
        flags: 0,
    };
    // SAFETY: the device is ID3D12Device; the buffer starts in COPY_DEST as required.
    Com::create("CreateCommittedResource(readback)", |out| unsafe {
        device.method::<CreateResource>(27)(
            device.0,
            &heap,
            0,
            &desc,
            State::COPY_DEST.bits(),
            null_mut(),
            &IID_RESOURCE,
            out,
        )
    })
}

fn transition(list: &Com, resource: Ptr, before: State, after: State) {
    type Barriers = unsafe extern "system" fn(Ptr, u32, *const Transition);
    let barrier = Transition {
        kind: 0, // D3D12_RESOURCE_BARRIER_TYPE_TRANSITION
        flags: 0,
        resource,
        subresource: 0,
        before: before.bits(),
        after: after.bits(),
    };
    // SAFETY: the list is open and the caller's back buffer is live.
    unsafe { list.method::<Barriers>(26)(list.0, 1, &barrier) };
}

fn clear(device: &Com, list: &Com, buffer: Ptr, rtv: CpuDescriptor, rgba: [f32; 4]) {
    type CreateRtv = unsafe extern "system" fn(Ptr, Ptr, *const c_void, CpuDescriptor);
    type ClearRtv = unsafe extern "system" fn(Ptr, CpuDescriptor, *const f32, u32, *const RECT);
    // SAFETY: buffer is live, in RENDER_TARGET state, and the RTV heap remains
    // live. Null selects the default RTV; zero rectangles clears the whole view.
    unsafe {
        device.method::<CreateRtv>(20)(device.0, buffer, null(), rtv);
        list.method::<ClearRtv>(48)(list.0, rtv, rgba.as_ptr(), 0, null());
    }
}

fn copy_back_buffer(list: &Com, buffer: Ptr, readback: &Com) {
    type CopyTexture = unsafe extern "system" fn(
        Ptr,
        *const CopyLocation,
        u32,
        u32,
        u32,
        *const CopyLocation,
        *const c_void,
    );
    let src = CopyLocation {
        resource: buffer,
        kind: 0, // D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX
        data: CopyLocationData { subresource: 0 },
    };
    let dest = CopyLocation {
        resource: readback.0,
        kind: 1, // D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT
        data: CopyLocationData {
            footprint: PlacedFootprint {
                offset: 0,
                format: RGBA8,
                width: WIDTH,
                height: HEIGHT,
                depth: 1,
                row_pitch: ROW_PITCH,
            },
        },
    };
    // SAFETY: the live resources are in COPY_SOURCE and COPY_DEST. The
    // footprint covers the whole subresource and fits in the readback buffer.
    unsafe { list.method::<CopyTexture>(16)(list.0, &dest, 0, 0, 0, &src, null()) };
}

fn check_readback(readback: &Com, expected: [u8; 4]) {
    type Map = unsafe extern "system" fn(Ptr, u32, *const Range, Out) -> HRESULT;
    type Unmap = unsafe extern "system" fn(Ptr, u32, *const Range);
    let range = Range {
        begin: 0,
        end: BUFFER_BYTES,
    };
    let mut ptr = null_mut();
    // SAFETY: the completed copy initialized the pixel rows in this live CPU-visible resource.
    let mismatch = unsafe {
        check(
            readback.method::<Map>(8)(readback.0, 0, &range, &mut ptr),
            "readback Map",
        );
        assert!(!ptr.is_null());
        let mismatch = (0..HEIGHT as usize).find_map(|y| {
            let row = std::slice::from_raw_parts(
                ptr.cast::<u8>().add(y * ROW_PITCH as usize),
                ROW_BYTES as usize,
            );
            row.as_chunks::<4>()
                .0
                .iter()
                .enumerate()
                .find_map(|(x, &pixel)| (pixel != expected).then_some((x, y, pixel)))
        });
        readback.method::<Unmap>(9)(readback.0, 0, &Range { begin: 0, end: 0 });
        mismatch
    };
    assert_eq!(
        mismatch, None,
        "first differing (x, y, RGBA); expected {expected:?}"
    );
}

#[test]
#[ignore = "requires a real D3D12 GPU"]
fn gpu_clear_present_and_read_back() {
    // SAFETY: null selects the default adapter; the IID and output match ID3D12Device.
    let device = match Com::receive(|out| unsafe {
        D3D12CreateDevice(null_mut(), D3D_FEATURE_LEVEL_12_0, &IID_DEVICE, out)
    }) {
        Ok(device) => device,
        Err(hr) => {
            println!("skip gpu_clear_present_and_read_back: no D3D12 device (HRESULT {hr:#010x})");
            return;
        }
    };
    // SAFETY: STATIC is a system class. Without WS_VISIBLE this is a hidden top-level window.
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            w!("STATIC"),
            w!("Riptide present test"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            256,
            256,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        )
    };
    assert!(
        !hwnd.is_null(),
        "CreateWindowExW: {}",
        std::io::Error::last_os_error()
    );
    let window = Window(hwnd);
    // SAFETY: the window handle is live.
    assert_eq!(unsafe { IsWindowVisible(window.0) }, 0);
    let commands = Commands::new(&device);
    let (_heap, rtv) = render_target_heap(&device);
    let readback = readback_buffer(&device);
    // SAFETY: the window, device, and its direct queue outlive the swapchain.
    let mut swapchain = must(
        unsafe {
            Swapchain::new(
                window.0,
                device.0,
                commands.queue.0,
                SwapchainDesc {
                    width: WIDTH,
                    height: HEIGHT,
                    format: RGBA8,
                    buffer_count: BUFFERS,
                },
            )
        },
        "CreateSwapChainForHwnd",
    );
    println!("hidden HWND swapchain: {WIDTH}x{HEIGHT}, DXGI_FORMAT {RGBA8}, buffers={BUFFERS}");

    let start = Instant::now();
    let mut stats = PresentStats::default();
    let mut indices = Vec::new();
    let mut occluded = 0;
    let mut checked = false;
    for frame in 1..=FRAMES {
        if frame > 1 {
            commands.reset();
        }
        let index = swapchain.current_back_buffer_index();
        assert!(index < BUFFERS);
        indices.push(index);
        let buffer = must(swapchain.back_buffer(index), "GetBuffer").as_raw();
        let (color, expected) = if index == 0 {
            ([1.0, 0.0, 0.0, 1.0], [255, 0, 0, 255])
        } else {
            ([0.0, 1.0, 0.0, 1.0], [0, 255, 0, 255])
        };
        transition(&commands.list, buffer, PRESENT, State::RENDER_TARGET);
        clear(&device, &commands.list, buffer, rtv, color);
        transition(&commands.list, buffer, State::RENDER_TARGET, PRESENT);
        commands.submit();
        commands.wait(2 * frame - 1);

        let result = swapchain
            .present(1, 0)
            .unwrap_or_else(|err| panic!("present {frame}, buffer {index}: {err}"));
        println!(
            "present {frame}: buffer={index} status={:#010x}, queue fence passed",
            result.status
        );
        match result.status {
            S_OK => {
                let sample = result.frame.expect("missing accepted present sample");
                assert_eq!(sample.origin_token, stats.timestamps_ns().len() as u64 + 1);
                assert_eq!(sample.sync_interval, 1);
                stats
                    .record(
                        sample
                            .submitted_at
                            .duration_since(start)
                            .as_nanos()
                            .try_into()
                            .unwrap(),
                    )
                    .unwrap();
            }
            OCCLUDED => {
                assert_eq!(result.frame, None);
                occluded += 1;
            }
            status => panic!("unexpected present status: {status:#010x}"),
        }
        if !checked && (result.status == S_OK || frame == FRAMES) {
            // Copy the buffer submitted above, not the new current buffer.
            commands.reset();
            transition(&commands.list, buffer, PRESENT, State::COPY_SOURCE);
            copy_back_buffer(&commands.list, buffer, &readback);
            transition(&commands.list, buffer, State::COPY_SOURCE, PRESENT);
            commands.submit();
            commands.wait(2 * frame);
            check_readback(&readback, expected);
            println!(
                "post-Present readback: present {frame}, buffer={index}, status={:#010x}, exact RGBA={expected:?}",
                result.status
            );
            checked = true;
        }
    }
    commands.wait(2 * FRAMES + 1); // Drain queue work associated with the last Present.
    let accepted = stats.timestamps_ns().len();
    assert_eq!(accepted + occluded, FRAMES as usize);
    assert_eq!(stats.intervals_ns().len(), accepted.saturating_sub(1));
    println!(
        "presents={FRAMES} accepted={accepted} occluded={occluded} back-buffer indices={indices:?}"
    );
    match stats.summary() {
        Ok(summary) => println!("{summary}"),
        Err(err) => println!("present_stats intervals=0: {err}"),
    }
}

#[repr(C)]
struct RtvDesc {
    format: u32,
    view_dimension: u32,
    mip_slice: u32,
    plane_slice: u32,
    first_array_slice: u32,
    array_size: u32,
    pad: [u32; 2],
}

fn create_committed_rt(
    device: &Com,
    width: u32,
    height: u32,
    format: u32,
    flags: u32,
    array_size: u16,
) -> Com {
    type CreateResource = unsafe extern "system" fn(
        Ptr,
        *const HeapProperties,
        u32,
        *const ResourceDesc,
        u32,
        Ptr,
        *const GUID,
        Out,
    ) -> HRESULT;
    let heap = HeapProperties {
        kind: 1, // D3D12_HEAP_TYPE_DEFAULT
        cpu_page_property: 0,
        memory_pool_preference: 0,
        creation_node_mask: 1,
        visible_node_mask: 1,
    };
    let desc = ResourceDesc {
        dimension: 3, // D3D12_RESOURCE_DIMENSION_TEXTURE2D
        alignment: 0,
        width: u64::from(width),
        height,
        depth_or_array_size: array_size,
        mip_levels: 1,
        format,
        sample_count: 1,
        sample_quality: 0,
        layout: 0,
        flags,
    };
    // SAFETY: the device is ID3D12Device; the resource starts in COMMON.
    Com::create("CreateCommittedResource(rt)", |out| unsafe {
        device.method::<CreateResource>(27)(
            device.0,
            &heap,
            0,
            &desc,
            State::COMMON.bits(),
            null_mut(),
            &IID_RESOURCE,
            out,
        )
    })
}

/// Console clear slot 48 (ClearRenderTargetView; the wrapper's real slot).
fn clear_rtv(list: &Com, rtv: CpuDescriptor, color: [f32; 4], rects: *const RECT, count: u32) {
    type ClearRtv = unsafe extern "system" fn(Ptr, CpuDescriptor, *const f32, u32, *const RECT);
    // SAFETY: the list is open, the RTV is live and the resource is RENDER_TARGET.
    unsafe { list.method::<ClearRtv>(48)(list.0, rtv, color.as_ptr(), count, rects) };
}

fn close_list(list: &Com) -> HRESULT {
    type Close = unsafe extern "system" fn(Ptr) -> HRESULT;
    // SAFETY: the list is open.
    unsafe { list.method::<Close>(9)(list.0) }
}

fn execute_list(commands: &Commands) {
    type Execute = unsafe extern "system" fn(Ptr, u32, *const Ptr);
    // SAFETY: the list is closed and the queue/resource live through the fence.
    unsafe { commands.queue.method::<Execute>(10)(commands.queue.0, 1, &commands.list.0) };
}

#[test]
#[ignore = "requires a real D3D12 GPU"]
fn gpu_clear_rtv_variations() {
    // SAFETY: null selects the default adapter; the IID and output match ID3D12Device.
    let device = match Com::receive(|out| unsafe {
        D3D12CreateDevice(null_mut(), D3D_FEATURE_LEVEL_12_0, &IID_DEVICE, out)
    }) {
        Ok(device) => device,
        Err(hr) => {
            println!("skip gpu_clear_rtv_variations: no D3D12 device (HRESULT {hr:#010x})");
            return;
        }
    };
    let readback = readback_buffer(&device);
    // label, resource flags, view format, RTV dimension, array size, RTV array size, rect
    let variations: [(&str, u32, u32, u32, u16, u32, bool); 6] = [
        ("rt-only", 0x1, RGBA8, 4, 1, 1, false),
        ("rt+uav", 0x5, RGBA8, 4, 1, 1, false),
        ("typeless-view", 0x1, 0, 4, 1, 1, false),
        ("array2-2darray", 0x1, RGBA8, 5, 2, 1, false),
        ("subrect", 0x1, RGBA8, 4, 1, 1, true),
        ("rt+uav-array2", 0x5, RGBA8, 5, 2, 1, false),
    ];
    let mut fence = 0u64;
    for (label, flags, view_format, dimension, array_size, rtv_array, rect) in variations {
        type GetReason = unsafe extern "system" fn(Ptr) -> HRESULT;
        let reason = unsafe { device.method::<GetReason>(37)(device.0) };
        if reason < 0 {
            println!("device removed ({reason:#x}); stopping before {label}");
            break;
        }
        let resource = create_committed_rt(&device, WIDTH, HEIGHT, RGBA8, flags, array_size);
        let (heap, rtv) = render_target_heap(&device);
        let desc = RtvDesc {
            format: view_format,
            view_dimension: dimension,
            mip_slice: 0,
            plane_slice: 0,
            first_array_slice: 0,
            array_size: rtv_array,
            pad: [0; 2],
        };
        type CreateRtv = unsafe extern "system" fn(Ptr, Ptr, *const c_void, CpuDescriptor);
        let desc_ptr = if label == "rt-only" {
            null()
        } else {
            &desc as *const RtvDesc as *const c_void
        };
        // SAFETY: the device, the live resource, the description and the RTV handle.
        unsafe { device.method::<CreateRtv>(20)(device.0, resource.0, desc_ptr, rtv) };
        let commands = Commands::new(&device);
        transition(
            &commands.list,
            resource.0,
            State::COMMON,
            State::RENDER_TARGET,
        );
        let mut rect_value = RECT {
            left: 0,
            top: 0,
            right: 64,
            bottom: 64,
        };
        let (rects, count) = if rect {
            (&mut rect_value as *mut RECT as *const RECT, 1u32)
        } else {
            (null(), 0u32)
        };
        clear_rtv(&commands.list, rtv, [0.0, 0.0, 0.0, 0.0], rects, count);
        let close = close_list(&commands.list);
        println!(
            "{label}: close={close:#010x} {}",
            if close >= 0 { "PASS" } else { "FAIL" }
        );
        if close < 0 {
            drop((resource, heap));
            continue;
        }
        execute_list(&commands);
        fence += 1;
        commands.wait(fence);
        commands.reset();
        transition(
            &commands.list,
            resource.0,
            State::RENDER_TARGET,
            State::COPY_SOURCE,
        );
        copy_back_buffer(&commands.list, resource.0, &readback);
        transition(
            &commands.list,
            resource.0,
            State::COPY_SOURCE,
            State::COMMON,
        );
        commands.submit();
        fence += 1;
        commands.wait(fence);
        check_readback(&readback, [0, 0, 0, 0]);
        println!("{label}: readback RGBA=[0,0,0,0] exact");
        drop((resource, heap));
    }
}

#[test]
#[ignore = "requires a real D3D12 GPU"]
fn gpu_clear_rtv_windows_crate() {
    let device = match Com::receive(|out| unsafe {
        D3D12CreateDevice(null_mut(), D3D_FEATURE_LEVEL_12_0, &IID_DEVICE, out)
    }) {
        Ok(device) => device,
        Err(hr) => {
            println!("skip gpu_clear_rtv_windows_crate: no D3D12 device (HRESULT {hr:#010x})");
            return;
        }
    };
    let resource = create_committed_rt(&device, WIDTH, HEIGHT, RGBA8, 0x1, 1);
    let (heap, rtv) = render_target_heap(&device);
    type CreateRtv = unsafe extern "system" fn(Ptr, Ptr, *const c_void, CpuDescriptor);
    // SAFETY: the device, the live resource and the RTV heap handle.
    unsafe { device.method::<CreateRtv>(20)(device.0, resource.0, null(), rtv) };
    let commands = Commands::new(&device);
    transition(
        &commands.list,
        resource.0,
        State::COMMON,
        State::RENDER_TARGET,
    );
    use windows::Win32::Graphics::Direct3D12::{
        D3D12_CPU_DESCRIPTOR_HANDLE, ID3D12GraphicsCommandList,
    };
    use windows::core::Interface;
    // SAFETY: the list is live; the wrapper takes one reference and we forget it
    // so the Com below is the single owner.
    let list = unsafe { ID3D12GraphicsCommandList::from_raw(commands.list.0) };
    let raw_vtable = unsafe { *(commands.list.0 as *const *const usize) };
    let wrapper_vtable = windows::core::Interface::vtable(&list);
    println!(
        "vtable raw51={:p} raw52={:p} wrapper_clear={:p}",
        unsafe { *raw_vtable.add(51) } as *const c_void,
        unsafe { *raw_vtable.add(52) } as *const c_void,
        wrapper_vtable.ClearRenderTargetView as *const c_void
    );
    let target_rtv = wrapper_vtable.ClearRenderTargetView as usize;
    let target_dsv = wrapper_vtable.ClearDepthStencilView as usize;
    let target_draw = wrapper_vtable.DrawInstanced as usize;
    let target_draw_indexed = wrapper_vtable.DrawIndexedInstanced as usize;
    let target_dispatch = wrapper_vtable.Dispatch as usize;
    for slot in 0..80 {
        // SAFETY: the vtable has at least the base 59 entries; 80 is a guard.
        let pointer = unsafe { *raw_vtable.add(slot) };
        if pointer == target_rtv {
            println!("ClearRenderTargetView slot = {slot}");
        }
        if pointer == target_draw {
            println!("DrawInstanced slot = {slot}");
        }
        if pointer == target_draw_indexed {
            println!("DrawIndexedInstanced slot = {slot}");
        }
        if pointer == target_dispatch {
            println!("Dispatch slot = {slot}");
        }
        if pointer == target_dsv {
            println!("ClearDepthStencilView slot = {slot}");
        }
    }
    let color = [0.0f32, 0.0, 0.0, 0.0];
    // SAFETY: the list is open, the RTV is live, the resource is RENDER_TARGET.
    unsafe { list.ClearRenderTargetView(D3D12_CPU_DESCRIPTOR_HANDLE { ptr: rtv.0 }, &color, None) };
    let close = unsafe { list.Close() };
    println!(
        "windows-crate clear: close={close:?} heap_count={} resource={:?}",
        heap.0.is_null(),
        resource.0
    );
    std::mem::forget(list);
    drop((resource, heap));
}

#[test]
#[ignore = "requires a real D3D12 GPU"]
fn gpu_clear_rtv_windows_variations() {
    let device = match Com::receive(|out| unsafe {
        D3D12CreateDevice(null_mut(), D3D_FEATURE_LEVEL_12_0, &IID_DEVICE, out)
    }) {
        Ok(device) => device,
        Err(hr) => {
            println!("skip gpu_clear_rtv_windows_variations: no D3D12 device (HRESULT {hr:#010x})");
            return;
        }
    };
    use windows::Win32::Graphics::Direct3D12::{
        D3D12_CPU_DESCRIPTOR_HANDLE, ID3D12GraphicsCommandList,
    };
    use windows::core::Interface;
    let variations: [(&str, u32, u32, u32, u16, u32); 5] = [
        ("rt-only", 0x1, RGBA8, 4, 1, 1),
        ("rt+uav", 0x5, RGBA8, 4, 1, 1),
        ("typeless-view", 0x1, 0, 4, 1, 1),
        ("array2-2darray", 0x1, RGBA8, 5, 2, 1),
        ("uav-array2", 0x5, RGBA8, 5, 2, 1),
    ];
    let mut fence = 0u64;
    for (label, flags, view_format, dimension, array_size, rtv_array) in variations {
        type GetReason = unsafe extern "system" fn(Ptr) -> HRESULT;
        let reason = unsafe { device.method::<GetReason>(37)(device.0) };
        if reason < 0 {
            println!("device removed ({reason:#x}); stopping before {label}");
            break;
        }
        let resource = create_committed_rt(&device, WIDTH, HEIGHT, RGBA8, flags, array_size);
        let (heap, rtv) = render_target_heap(&device);
        let desc = RtvDesc {
            format: view_format,
            view_dimension: dimension,
            mip_slice: 0,
            plane_slice: 0,
            first_array_slice: 0,
            array_size: rtv_array,
            pad: [0; 2],
        };
        let desc_ptr = if label == "rt-only" {
            null()
        } else {
            &desc as *const RtvDesc as *const c_void
        };
        type CreateRtv = unsafe extern "system" fn(Ptr, Ptr, *const c_void, CpuDescriptor);
        // SAFETY: the device, the live resource, the description and the RTV handle.
        unsafe { device.method::<CreateRtv>(20)(device.0, resource.0, desc_ptr, rtv) };
        let commands = Commands::new(&device);
        transition(
            &commands.list,
            resource.0,
            State::COMMON,
            State::RENDER_TARGET,
        );
        // SAFETY: the list is live; forget the wrapper so the Com owns the reference.
        let list = unsafe { ID3D12GraphicsCommandList::from_raw(commands.list.0) };
        let color = [0.0f32, 0.0, 0.0, 0.0];
        // SAFETY: the list is open, the RTV is live, the resource is RENDER_TARGET.
        unsafe {
            list.ClearRenderTargetView(D3D12_CPU_DESCRIPTOR_HANDLE { ptr: rtv.0 }, &color, None)
        };
        let close = unsafe { list.Close() };
        std::mem::forget(list);
        println!("{label}: close={close:?}");
        if close.is_err() {
            println!("FIRST FAILURE: {label}");
            drop((resource, heap));
            break;
        }
        execute_list(&commands);
        fence += 1;
        commands.wait(fence);
        drop((resource, heap));
    }
}
