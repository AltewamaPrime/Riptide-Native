//! Named deviation: skip the generic hash erase on resource/copy containers.
//!
//! The title's `0x538d330` erase wrapper receives the container in `rcx` and
//! the container's erase table in `rcx+0x18`. The resource/copy containers
//! have a resource vtable (`0x66314a8`/`0x66314b0`/`0x6631250`); their table
//! fields are not hash nodes, so the generic erase at `0x538d410` computes a
//! huge node metadata and underflows. The hook checks the wrapper's container
//! vtable and returns the not-found path without touching the resource
//! container. Real hash-table erases proceed.

/// Stable identifier used in the log and in evidence.
pub const ID: &str = "resource-container-class-mismatch";
/// The erase wrapper entry that receives the container in rcx.
pub const SITE: usize = 0x538d330;
/// The wrapper prologue bytes.
pub const ORIGINAL: &[u8] = &[
    0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x68,
];
/// The resource/copy class vtables.
pub const RESOURCE_VTABLES: &[usize] = &[0x66314a8, 0x66314b0, 0x6631250];
/// When the deviation can be removed.
pub const REMOVAL: &str = "when the title's erase path distinguishes container classes, or the HLE resource/command exposes the container kind";

/// Whether `vtable` is one of the resource/copy class vtables, relative to the
/// title base.
#[must_use]
pub fn is_resource_vtable(vtable: usize, base: usize) -> bool {
    let rva = vtable.wrapping_sub(base);
    RESOURCE_VTABLES.contains(&rva)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_resource_vtables_are_classified() {
        let base = 0x7ff8_0000_0000;
        assert!(is_resource_vtable(base + 0x66314a8, base));
        assert!(is_resource_vtable(base + 0x66314b0, base));
        assert!(is_resource_vtable(base + 0x6631250, base));
        assert!(!is_resource_vtable(base + 0x658da80, base));
        assert!(!is_resource_vtable(0xdfa138720, base));
    }
}
