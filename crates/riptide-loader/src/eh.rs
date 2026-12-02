//! Decoding for the MSVC C++ exception record a title throws.
//!
//! `RaiseException(0xe06d7363)` carries three arguments: the EH magic
//! (`0x19930520`), the thrown object, and the `_ThrowInfo` for its type. The
//! throw info is image-relative, so the type name is recoverable even without
//! symbols. This module only reads; it never changes the exception or the
//! process.

use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleFileNameW, GetModuleHandleExW,
};
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_GUARD, PAGE_NOACCESS, VirtualQuery,
};

/// The MSVC C++ exception code raised by `_CxxThrowException`.
pub const CPP_EXCEPTION: u32 = 0xe06d_7363;
/// The EH magic in `ExceptionInformation[0]` for a C++ throw.
pub const EH_MAGIC: usize = 0x1993_0520;

/// A module that owns an address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleRef {
    pub name: String,
    pub base: usize,
    pub rva: usize,
}

impl ModuleRef {
    pub fn describe(&self) -> String {
        format!("{}+0x{:x}", self.name, self.rva)
    }
}

/// The module that contains `address`, if any.
pub fn module_of(address: usize) -> Option<ModuleRef> {
    if address == 0 {
        return None;
    }
    let mut module = std::ptr::null_mut();
    // SAFETY: `GetModuleHandleExW` with FROM_ADDRESS only maps the address back
    // to its image and takes no reference we must release.
    let ok = unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            address as *const u16,
            &mut module,
        )
    };
    if ok == 0 || module.is_null() {
        return None;
    }
    let mut buffer = [0u16; 260];
    // SAFETY: our buffer has room for the path the system writes.
    let len = unsafe { GetModuleFileNameW(module, buffer.as_mut_ptr(), buffer.len() as u32) };
    let name = if len == 0 {
        "?".to_string()
    } else {
        String::from_utf16_lossy(&buffer[..len as usize])
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or("?")
            .to_owned()
    };
    let base = module as usize;
    Some(ModuleRef {
        name,
        base,
        rva: address.wrapping_sub(base),
    })
}

