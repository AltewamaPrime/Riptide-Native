//! Console `RegisterPagePool` (device method `0x250`) page-pool table.
//!
//! The translator (public-v082 `70fb13b`, GPL-3.0-or-later, `resource.rs`)
//! validates only `out`, `pages != 0` and 64 KiB alignment, records
//! `(address, pages)`, writes a 1-based handle and returns `S_OK`. Its
//! `create_at_address` never consults the table. This port records the same
//! fields, but also requires the whole range to lie in a modeled GPU VA space
//! and the placed-resource path uses the table for 40-bit placements. A pool
//! outside the model fails here instead of at the title's later assert.

use std::sync::{Mutex, OnceLock};

/// Console page size used by `RegisterPagePool`.
pub const PAGE_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PagePool {
    pub base: u64,
    pub pages: u32,
    pub bytes: u64,
    pub alignment: u64,
    /// Modeled GPU VA width that wholly contains the range (32/40/44..47).
    pub bits: u16,
}

impl PagePool {
    pub fn contains(&self, address: u64) -> bool {
        address >= self.base && address - self.base < self.bytes
    }

    pub fn end(&self) -> u64 {
        self.base + self.bytes
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RegisterError {
    ZeroPages,
    Alignment,
    Overflow,
    OutsideModeledRange,
    Overlap,
}

impl std::fmt::Display for RegisterError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ZeroPages => formatter.write_str("zero pages"),
            Self::Alignment => formatter.write_str("address is not 64 KiB aligned"),
            Self::Overflow => formatter.write_str("page count overflows the address"),
            Self::OutsideModeledRange => formatter.write_str("range is outside the modeled VA"),
            Self::Overlap => formatter.write_str("range overlaps a live page pool"),
        }
    }
}

impl std::error::Error for RegisterError {}

static POOLS: OnceLock<Mutex<Vec<Option<PagePool>>>> = OnceLock::new();

fn pools() -> &'static Mutex<Vec<Option<PagePool>>> {
    POOLS.get_or_init(|| Mutex::new(Vec::new()))
}

/// Record a pool and return its 1-based handle (the value written to `out`).
pub fn register(base: u64, pages: u32) -> Result<usize, RegisterError> {
    if pages == 0 {
        return Err(RegisterError::ZeroPages);
    }
    if !base.is_multiple_of(PAGE_BYTES) {
        return Err(RegisterError::Alignment);
    }
    let bytes = u64::from(pages)
        .checked_mul(PAGE_BYTES)
        .ok_or(RegisterError::Overflow)?;
    let end = base.checked_add(bytes).ok_or(RegisterError::Overflow)?;
    let bits =
        crate::hle::xmem::modeled_range(base, end).ok_or(RegisterError::OutsideModeledRange)?;
    let mut pools = pools().lock().unwrap_or_else(|error| error.into_inner());
    if pools
        .iter()
        .flatten()
        .any(|pool| base < pool.end() && pool.base < end)
    {
        return Err(RegisterError::Overlap);
    }
    pools.push(Some(PagePool {
        base,
        pages,
        bytes,
        alignment: PAGE_BYTES,
        bits,
    }));
    Ok(pools.len())
}

/// Drop a pool by its 1-based handle.
pub fn unregister(handle: usize) -> bool {
    match pools()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get_mut(handle.wrapping_sub(1))
    {
        Some(pool @ Some(_)) => {
            *pool = None;
            true
        }
        _ => false,
    }
}

/// The live pool by its 1-based handle.
pub fn get(handle: usize) -> Option<PagePool> {
    pools()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(handle.wrapping_sub(1))
        .copied()
        .flatten()
}

/// The live pool whose exclusive end is exactly `address`. Diagnostic only:
/// the placement probe allows this one boundary address for a single run.
pub fn ending_at(address: u64) -> Option<(usize, PagePool)> {
    pools()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .iter()
        .enumerate()
        .find_map(|(index, pool)| {
            pool.as_ref()
                .filter(|pool| pool.end() == address)
                .map(|pool| (index + 1, *pool))
        })
}

