//! Dynamic type-5 copy size from the title's small-block allocator page.
//!
//! The destination of the type-5 copy is a block in a 4 KiB SBA page. The
//! page header at `dest & !0xfff` carries the magic `0x5fc0`; the block cannot
//! cross the next page header, so the usable remainder of the page is the
//! copy length. The zero-descriptor default is `0x100` float4s (`0x1000`
//! bytes) and overruns into the next page and its independent object.
//!
//! The hook is enabled only by `RIPTIDE_DYNAMIC_COPY_SIZE`. The fixed-byte
//! deviation `av-copy-size-8e` stays a separate, off-by-default fallback.

/// Stable identifier used in the log and in evidence.
pub const ID: &str = "av-copy-size-page";
/// The destination load in the type-5 copy routine.
pub const SITE: usize = 0x550e343;
/// Environment variable that enables the dynamic size.
pub const ENV: &str = "RIPTIDE_DYNAMIC_COPY_SIZE";
/// SBA page-header magic, low 16 bits.
pub const SBA_MAGIC: u16 = 0x5fc0;
/// What the change does.
pub const EFFECT: &str = "the type-5 copy stops at the 4 KiB SBA page boundary instead of the zero-descriptor default 0x100 float4s";
/// When the hook can be removed.
pub const REMOVAL: &str = "when the title's resource descriptor carries the destination length, or the SBA block length is exposed";

/// The float4 count from `dest` to the next 4 KiB page boundary.
#[must_use]
pub fn float4s(dest: usize) -> u32 {
    ((0x1000 - (dest & 0xfff)) / 0x10) as u32
}

fn enabled() -> bool {
    std::env::var_os(ENV).is_some()
}

/// Apply the dynamic size to the copy object if the destination is in an SBA
/// page. Returns the size when applied. A non-SBA page is refused and logged.
///
/// # Safety
/// `dest` and `copy_object` must be the mapped title addresses the hook
/// received; the copy object must be writable.
pub unsafe fn apply(dest: usize, copy_object: usize) -> Option<u32> {
    if !enabled() {
        return None;
    }
    let page = dest & !0xfff;
    // SAFETY: the caller names the mapped title page.
    let header = unsafe { std::ptr::read_unaligned(page as *const u64) };
    if (header as u16) != SBA_MAGIC {
        eprintln!(
            "COPY-SIZE refused id={ID} site={SITE:#x} dest={dest:#x} header={header:#x} reason=not-an-sba-page"
        );
        return None;
    }
    let size = float4s(dest);
    // SAFETY: the caller names the mapped, writable copy object.
    let old = unsafe { std::ptr::read_unaligned((copy_object + 0x38) as *const u32) };
    // SAFETY: the copy object is writable and these are its size/count fields.
    unsafe {
        std::ptr::write_unaligned((copy_object + 0x38) as *mut u32, size);
        std::ptr::write_unaligned((copy_object + 0x3c) as *mut u32, 1);
    }
    eprintln!(
        "COPY-SIZE applied id={ID} site={SITE:#x} dest={dest:#x} page={page:#x} size={size:#x} old={old:#x} effect={EFFECT} removal={REMOVAL}"
    );
    Some(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_remainder_is_the_type5_copy_length() {
        assert_eq!(float4s(0xdfa138720), 0x8e);
        assert_eq!(float4s(0xdfa138000), 0x100);
        assert_eq!(float4s(0xdfa139000), 0x100);
    }
}
