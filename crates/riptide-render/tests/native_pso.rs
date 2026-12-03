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