/// The live pool that contains `address`, with its 1-based handle.
pub fn containing(address: u64) -> Option<(usize, PagePool)> {
    pools()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .iter()
        .enumerate()
        .find_map(|(index, pool)| {
            pool.as_ref()
                .filter(|pool| pool.contains(address))
                .map(|pool| (index + 1, *pool))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_a_40_bit_pool_with_the_translator_fields() {
        let handle = register(1 << 32, 0x185c0).expect("40-bit pool");
        let pool = get(handle).expect("live pool");
        assert_eq!(pool.base, 1 << 32);
        assert_eq!(pool.pages, 0x185c0);
        assert_eq!(pool.bytes, 0x185c0 * PAGE_BYTES);
        assert_eq!(pool.end(), (1 << 32) + 0x185c0 * PAGE_BYTES);
        assert_eq!(pool.alignment, PAGE_BYTES);
        assert_eq!(pool.bits, 40);
        assert!(pool.contains(1 << 32));
        assert!(!pool.contains(pool.end()));
        assert_eq!(containing(1 << 32).map(|(handle, _)| handle), Some(handle));
        assert!(unregister(handle));
        assert!(get(handle).is_none());
        assert!(containing(1 << 32).is_none());
    }

    #[test]
    fn registers_the_32_bit_range_and_rejects_bad_ranges() {
        let handle = register(0, 1).expect("32-bit pool");
        assert_eq!(get(handle).expect("pool").bits, 32);
        assert!(unregister(handle));

        assert_eq!(register(1 << 32, 0), Err(RegisterError::ZeroPages));
        assert_eq!(register((1 << 32) + 1, 1), Err(RegisterError::Alignment));
        assert_eq!(
            register((1 << 47) - PAGE_BYTES, 2),
            Err(RegisterError::OutsideModeledRange)
        );
        assert_eq!(
            register(u64::MAX - PAGE_BYTES + 1, 1),
            Err(RegisterError::Overflow)
        );
    }

    #[test]
    fn the_pool_end_is_exclusive() {
        // The title's own pool: base 0xe1c800000, 99776 pages, end 0xfa2400000.
        // The reference never reads its page-pool table (`create_at_address`
        // accepts any nonzero address), so the range is the page count's own:
        // [base, base + pages * 64 KiB). The last byte is inside; the end is
        // the next page and is named, not accepted.
        let base = 0xe1c8_00000;
        let pages = 99_776;
        let handle = register(base, pages).expect("title pool");
        let pool = get(handle).expect("live pool");
        assert_eq!(pool.end(), 0xfa24_00000);
        assert!(
            containing(pool.end() - 1).is_some(),
            "the last byte is inside"
        );
        assert!(containing(pool.end()).is_none(), "the end is the next page");
        assert!(
            containing(pool.end() + 1).is_none(),
            "past the end is outside"
        );
        assert!(unregister(handle));
    }

    #[test]
    fn only_the_exact_pool_end_is_found_by_ending_at() {
        let base = 0x3_0000_0000;
        let handle = register(base, 2).expect("pool");
        let end = get(handle).expect("live pool").end();
        assert_eq!(ending_at(end).map(|(handle, _)| handle), Some(handle));
        assert!(ending_at(end - 1).is_none());
        assert!(ending_at(end + 1).is_none());
        assert!(unregister(handle));
    }

    #[test]
    fn an_unregistered_handle_cannot_be_reused() {
        let handle = register(1 << 46, 1).expect("pool");
        assert!(unregister(handle));
        assert!(!unregister(handle));
        assert!(!unregister(0));
        assert!(!unregister(usize::MAX));
    }

    #[test]
    fn duplicate_and_overlapping_live_pools_are_rejected_atomically() {
        let base = 1 << 45;
        let first = register(base, 2).expect("first pool");
        assert_eq!(register(base, 2), Err(RegisterError::Overlap));
        assert_eq!(register(base + PAGE_BYTES, 1), Err(RegisterError::Overlap));
        let adjacent = register(base + 2 * PAGE_BYTES, 1).expect("adjacent pool");
        assert_eq!(get(first).expect("first remains").base, base);
        assert_eq!(
            get(adjacent).expect("adjacent remains").base,
            base + 2 * PAGE_BYTES
        );
        assert!(unregister(adjacent));
        assert!(unregister(first));
        assert!(register(base, 2).is_ok_and(|handle| {
            let pool = get(handle).expect("re-registered pool");
            pool.base == base && pool.pages == 2 && unregister(handle)
        }));
    }
}