fn readable(address: usize, len: usize) -> bool {
    let Some(end) = address.checked_add(len) else {
        return false;
    };
    let mut cursor = address;
    while cursor < end {
        let mut info = std::mem::MaybeUninit::<MEMORY_BASIC_INFORMATION>::zeroed();
        // SAFETY: `VirtualQuery` fills the struct it is given.
        let got = unsafe {
            VirtualQuery(
                cursor as *const _,
                info.as_mut_ptr(),
                std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        if got == 0 {
            return false;
        }
        // SAFETY: a nonzero return means the struct was filled.
        let info = unsafe { info.assume_init() };
        if info.State != MEM_COMMIT
            || info.Protect & (PAGE_GUARD | PAGE_NOACCESS) != 0
            || info.RegionSize == 0
        {
            return false;
        }
        let region_end = (info.BaseAddress as usize).wrapping_add(info.RegionSize);
        if region_end <= cursor {
            return false;
        }
        cursor = region_end;
    }
    true
}

fn read_u64(address: usize) -> Option<u64> {
    if !readable(address, 8) {
        return None;
    }
    // SAFETY: readable checked the range.
    Some(unsafe { std::ptr::read_unaligned(address as *const u64) })
}

fn read_u32(address: usize) -> Option<u32> {
    if !readable(address, 4) {
        return None;
    }
    // SAFETY: readable checked the range.
    Some(unsafe { std::ptr::read_unaligned(address as *const u32) })
}

fn read_i32(address: usize) -> Option<i32> {
    read_u32(address).map(|value| value as i32)
}

fn read_cstr(address: usize, max: usize) -> Option<String> {
    let mut bytes = Vec::new();
    for index in 0..max {
        let at = address.wrapping_add(index);
        if !readable(at, 1) {
            break;
        }
        // SAFETY: readable checked the byte.
        let byte = unsafe { std::ptr::read_unaligned(at as *const u8) };
        if byte == 0 {
            return Some(String::from_utf8_lossy(&bytes).into_owned());
        }
        bytes.push(byte);
    }
    if bytes.is_empty() {
        None
    } else {
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }
}

/// Reads a NUL-terminated ANSI string, at most `max` bytes.
pub fn read_ansi(address: usize, max: usize) -> Option<String> {
    read_cstr(address, max.min(2048))
}

/// Reads a NUL-terminated UTF-16 string, at most `max` bytes.
pub fn read_wide(address: usize, max: usize) -> Option<String> {
    let units = (max / 2).clamp(1, 1024);
    let mut text = String::new();
    for index in 0..units {
        let at = address.wrapping_add(index * 2);
        if !readable(at, 2) {
            break;
        }
        // SAFETY: readable checked the unit.
        let unit = unsafe { std::ptr::read_unaligned(at as *const u16) };
        if unit == 0 {
            return Some(text);
        }
        text.push(char::from_u32(unit as u32).unwrap_or('\u{fffd}'));
    }
    if text.is_empty() { None } else { Some(text) }
}

/// The type information in a `_ThrowInfo`.
#[derive(Debug, Clone)]
pub struct CppThrow {
    pub magic: usize,
    pub object: usize,
    pub throw_info: usize,
    /// The mangled type name, for example `.?AV_com_error@@`.
    pub type_name: Option<String>,
    /// The type name with the mangling removed, for example `_com_error`.
    pub pretty_type: Option<String>,
    /// The image that owns the throw info.
    pub image: Option<String>,
    /// The module that owns the object's first word, when it is a vtable.
    pub first_word_module: Option<String>,
    /// The first six words of the object.
    pub words: Vec<u64>,
    pub payload: Payload,
}

/// What the thrown object looks like once the type is known.
#[derive(Debug, Clone)]
pub enum Payload {
    ComError {
        hresult: i32,
    },
    SystemError {
        message: Option<String>,
        code: Option<i32>,
        category: Option<usize>,
    },
    Scalar(i32),
    None,
}

/// Decodes a thrown object and its `_ThrowInfo`.
pub fn decode(object: usize, throw_info: usize) -> Option<CppThrow> {
    if object == 0 || throw_info == 0 {
        return None;
    }
    let image = module_of(throw_info);
    let image_base = image.as_ref().map_or(throw_info, |image| image.base);
    let type_name = type_name(image_base, throw_info);
    let pretty_type = type_name.as_deref().map(pretty_name);

    let mut words = Vec::new();
    for index in 0..6 {
        match read_u64(object.wrapping_add(index * 8)) {
            Some(word) => words.push(word),
            None => break,
        }
    }
    let first_word_module = words
        .first()
        .and_then(|word| module_of(*word as usize))
        .map(|module| module.describe());

    let payload = match (type_name.as_deref(), pretty_type.as_deref()) {
        (_, Some(name)) if name.contains("com_error") => Payload::ComError {
            hresult: com_error_hresult(object, &words),
        },
        (_, Some(name)) if name.contains("system_error") || name.contains("runtime_error") => {
            Payload::SystemError {
                message: system_error_message(object),
                code: read_i32(object.wrapping_add(40)),
                category: read_u64(object.wrapping_add(48)).map(|value| value as usize),
            }
        }
        (Some(name), _) if !name.contains("?AV") && !name.contains("?AU") => {
            Payload::Scalar(read_i32(object).unwrap_or(0))
        }
        _ => Payload::None,
    };

    Some(CppThrow {
        magic: EH_MAGIC,
        object,
        throw_info,
        type_name,
        pretty_type,
        image: image.map(|image| image.describe()),
        first_word_module,
        words,
        payload,
    })
}

/// Reads the first catchable type's name from a `_ThrowInfo`.
pub fn type_name(image_base: usize, throw_info: usize) -> Option<String> {
    let catchable_array_rva = read_i32(throw_info.wrapping_add(12))?;
    let catchable_array = image_base.wrapping_add(catchable_array_rva as usize);
    let count = read_i32(catchable_array)?;
    if count <= 0 {
        return None;
    }
    let catchable_rva = read_i32(catchable_array.wrapping_add(4))?;
    let catchable = image_base.wrapping_add(catchable_rva as usize);
    let descriptor_rva = read_i32(catchable.wrapping_add(4))?;
    let descriptor = image_base.wrapping_add(descriptor_rva as usize);
    // `_TypeDescriptor` is a 16-byte header followed by the mangled name.
    read_cstr(descriptor.wrapping_add(16), 512)
}

fn com_error_hresult(object: usize, words: &[u64]) -> i32 {
    let first = read_i32(object).unwrap_or(0);
    if first as u32 & 0x8000_0000 != 0 {
        return first;
    }
    for word in words {
        let candidate = *word as u32 as i32;
        if (candidate as u32) & 0x8000_0000 != 0 {
            return candidate;
        }
    }
    first
}

/// Reads the `what()` string of a `std::system_error`/`runtime_error` object.
///
/// MSVC layout: vtable, `std::string` (16-byte buffer, size, capacity), then
/// the `std::error_code` of `_System_error`.
fn system_error_message(object: usize) -> Option<String> {
    let size = read_u64(object.wrapping_add(24))? as usize;
    let capacity = read_u64(object.wrapping_add(32))? as usize;
    let data = if capacity >= 16 {
        read_u64(object.wrapping_add(8))? as usize
    } else {
        object.wrapping_add(8)
    };
    read_ansi(data, size.clamp(1, 1024))
}

/// Turns `. ?AVsystem_error@std@@` into `std::system_error`.
pub fn pretty_name(mangled: &str) -> String {
    let mut rest = mangled.trim_start_matches('.');
    for prefix in ["?AV", "?AU", "?AW4"] {
        if let Some(after) = rest.strip_prefix(prefix) {
            rest = after;
            break;
        }
    }
    let rest = rest.split("@@").next().unwrap_or(rest);
    let parts: Vec<&str> = rest.split('@').filter(|part| !part.is_empty()).collect();
    if parts.len() > 1 {
        parts.iter().rev().copied().collect::<Vec<_>>().join("::")
    } else {
        rest.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put_u32(buffer: &mut [u8], at: usize, value: u32) {
        buffer[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    #[test]
    fn decodes_a_synthetic_throw_info() {
        let mut buffer = vec![0u8; 0x200];
        // ThrowInfo at 0: pCatchableTypeArray RVA 0x20.
        put_u32(&mut buffer, 0x0c, 0x20);
        // CatchableTypeArray at 0x20: one entry, RVA 0x40.
        put_u32(&mut buffer, 0x20, 1);
        put_u32(&mut buffer, 0x24, 0x40);
        // CatchableType at 0x40: pType RVA 0x60.
        put_u32(&mut buffer, 0x44, 0x60);
        // TypeDescriptor at 0x60: 16-byte header, then the mangled name.
        let name = b".?AV_com_error@@\0";
        buffer[0x70..0x70 + name.len()].copy_from_slice(name);
        let base = buffer.as_ptr() as usize;
        assert_eq!(type_name(base, base).as_deref(), Some(".?AV_com_error@@"));
        assert_eq!(pretty_name(".?AV_com_error@@"), "_com_error");
        assert_eq!(pretty_name(".?AVsystem_error@std@@"), "std::system_error");
        assert_eq!(
            pretty_name(".?AVfilesystem_error@filesystem@std@@"),
            "std::filesystem::filesystem_error"
        );
    }

    #[test]
    fn module_lookup_names_a_known_image() {
        let function: fn() = module_lookup_names_a_known_image;
        let here = module_of(function as usize).expect("the test binary is a module");
        assert!(here.name.to_ascii_lowercase().ends_with(".exe"));
        assert!(here.base > 0);
    }

    #[test]
    fn unreadable_addresses_are_refused() {
        assert!(read_ansi(0x10, 16).is_none());
    }
}
