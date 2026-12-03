//! One native console container, translated and accepted by a real D3D12 device.
//!
//! This is the vertical slice of ADR 0026: decode the FSSM/GFX10 program,
//! emit PC DXIL, check it with the PSV0 cross-check, build the translated
//! root signature, and create a compute PSO. It deliberately does not batch
//! the 219 and does not touch the title path.
//!
//! `RIPTIDE_NATIVE_CONTAINER` names the dumped container (local analysis only;
//! never committed). The test is `#[ignore]` because it needs the real GPU.

#![cfg(windows)]

use std::ffi::c_void;
use std::mem::MaybeUninit;
use std::ptr::{NonNull, null, null_mut};

use riptide_shader::HwStage;
use riptide_shader::emit::{ROOT_CBV_SPACE, SAMPLER_SPACE, USER_DATA_SPACE, translate};
use windows_sys::Win32::Foundation::LUID;
use windows_sys::core::{GUID, HRESULT};

const IID_DEVICE: GUID = GUID::from_u128(0x189819f1_1db6_4b57_be54_1821339b85f7);
const IID_ROOT_SIGNATURE: GUID = GUID::from_u128(0xc54a6b66_72df_4ee8_8be5_a946a1429214);
const IID_PIPELINE_STATE: GUID = GUID::from_u128(0x765a30f3_f624_4c6f_a828_ace948622445);
const IID_FACTORY4: GUID = GUID::from_u128(0x1bc6ea02_ef36_464f_bf0c_21ca39e5168a);
const IID_ADAPTER1: GUID = GUID::from_u128(0x29038f61_3839_4626_91fd_086879011a05);
const D3D_FEATURE_LEVEL_12_0: u32 = 0xc000;
const D3D_ROOT_SIGNATURE_VERSION_1_1: u32 = 2;
const DXGI_ADAPTER_FLAG_SOFTWARE: u32 = 2;
const ROOT_PARAMETER_TYPE_32BIT_CONSTANTS: u32 = 1;
const ROOT_PARAMETER_TYPE_CBV: u32 = 2;
const ROOT_PARAMETER_TYPE_SRV: u32 = 3;
const ROOT_PARAMETER_TYPE_UAV: u32 = 4;
const ROOT_SIGNATURE_FLAG_CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED: u32 = 0x400;
const ROOT_SIGNATURE_FLAG_SAMPLER_HEAP_DIRECTLY_INDEXED: u32 = 0x800;
const SHADER_VISIBILITY_ALL: u32 = 0;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RootConstants {
    shader_register: u32,
    register_space: u32,
    num_32bit_values: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RootDescriptor {
    shader_register: u32,
    register_space: u32,
    flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct DescriptorTable {
    num_ranges: u32,
    ranges: *const c_void,
}

#[repr(C)]
union Parameter {
    constants: RootConstants,
    descriptor: RootDescriptor,
    // The largest member (16 bytes, 8-byte aligned) fixes the union's size and
    // alignment, as in d3d12.h. Without it `D3D12_ROOT_PARAMETER1` is 20 bytes
    // and the host serializer reads past the array.
    table: DescriptorTable,
}

#[repr(C)]
struct RootParameter1 {
    kind: u32,
    parameter: Parameter,
    visibility: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct StaticSampler {
    filter: u32,
    address_u: u32,
    address_v: u32,
    address_w: u32,
    mip_lod_bias: f32,
    max_anisotropy: u32,
    comparison: u32,
    border: u32,
    min_lod: f32,
    max_lod: f32,
    shader_register: u32,
    register_space: u32,
    visibility: u32,
}

#[repr(C)]
struct RootSignatureDesc1 {
    num_parameters: u32,
    parameters: *const RootParameter1,
    num_static_samplers: u32,
    static_samplers: *const StaticSampler,
    flags: u32,
}

#[repr(C)]
struct VersionedRootSignatureDesc {
    version: u32,
    desc: RootSignatureDesc1,
}

#[repr(C)]
struct NativeComputeDesc {
    root_signature: *mut c_void,
    cs: *const u8,
    cs_len: usize,
    node_mask: u32,
    cached_pso: *const c_void,
    cached_pso_len: usize,
    flags: u32,
}

#[repr(C)]
struct AdapterDesc1 {
    description: [u16; 128],
    vendor_id: u32,
    device_id: u32,
    subsystem_id: u32,
    revision: u32,
    dedicated_video_memory: usize,
    dedicated_system_memory: usize,
    shared_system_memory: usize,
    luid: LUID,
    flags: u32,
}

#[link(name = "d3d12")]
unsafe extern "system" {
    fn D3D12CreateDevice(
        adapter: *mut c_void,
        feature_level: u32,
        iid: *const GUID,
        out: *mut *mut c_void,
    ) -> HRESULT;
    fn D3D12SerializeVersionedRootSignature(
        desc: *const VersionedRootSignatureDesc,
        blob: *mut *mut c_void,
        errors: *mut *mut c_void,
    ) -> HRESULT;
}

#[link(name = "dxgi")]
unsafe extern "system" {
    fn CreateDXGIFactory2(flags: u32, iid: *const GUID, out: *mut *mut c_void) -> HRESULT;
}

#[derive(Debug)]
struct ComPtr(NonNull<c_void>);

impl ComPtr {
    fn receive(call: impl FnOnce(*mut *mut c_void) -> HRESULT) -> Result<Self, HRESULT> {
        let mut out = null_mut();
        let hr = call(&mut out);
        if hr < 0 {
            return Err(hr);
        }
        Ok(Self(
            NonNull::new(out).expect("COM success without an interface"),
        ))
    }

    fn raw(&self) -> *mut c_void {
        self.0.as_ptr()
    }

    unsafe fn method<F>(&self, slot: usize) -> F {
        // SAFETY: the caller knows the interface's slot layout.
        unsafe {
            let table = *self.raw().cast::<*const usize>();
            std::mem::transmute_copy(&*table.add(slot))
        }
    }
}

impl Drop for ComPtr {
    fn drop(&mut self) {
        type Release = unsafe extern "system" fn(*mut c_void) -> u32;
        // SAFETY: IUnknown::Release is slot 2 for every owned COM interface.
        unsafe { self.method::<Release>(2)(self.raw()) };
    }
}

fn real_device(test_name: &str) -> Option<ComPtr> {
    // SAFETY: a null adapter requests the default adapter.
    let device = ComPtr::receive(|out| unsafe {
        D3D12CreateDevice(null_mut(), D3D_FEATURE_LEVEL_12_0, &IID_DEVICE, out)
    });
    let device = match device {
        Ok(device) => device,
        Err(hr) => {
            println!("skip {test_name}: D3D12CreateDevice failed: {hr:#010x}");
            return None;
        }
    };
    let adapter = adapter_desc(&device);
    let end = adapter
        .description
        .iter()
        .position(|&ch| ch == 0)
        .unwrap_or(128);
    let name = String::from_utf16_lossy(&adapter.description[..end]);
    if adapter.flags & DXGI_ADAPTER_FLAG_SOFTWARE != 0 {
        println!("skip {test_name}: {name} is a software adapter");
        return None;
    }
    println!(
        "adapter: {name} ({:04x}:{:04x})",
        adapter.vendor_id, adapter.device_id
    );
    Some(device)
}

fn adapter_desc(device: &ComPtr) -> AdapterDesc1 {
    type GetLuid = unsafe extern "system" fn(*mut c_void, *mut LUID);
    type EnumByLuid =
        unsafe extern "system" fn(*mut c_void, LUID, *const GUID, *mut *mut c_void) -> HRESULT;
    type GetDesc1 = unsafe extern "system" fn(*mut c_void, *mut AdapterDesc1) -> HRESULT;
    // SAFETY: each pointer is a live interface of the requested type.
    unsafe {
        let mut luid = LUID::default();
        device.method::<GetLuid>(43)(device.raw(), &mut luid);
        let factory = ComPtr::receive(|out| CreateDXGIFactory2(0, &IID_FACTORY4, out))
            .expect("CreateDXGIFactory2");
        let enumerate = factory.method::<EnumByLuid>(26);
        let adapter = ComPtr::receive(|out| enumerate(factory.raw(), luid, &IID_ADAPTER1, out))
            .expect("EnumAdapterByLuid");
        let mut desc = MaybeUninit::uninit();
        let hr = adapter.method::<GetDesc1>(10)(adapter.raw(), desc.as_mut_ptr());
        assert!(hr >= 0, "GetDesc1 failed: {hr:#010x}");
        desc.assume_init()
    }
}

/// The root signature the translated shader declares (ADR 0026):
/// `b0, space 0` user data, root CBV/SRV/UAV at `space 1`, static samplers at
/// `s<n>, space 0`, both heaps directly indexed.
fn translated_root_signature(
    device: &ComPtr,
    host: &riptide_shader::emit::HostShader,
) -> Result<ComPtr, HRESULT> {
    let mut parameters: Vec<RootParameter1> = Vec::new();
    let dwords = host.user_data_dwords();
    if dwords > 0 {
        parameters.push(RootParameter1 {
            kind: ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
            parameter: Parameter {
                constants: RootConstants {
                    shader_register: 0,
                    register_space: USER_DATA_SPACE,
                    num_32bit_values: dwords,
                },
            },
            visibility: SHADER_VISIBILITY_ALL,
        });
    }
    for (slots, kind) in [
        (&host.root_cbvs, ROOT_PARAMETER_TYPE_CBV),
        (&host.root_srvs, ROOT_PARAMETER_TYPE_SRV),
        (&host.root_uavs, ROOT_PARAMETER_TYPE_UAV),
    ] {
        for &slot in slots {
            parameters.push(RootParameter1 {
                kind,
                parameter: Parameter {
                    descriptor: RootDescriptor {
                        shader_register: u32::from(slot),
                        register_space: ROOT_CBV_SPACE,
                        flags: 0,
                    },
                },
                visibility: SHADER_VISIBILITY_ALL,
            });
        }
    }
    let samplers: Vec<StaticSampler> = host
        .static_samplers
        .iter()
        .enumerate()
        .map(|(n, sampler)| StaticSampler {
            filter: sampler.filter,
            address_u: sampler.address[0],
            address_v: sampler.address[1],
            address_w: sampler.address[2],
            mip_lod_bias: sampler.mip_lod_bias,
            max_anisotropy: sampler.max_anisotropy,
            comparison: sampler.comparison,
            border: sampler.border,
            min_lod: sampler.min_lod,
            max_lod: sampler.max_lod,
            shader_register: n as u32,
            register_space: SAMPLER_SPACE,
            visibility: SHADER_VISIBILITY_ALL,
        })
        .collect();
    let desc = VersionedRootSignatureDesc {
        version: D3D_ROOT_SIGNATURE_VERSION_1_1,
        desc: RootSignatureDesc1 {
            num_parameters: parameters.len() as u32,
            parameters: parameters.as_ptr(),
            num_static_samplers: samplers.len() as u32,
            static_samplers: samplers.as_ptr(),
            flags: ROOT_SIGNATURE_FLAG_CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED
                | ROOT_SIGNATURE_FLAG_SAMPLER_HEAP_DIRECTLY_INDEXED,
        },
    };
    // SAFETY: the description points at live arrays; the blob is copied before
    // the interface is released.
    unsafe {
        let blob =
            ComPtr::receive(|out| D3D12SerializeVersionedRootSignature(&desc, out, null_mut()))?;
        type BufferPointer = unsafe extern "system" fn(*mut c_void) -> *const c_void;
        type BufferSize = unsafe extern "system" fn(*mut c_void) -> usize;
        let bytes = blob.method::<BufferPointer>(3)(blob.raw());
        let len = blob.method::<BufferSize>(4)(blob.raw());
        type CreateRoot = unsafe extern "system" fn(
            *mut c_void,
            u32,
            *const c_void,
            usize,
            *const GUID,
            *mut *mut c_void,
        ) -> HRESULT;
        let create = device.method::<CreateRoot>(16);
        ComPtr::receive(|out| create(device.raw(), 0, bytes, len, &IID_ROOT_SIGNATURE, out))
    }
}

fn create_compute_pso(device: &ComPtr, root: &ComPtr, dxil: &[u8]) -> Result<ComPtr, HRESULT> {
    let desc = NativeComputeDesc {
        root_signature: root.raw(),
        cs: dxil.as_ptr(),
        cs_len: dxil.len(),
        node_mask: 1,
        cached_pso: null(),
        cached_pso_len: 0,
        flags: 0,
    };
    type CreateCompute = unsafe extern "system" fn(
        *mut c_void,
        *const NativeComputeDesc,
        *const GUID,
        *mut *mut c_void,
    ) -> HRESULT;
    // SAFETY: the device, the root signature and the shader bytes stay live
    // through the call.
    unsafe {
        let create = device.method::<CreateCompute>(11);
        ComPtr::receive(|out| create(device.raw(), &desc, &IID_PIPELINE_STATE, out))
    }
}

#[test]
fn translated_signature_layouts_match_d3d12() {
    assert_eq!(std::mem::size_of::<RootConstants>(), 12);
    assert_eq!(std::mem::size_of::<RootDescriptor>(), 12);
    assert_eq!(std::mem::size_of::<DescriptorTable>(), 16);
    assert_eq!(std::mem::size_of::<RootParameter1>(), 32);
    assert_eq!(std::mem::size_of::<StaticSampler>(), 52);
    assert_eq!(std::mem::size_of::<RootSignatureDesc1>(), 40);
    assert_eq!(std::mem::size_of::<VersionedRootSignatureDesc>(), 48);
}

#[test]
#[ignore = "requires a real D3D12 GPU and RIPTIDE_NATIVE_CONTAINER"]
fn native_container_translates_and_creates_a_real_compute_pso() {
    let Some(path) = std::env::var_os("RIPTIDE_NATIVE_CONTAINER") else {
        println!("skip: RIPTIDE_NATIVE_CONTAINER is not set");
        return;
    };
    let container = std::fs::read(&path).expect("container");
    let host = translate(&container).expect("native translation");
    assert_eq!(host.stage, HwStage::Cs);
    riptide_verify::verify_with_psv0(&host.dxil).expect("translated DXIL verifies with PSV0");
    let Some(device) = real_device("native_container_translates_and_creates_a_real_compute_pso")
    else {
        return;
    };
    let root = translated_root_signature(&device, &host).expect("translated root signature");
    let pso = create_compute_pso(&device, &root, &host.dxil).expect("translated compute PSO");
    println!(
        "NATIVE-PSO ok hash={} stage={:?} dxil={} user_data_dwords={} cbvs={:?} srvs={:?} uavs={:?} static_samplers={} pso={:p}",
        blake3::hash(&container).to_hex(),
        host.stage,
        host.dxil.len(),
        host.user_data_dwords(),
        host.root_cbvs,
        host.root_srvs,
        host.root_uavs,
        host.static_samplers.len(),
        pso.raw()
    );
}

/// The dispatch half of the vertical slice: #53 samples an 8x8 R32_FLOAT
/// 2D-array SRV (scale 1 from the CBV) and stores to a matching UAV. The
/// translated shader reads the title's descriptor-table address from b0
/// dword 4; the remap test below pins that declaration, and the dispatch uses
/// the mapped dwords rather than a hand-derived offset.
#[cfg(test)]
mod dispatch {
    use std::mem::ManuallyDrop;
    use std::time::{Duration, Instant};

    use riptide_render::roots::{TitleRoot, map_user_data};
    use riptide_shader::HwStage;
    use riptide_shader::RootType;
    use riptide_shader::emit::{HostShader, UserData, translate};
    use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
    use windows::Win32::Graphics::Direct3D::ID3DBlob;
    use windows::Win32::Graphics::Direct3D12::*;
    use windows::Win32::Graphics::Dxgi::Common::{
        DXGI_FORMAT_R32_FLOAT, DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC,
    };
    use windows::core::{IUnknown, Interface};

    const WIDTH: usize = 8;
    const HEIGHT: usize = 8;
    const ROW_PITCH: usize = 256;
    const BYTES: usize = ROW_PITCH * HEIGHT;

    fn borrowed<T: Interface>(value: &T) -> ManuallyDrop<Option<T>> {
        // SAFETY: COM interfaces are a NonNull pointer; Option uses the null
        // niche, so the copied pointer is a valid `Some` without AddRef.
        unsafe { ManuallyDrop::new(Some(std::mem::transmute_copy(value))) }
    }

    fn translated_root_signature(device: &ID3D12Device, host: &HostShader) -> ID3D12RootSignature {
        let mut parameters: Vec<D3D12_ROOT_PARAMETER1> = Vec::new();
        let dwords = host.user_data_dwords();
        if dwords > 0 {
            parameters.push(D3D12_ROOT_PARAMETER1 {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
                Anonymous: D3D12_ROOT_PARAMETER1_0 {
                    Constants: D3D12_ROOT_CONSTANTS {
                        ShaderRegister: 0,
                        RegisterSpace: 0,
                        Num32BitValues: dwords,
                    },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            });
        }
        for (slots, kind) in [
            (&host.root_cbvs, D3D12_ROOT_PARAMETER_TYPE_CBV),
            (&host.root_srvs, D3D12_ROOT_PARAMETER_TYPE_SRV),
            (&host.root_uavs, D3D12_ROOT_PARAMETER_TYPE_UAV),
        ] {
            for &slot in slots {
                parameters.push(D3D12_ROOT_PARAMETER1 {
                    ParameterType: kind,
                    Anonymous: D3D12_ROOT_PARAMETER1_0 {
                        Descriptor: D3D12_ROOT_DESCRIPTOR1 {
                            ShaderRegister: u32::from(slot),
                            RegisterSpace: 1,
                            Flags: D3D12_ROOT_DESCRIPTOR_FLAG_NONE,
                        },
                    },
                    ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
                });
            }
        }
        let samplers: Vec<D3D12_STATIC_SAMPLER_DESC> = host
            .static_samplers
            .iter()
            .enumerate()
            .map(|(n, sampler)| D3D12_STATIC_SAMPLER_DESC {
                Filter: D3D12_FILTER(sampler.filter as i32),
                AddressU: D3D12_TEXTURE_ADDRESS_MODE(sampler.address[0] as i32),
                AddressV: D3D12_TEXTURE_ADDRESS_MODE(sampler.address[1] as i32),
                AddressW: D3D12_TEXTURE_ADDRESS_MODE(sampler.address[2] as i32),
                MipLODBias: sampler.mip_lod_bias,
                MaxAnisotropy: sampler.max_anisotropy,
                ComparisonFunc: D3D12_COMPARISON_FUNC(sampler.comparison as i32),
                BorderColor: D3D12_STATIC_BORDER_COLOR(sampler.border as i32),
                MinLOD: sampler.min_lod,
                MaxLOD: sampler.max_lod,
                ShaderRegister: n as u32,
                RegisterSpace: 0,
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            })
            .collect();
        let desc = D3D12_VERSIONED_ROOT_SIGNATURE_DESC {
            Version: D3D_ROOT_SIGNATURE_VERSION_1_1,
            Anonymous: D3D12_VERSIONED_ROOT_SIGNATURE_DESC_0 {
                Desc_1_1: D3D12_ROOT_SIGNATURE_DESC1 {
                    NumParameters: parameters.len() as u32,
                    pParameters: parameters.as_ptr(),
                    NumStaticSamplers: samplers.len() as u32,
                    pStaticSamplers: samplers.as_ptr(),
                    Flags: D3D12_ROOT_SIGNATURE_FLAG_CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED
                        | D3D12_ROOT_SIGNATURE_FLAG_SAMPLER_HEAP_DIRECTLY_INDEXED,
                },
            },
        };
        let mut blob: Option<ID3DBlob> = None;
        // SAFETY: the description points at live arrays; the blob is copied
        // before it is released.
        unsafe {
            D3D12SerializeVersionedRootSignature(&desc, &mut blob, None)
                .expect("serialize translated root signature");
        }
        let blob = blob.expect("root signature blob");
        // SAFETY: the blob owns the bytes until it is dropped after creation.
        let bytes = unsafe {
            std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize())
        };
        unsafe {
            device
                .CreateRootSignature(0, bytes)
                .expect("create translated root signature")
        }
    }

    fn create_compute_pso(
        device: &ID3D12Device,
        root: &ID3D12RootSignature,
        dxil: &[u8],
    ) -> ID3D12PipelineState {
        let desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
            pRootSignature: borrowed(root),
            CS: D3D12_SHADER_BYTECODE {
                pShaderBytecode: dxil.as_ptr().cast(),
                BytecodeLength: dxil.len(),
            },
            NodeMask: 1,
            CachedPSO: D3D12_CACHED_PIPELINE_STATE::default(),
            Flags: D3D12_PIPELINE_STATE_FLAG_NONE,
        };
        // SAFETY: the root signature and shader bytes stay live through the call.
        unsafe {
            device
                .CreateComputePipelineState(&desc)
                .expect("create translated compute PSO")
        }
    }

    fn committed(
        device: &ID3D12Device,
        heap: D3D12_HEAP_TYPE,
        desc: &D3D12_RESOURCE_DESC,
        state: D3D12_RESOURCE_STATES,
    ) -> ID3D12Resource {
        let properties = D3D12_HEAP_PROPERTIES {
            Type: heap,
            CPUPageProperty: D3D12_CPU_PAGE_PROPERTY_UNKNOWN,
            MemoryPoolPreference: D3D12_MEMORY_POOL_UNKNOWN,
            CreationNodeMask: 1,
            VisibleNodeMask: 1,
        };
        let mut resource = None;
        // SAFETY: the descriptions are live and the output is a new resource.
        unsafe {
            device
                .CreateCommittedResource(
                    &properties,
                    D3D12_HEAP_FLAG_NONE,
                    desc,
                    state,
                    None,
                    &mut resource,
                )
                .expect("CreateCommittedResource");
        }
        resource.expect("committed resource")
    }

    fn texture_desc(flags: D3D12_RESOURCE_FLAGS) -> D3D12_RESOURCE_DESC {
        D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Alignment: 0,
            Width: WIDTH as u64,
            Height: HEIGHT as u32,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_R32_FLOAT,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            Flags: flags,
        }
    }

    fn buffer_desc(bytes: u64) -> D3D12_RESOURCE_DESC {
        D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Alignment: 0,
            Width: bytes,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_UNKNOWN,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            Flags: D3D12_RESOURCE_FLAG_NONE,
        }
    }

    fn map<R>(
        resource: &ID3D12Resource,
        range: Option<D3D12_RANGE>,
        read: impl FnOnce(*mut u8) -> R,
    ) -> R {
        let mut ptr = std::ptr::null_mut();
        // SAFETY: the resource is CPU-visible; the callback runs between Map
        // and Unmap.
        unsafe {
            resource
                .Map(
                    0,
                    range.as_ref().map(|range| range as *const D3D12_RANGE),
                    Some(&mut ptr),
                )
                .expect("Map");
            assert!(!ptr.is_null(), "Map returned null");
            let result = read(ptr.cast());
            resource.Unmap(0, None);
            result
        }
    }

    fn transition(
        resource: &ID3D12Resource,
        before: D3D12_RESOURCE_STATES,
        after: D3D12_RESOURCE_STATES,
    ) -> D3D12_RESOURCE_BARRIER {
        D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                    pResource: borrowed(resource),
                    Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                    StateBefore: before,
                    StateAfter: after,
                }),
            },
        }
    }

    fn uav_barrier() -> D3D12_RESOURCE_BARRIER {
        D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                UAV: ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER {
                    pResource: ManuallyDrop::new(None),
                }),
            },
        }
    }

    fn uploaded(buffer: &ID3D12Resource) -> D3D12_TEXTURE_COPY_LOCATION {
        D3D12_TEXTURE_COPY_LOCATION {
            pResource: borrowed(buffer),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: 0,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                        Format: DXGI_FORMAT_R32_FLOAT,
                        Width: WIDTH as u32,
                        Height: HEIGHT as u32,
                        Depth: 1,
                        RowPitch: ROW_PITCH as u32,
                    },
                },
            },
        }
    }

    fn subresource(resource: &ID3D12Resource) -> D3D12_TEXTURE_COPY_LOCATION {
        D3D12_TEXTURE_COPY_LOCATION {
            pResource: borrowed(resource),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                SubresourceIndex: 0,
            },
        }
    }

    #[test]
    #[ignore = "requires a real D3D12 GPU and RIPTIDE_NATIVE_CONTAINER"]
    fn native_53_dispatches_a_known_uav() {
        let Some(path) = std::env::var_os("RIPTIDE_NATIVE_CONTAINER") else {
            println!("skip: RIPTIDE_NATIVE_CONTAINER is not set");
            return;
        };
        let container = std::fs::read(&path).expect("container");
        let host = translate(&container).expect("native translation");
        assert_eq!(host.stage, HwStage::Cs);
        riptide_verify::verify_with_psv0(&host.dxil).expect("translated DXIL verifies with PSV0");

        // The authority: #53 reads console user-data dword 4 from the title's
        // table at root 0. Any change here changes the remap below.
        assert_eq!(
            host.user_data,
            vec![UserData {
                index: 4,
                slot: 0,
                root: RootType::Table,
                dword: 0,
            }],
            "#53's user-data declaration"
        );
        let dwords = map_user_data(&host, &[Some(TitleRoot::Table { offset: 0 })])
            .expect("title table maps into b0");
        assert_eq!(dwords.len(), 8);
        assert_eq!(dwords[4], 0, "b0[4] is the declared table offset");

        // Pin the coordinate contract: the console sample instruction's unorm
        // bit is clear, so the host sample is normalized and the title CBV
        // holds the inverse dimensions (the dispatch below uses 1/8).
        let parsed = riptide_shader::Container::parse(&container).expect("container");
        let part = parsed
            .part(riptide_shader::FourCC::DXIL)
            .expect("DXIL part");
        let programs = riptide_shader::native_programs(part.data).expect("native programs");
        let program = programs
            .iter()
            .find(|program| program.stage == HwStage::Cs)
            .expect("compute program");
        let instructions = riptide_shader::gfx10::decode(&program.code).expect("GFX10");
        let sample = instructions
            .iter()
            .find(|instruction| instruction.name() == Some("image_sample_l"))
            .expect("image_sample_l");
        assert_eq!(
            sample.words[0] & (1 << 12),
            0,
            "the sample uses normalized coordinates"
        );

        let mut device: Option<ID3D12Device> = None;
        // SAFETY: null selects the default adapter; the output is the device.
        unsafe {
            D3D12CreateDevice(None::<&IUnknown>, D3D_FEATURE_LEVEL_12_0, &mut device)
                .expect("D3D12CreateDevice");
        }
        let device = device.expect("device");
        let root = translated_root_signature(&device, &host);
        let pso = create_compute_pso(&device, &root, &host.dxil);

        let source = committed(
            &device,
            D3D12_HEAP_TYPE_DEFAULT,
            &texture_desc(D3D12_RESOURCE_FLAG_NONE),
            D3D12_RESOURCE_STATE_COPY_DEST,
        );
        let uav = committed(
            &device,
            D3D12_HEAP_TYPE_DEFAULT,
            &texture_desc(D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS),
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
        );
        let upload = committed(
            &device,
            D3D12_HEAP_TYPE_UPLOAD,
            &buffer_desc(BYTES as u64),
            D3D12_RESOURCE_STATE_GENERIC_READ,
        );
        let readback = committed(
            &device,
            D3D12_HEAP_TYPE_READBACK,
            &buffer_desc(BYTES as u64),
            D3D12_RESOURCE_STATE_COPY_DEST,
        );
        let source_readback = committed(
            &device,
            D3D12_HEAP_TYPE_READBACK,
            &buffer_desc(BYTES as u64),
            D3D12_RESOURCE_STATE_COPY_DEST,
        );
        let cbv_buffer = committed(
            &device,
            D3D12_HEAP_TYPE_UPLOAD,
            &buffer_desc(256),
            D3D12_RESOURCE_STATE_GENERIC_READ,
        );

        map(&upload, None, |ptr| {
            for y in 0..HEIGHT {
                for x in 0..WIDTH {
                    let value = (y * WIDTH + x + 1) as f32;
                    // SAFETY: the row fits the upload buffer.
                    unsafe {
                        (ptr.add(y * ROW_PITCH + x * 4) as *mut f32).write_unaligned(value);
                    }
                }
            }
        });
        map(&cbv_buffer, None, |ptr| {
            // The sample is normalized (the instruction's unorm bit is
            // clear), so the title's CBV holds the inverse dimensions:
            // (x + 0.5) / 8 lands on texel centres. Dword 2 is the LOD,
            // dword 3 unused.
            for (index, value) in [0.125f32, 0.125, 0.0, 0.0].into_iter().enumerate() {
                // SAFETY: the CBV buffer is at least 16 bytes.
                unsafe { (ptr.add(index * 4) as *mut f32).write_unaligned(value) };
            }
        });

        let heap: ID3D12DescriptorHeap = unsafe {
            device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                    NumDescriptors: 3,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                    NodeMask: 0,
                })
                .expect("CreateDescriptorHeap")
        };
        let start = unsafe { heap.GetCPUDescriptorHandleForHeapStart() };
        let increment = unsafe {
            device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV)
        } as usize;
        let at = |index: usize| D3D12_CPU_DESCRIPTOR_HANDLE {
            ptr: start.ptr + index * increment,
        };
        let srv = D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: DXGI_FORMAT_R32_FLOAT,
            ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2DARRAY,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2DArray: D3D12_TEX2D_ARRAY_SRV {
                    MostDetailedMip: 0,
                    MipLevels: 1,
                    FirstArraySlice: 0,
                    ArraySize: 1,
                    ..Default::default()
                },
            },
        };
        let uav_desc = D3D12_UNORDERED_ACCESS_VIEW_DESC {
            Format: DXGI_FORMAT_R32_FLOAT,
            ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2DARRAY,
            Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
                Texture2DArray: D3D12_TEX2D_ARRAY_UAV {
                    MipSlice: 0,
                    FirstArraySlice: 0,
                    ArraySize: 1,
                    ..Default::default()
                },
            },
        };
        let cbv = D3D12_CONSTANT_BUFFER_VIEW_DESC {
            BufferLocation: unsafe { cbv_buffer.GetGPUVirtualAddress() },
            SizeInBytes: 256,
        };
        // SAFETY: the views describe live resources and the handles are inside
        // the three-descriptor heap.
        unsafe {
            device.CreateShaderResourceView(&source, Some(&srv), at(0));
            device.CreateUnorderedAccessView(&uav, None::<&ID3D12Resource>, Some(&uav_desc), at(1));
            device.CreateConstantBufferView(Some(&cbv), at(2));
        }

        let queue: ID3D12CommandQueue = unsafe {
            device
                .CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
                    Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
                    Priority: 0,
                    Flags: D3D12_COMMAND_QUEUE_FLAG_NONE,
                    NodeMask: 0,
                })
                .expect("CreateCommandQueue")
        };
        let allocator: ID3D12CommandAllocator = unsafe {
            device
                .CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)
                .expect("CreateCommandAllocator")
        };
        let list: ID3D12GraphicsCommandList = unsafe {
            device
                .CreateCommandList(
                    0,
                    D3D12_COMMAND_LIST_TYPE_DIRECT,
                    &allocator,
                    None::<&ID3D12PipelineState>,
                )
                .expect("CreateCommandList")
        };
        let fence: ID3D12Fence = unsafe {
            device
                .CreateFence(0, D3D12_FENCE_FLAG_NONE)
                .expect("CreateFence")
        };

        // SAFETY: the list is open; every resource and descriptor it names
        // stays live through the fence.
        unsafe {
            list.CopyTextureRegion(&subresource(&source), 0, 0, 0, &uploaded(&upload), None);
            list.ResourceBarrier(&[transition(
                &source,
                D3D12_RESOURCE_STATE_COPY_DEST,
                D3D12_RESOURCE_STATE_COPY_SOURCE,
            )]);
            list.CopyTextureRegion(
                &uploaded(&source_readback),
                0,
                0,
                0,
                &subresource(&source),
                None,
            );
            list.ResourceBarrier(&[transition(
                &source,
                D3D12_RESOURCE_STATE_COPY_SOURCE,
                D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
            )]);
            list.SetDescriptorHeaps(&[Some(heap.clone())]);
            list.SetComputeRootSignature(&root);
            list.SetPipelineState(&pso);
            list.SetComputeRoot32BitConstants(0, dwords.len() as u32, dwords.as_ptr().cast(), 0);
            list.Dispatch(1, 1, 1);
            list.ResourceBarrier(&[uav_barrier()]);
            list.ResourceBarrier(&[transition(
                &uav,
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                D3D12_RESOURCE_STATE_COPY_SOURCE,
            )]);
            list.CopyTextureRegion(&uploaded(&readback), 0, 0, 0, &subresource(&uav), None);
            list.Close().expect("Close");
        }

        let command_list: ID3D12CommandList = list.cast().expect("command list");
        // SAFETY: the list is closed and stays live until the fence.
        unsafe {
            queue.ExecuteCommandLists(&[Some(command_list)]);
            queue.Signal(&fence, 1).expect("Signal");
        }
        let started = Instant::now();
        loop {
            // SAFETY: the fence is live; MAX means the device was removed.
            let completed = unsafe { fence.GetCompletedValue() };
            if completed == 1 {
                break;
            }
            assert!(completed != u64::MAX, "device removed");
            assert!(started.elapsed() < Duration::from_secs(10), "fence timeout");
            std::thread::sleep(Duration::from_millis(1));
        }

        let mut uploaded_rows = vec![0f32; WIDTH * HEIGHT];
        map(
            &source_readback,
            Some(D3D12_RANGE {
                Begin: 0,
                End: BYTES,
            }),
            |ptr| {
                for y in 0..HEIGHT {
                    for x in 0..WIDTH {
                        uploaded_rows[y * WIDTH + x] = unsafe {
                            (ptr.add(y * ROW_PITCH + x * 4) as *const f32).read_unaligned()
                        };
                    }
                }
            },
        );
        let source_expected: Vec<f32> = (1..=64).map(|value| value as f32).collect();
        assert_eq!(uploaded_rows, source_expected, "source texture upload");

        let mut actual = vec![0f32; WIDTH * HEIGHT];
        map(
            &readback,
            Some(D3D12_RANGE {
                Begin: 0,
                End: BYTES,
            }),
            |ptr| {
                for y in 0..HEIGHT {
                    for x in 0..WIDTH {
                        // SAFETY: the completed copy initialized these bytes.
                        actual[y * WIDTH + x] = unsafe {
                            (ptr.add(y * ROW_PITCH + x * 4) as *const f32).read_unaligned()
                        };
                    }
                }
            },
        );
        let expected: Vec<f32> = (1..=64).map(|value| value as f32).collect();
        assert_eq!(actual, expected, "UAV readback");
        println!(
            "NATIVE-DISPATCH ok hash={} stage=Cs dispatch=1,1,1 texels={} source=1..64 expected=1..64 readback=1..64 device_removed=false",
            blake3::hash(&container).to_hex(),
            actual.len()
        );
    }
}
