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

use windows_sys::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};

use super::{HleExport, HleModule};

pub const S_OK: i32 = 0;
pub const E_INVALIDARG: i32 = 0x8007_0057_u32 as i32;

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

pub fn module() -> HleModule {
    HleModule {
        dlls: &["d3d12_xs.dll"],
        exports: vec![HleExport {
            name: "D3D12ConfigureVirtualMemoryX",
            address: configure_virtual_memory as *const () as usize,
        }],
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
