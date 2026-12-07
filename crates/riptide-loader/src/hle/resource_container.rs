//! Named deviation: skip the generic hash erase on resource/copy containers.
//!
//! The title's `0x538d330` erase wrapper receives the container in `rcx` and
//! the container's erase table in `rcx+0x18`. The resource/copy containers
//! have a resource vtable (`0x66314a8`/`0x66314b0`/`0x6631250`); their table
//! fields are not hash nodes, so the generic erase at `0x538d410` computes a
//! huge node metadata and underflows. The hook checks the wrapper's container
//! vtable and returns the not-found path without touching the resource
//! container. Real hash-table erases proceed.
//!
//! The module also owns the pure predicates for the allocator bucket guard
//! (#1381): the size-class index math, the bucket mask/slot addressing, and
//! the pool-node validation against the arena span and page signature.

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

/// Identifier for the sentinel guard at the generic erase `0x538d410`.
pub const SENTINEL_GUARD_ID: &str = "hash-sentinel-guard";
/// When the sentinel guard can be removed.
pub const SENTINEL_GUARD_REMOVAL: &str = "when the title's erase path distinguishes a hash bucket head/sentinel from a data node, or the container kind is exposed";
/// The masked end/head marker observed at the fault node.
pub const SENTINEL_MASK: u64 = 0x00ff_ffff_ffff_fff0;

/// Whether the node is outside the table's pool `[begin, end)`.
#[must_use]
pub fn is_foreign_node(node: u64, begin: u64, end: u64) -> bool {
    begin == 0 || end <= begin || node < begin || node >= end
}

/// Whether the node is a bucket head/sentinel rather than a data node.
///
/// Data nodes in one table live in one pool region; their masked link words
/// point back into that region. A sentinel/head carries the `SENTINEL_MASK`
/// (or another non-pool link such as a title-image address). A null link is
/// left to the normal path.
#[must_use]
pub fn is_sentinel_node(node: u64, node0: u64, node8: u64) -> bool {
    let region = node >> 32;
    let link0 = node0 & !0xf;
    let link8 = node8 & !0xf;
    link8 == SENTINEL_MASK
        || (link0 != 0 && (link0 >> 32) != region)
        || (link8 != 0 && (link8 >> 32) != region)
}

/// Whether `vtable` is one of the resource/copy class vtables, relative to the
/// title base.
#[must_use]
pub fn is_resource_vtable(vtable: usize, base: usize) -> bool {
    let rva = vtable.wrapping_sub(base);
    RESOURCE_VTABLES.contains(&rva)
}

/// SBA page magic carried in the low 16 bits of the page header.
pub const ARENA_PAGE_SIGNATURE: u16 = crate::hle::copy_size::SBA_MAGIC;
/// The first two words of an active title arena span.
pub const SPAN_ACTIVE_MARKER: u64 = u64::MAX;
/// Mask that removes the tag bits from a bucket link word.
pub const BUCKET_LINK_MASK: u64 = !0xf;
/// Highest size-class index in the allocator's bucket table.
pub const MAX_BUCKET_CLASS: u64 = 0x3f;

/// The observed span behind a bucket node's `[node+0x10]`.
///
/// The title allocator creates a 0x20-byte span for each block. While the
/// span is active its first two words are `SPAN_ACTIVE_MARKER`; its
/// `[+0x18]` is the data page base, and the page word there carries the SBA
/// magic in its low 16 bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArenaSpan {
    /// `[node+0x10]`, the span header address.
    pub address: u64,
    /// `[span]`, an active span's first marker.
    pub span0: u64,
    /// `[span+8]`, an active span's second marker.
    pub span8: u64,
    /// `[span+0x18]`, the data page base.
    pub page_base: u64,
    /// The word at `page_base`; its low 16 bits carry the page magic.
    pub page_word: u64,
}

/// Size-class index for a requested size: `size >> 4`, clamped to `0x3f`.
#[must_use]
pub fn bucket_class(size: u64) -> u64 {
    (size >> 4).min(MAX_BUCKET_CLASS)
}

/// Whether the free-list table's bucket mask marks `class` as non-empty.
#[must_use]
pub fn bucket_is_set(mask: u64, class: u64) -> bool {
    class <= MAX_BUCKET_CLASS && mask & (1u64 << class) != 0
}

/// Address of the bucket head pointer: `[table + 8 + 8*class]`.
///
/// Out-of-range classes clamp to [`MAX_BUCKET_CLASS`], matching
/// [`bucket_class`].
#[must_use]
pub fn bucket_slot(table: u64, class: u64) -> u64 {
    let class = class.min(MAX_BUCKET_CLASS);
    table.wrapping_add(8).wrapping_add(class.wrapping_mul(8))
}

/// Page base used to read the arena signature word at `pointer`.
#[must_use]
pub fn arena_page_base(pointer: u64) -> u64 {
    pointer & !0xfff
}

/// Whether `page_base` is aligned and its word carries the SBA magic.
#[must_use]
pub fn is_arena_page(page_base: u64, page_word: u64) -> bool {
    page_base != 0
        && arena_page_base(page_base) == page_base
        && (page_word as u16) == ARENA_PAGE_SIGNATURE
}

/// Whether the span is active and describes a page that contains `node`.
#[must_use]
pub fn is_active_span(node: u64, span: ArenaSpan) -> bool {
    span.address != 0
        && span.span0 == SPAN_ACTIVE_MARKER
        && span.span8 == SPAN_ACTIVE_MARKER
        && is_arena_page(span.page_base, span.page_word)
        && node >= span.page_base
        && node - span.page_base < 0x1000
}

/// Whether `link` is a null terminator or points into `[begin, end)`.
#[must_use]
pub fn is_arena_link(link: u64, begin: u64, end: u64) -> bool {
    begin != 0 && end > begin && (link == 0 || (begin..end).contains(&link))
}

/// Whether a bucket node belongs to the allocator pool.
///
/// The span behind `[node+0x10]` must be active (`[span]` and `[span+8]` are
/// `SPAN_ACTIVE_MARKER`), its `[span+0x18]` page base must be aligned and
/// inside the arena, the page word's low 16 bits must carry
/// `ARENA_PAGE_SIGNATURE`, and the node must lie in that 4 KiB page. The span
/// address and page base, like the node, must be inside the arena. The masked
/// node links are null or inside the same arena.
///
/// The caller must establish that the node, its links, the span and the page
/// word are readable before calling; this predicate reads no memory.
#[must_use]
pub fn is_valid_bucket_node(
    node: u64,
    link0: u64,
    link8: u64,
    span: ArenaSpan,
    begin: u64,
    end: u64,
) -> bool {
    begin != 0
        && end > begin
        && (begin..end).contains(&node)
        && (begin..end).contains(&span.address)
        && (begin..end).contains(&span.page_base)
        && is_active_span(node, span)
        && is_arena_link(link0 & BUCKET_LINK_MASK, begin, end)
        && is_arena_link(link8 & BUCKET_LINK_MASK, begin, end)
}

#[cfg(test)]
mod tests {
    use super::*;

    const POOL_BEGIN: u64 = 0xdf94_7d000;
    const POOL_END: u64 = 0xdf94_90000;
    const NODE: u64 = 0xdf94_7f010;
    const PAGE: u64 = 0xdf94_7f000;

    fn active_span() -> ArenaSpan {
        ArenaSpan {
            address: 0xdf94_7d450,
            span0: SPAN_ACTIVE_MARKER,
            span8: SPAN_ACTIVE_MARKER,
            page_base: PAGE,
            page_word: 0x1e82_003e_5fc0,
        }
    }

    fn valid_node(link0: u64, link8: u64, span: ArenaSpan) -> bool {
        is_valid_bucket_node(NODE, link0, link8, span, POOL_BEGIN, POOL_END)
    }

    #[test]
    fn a_bucket_head_is_not_a_data_node() {
        // The fault node: title-image n0 and the mask n8.
        assert!(is_sentinel_node(
            0xdf9ff0fe0,
            0x7ffeb84e01b7,
            0x00ffffffffffffff
        ));
        // Observed type-5 data nodes: links stay in the node's pool region.
        assert!(!is_sentinel_node(0xdf947f010, 0xdf947e465, 0xdf947e464));
        // A null link is left to the normal path.
        assert!(!is_sentinel_node(0xdf947f010, 0, 0));
        // The fault node is foreign: the out struct's begin was 0.
        assert!(is_foreign_node(0xdf983cc40, 0, 0xdfa130f70));
        assert!(!is_foreign_node(0xdf983cc40, 0xdf983c000, 0xdf983d000));
    }

    #[test]
    fn only_the_resource_vtables_are_classified() {
        let base = 0x7ff8_0000_0000;
        assert!(is_resource_vtable(base + 0x66314a8, base));
        assert!(is_resource_vtable(base + 0x66314b0, base));
        assert!(is_resource_vtable(base + 0x6631250, base));
        assert!(!is_resource_vtable(base + 0x658da80, base));
        assert!(!is_resource_vtable(0xdfa138720, base));
    }

    #[test]
    fn the_class_shifts_by_four_bits_and_clamps_at_the_last_bucket() {
        assert_eq!(bucket_class(0), 0);
        assert_eq!(bucket_class(0xf), 0);
        assert_eq!(bucket_class(0x10), 1);
        assert_eq!(bucket_class(0x3f0), 0x3f);
        assert_eq!(bucket_class(0x3f8), 0x3f);
        assert_eq!(bucket_class(0x400), 0x3f);
        assert_eq!(bucket_class(u64::MAX), 0x3f);
    }

    #[test]
    fn bucket_slot_starts_after_the_mask_word() {
        let table = 0x1_0000_0000;
        assert_eq!(bucket_slot(table, 0), table + 8);
        assert_eq!(bucket_slot(table, 1), table + 0x10);
        assert_eq!(bucket_slot(table, 0x3f), table + 8 + 0x3f * 8);
        assert_eq!(bucket_slot(table, 64), bucket_slot(table, 0x3f));
    }

    #[test]
    fn the_bucket_mask_names_only_live_classes() {
        let mask = (1u64 << 0) | (1u64 << 3) | (1u64 << 0x3f);
        assert!(bucket_is_set(mask, 0));
        assert!(bucket_is_set(mask, 3));
        assert!(bucket_is_set(mask, 0x3f));
        assert!(!bucket_is_set(mask, 1));
        assert!(!bucket_is_set(mask, 64));
    }

    #[test]
    fn a_pool_node_with_an_active_span_on_a_signed_page_is_valid() {
        assert!(valid_node(0xdf94_7e465, 0xdf94_7e464, active_span()));
    }

    #[test]
    fn a_page_without_the_arena_magic_is_foreign() {
        let span = ArenaSpan {
            page_word: 0x1e82_003e_0000,
            ..active_span()
        };
        assert!(!valid_node(0xdf94_7e465, 0xdf94_7e464, span));
    }

    #[test]
    fn either_inactive_span_marker_is_foreign() {
        let span0 = ArenaSpan {
            span0: 0,
            ..active_span()
        };
        assert!(!valid_node(0xdf94_7e465, 0xdf94_7e464, span0));
        let span8 = ArenaSpan {
            span8: 0,
            ..active_span()
        };
        assert!(!valid_node(0xdf94_7e465, 0xdf94_7e464, span8));
    }

    #[test]
    fn a_host_pointer_span_is_foreign() {
        let span = ArenaSpan {
            address: 0x7ffa_1234_0000,
            ..active_span()
        };
        assert!(!valid_node(0xdf94_7e465, 0xdf94_7e464, span));
    }

    #[test]
    fn a_zero_span_is_foreign() {
        let span = ArenaSpan {
            address: 0,
            span0: 0,
            span8: 0,
            page_base: 0,
            page_word: 0,
        };
        assert!(!valid_node(0xdf94_7e465, 0xdf94_7e464, span));
        let zero_address = ArenaSpan {
            address: 0,
            ..active_span()
        };
        assert!(!is_active_span(NODE, zero_address));
    }

    #[test]
    fn a_span_page_outside_the_arena_region_is_foreign() {
        let begin = PAGE + 0x100;
        let end = PAGE + 0x1000;
        let span = ArenaSpan {
            address: PAGE + 0x300,
            ..active_span()
        };
        let node = PAGE + 0x200;
        assert!(is_active_span(node, span));
        assert!(!is_valid_bucket_node(node, 0, 0, span, begin, end));
    }

    #[test]
    fn an_unaligned_span_page_is_foreign() {
        let span = ArenaSpan {
            page_base: PAGE + 0x10,
            ..active_span()
        };
        assert!(!valid_node(0xdf94_7e465, 0xdf94_7e464, span));
    }

    #[test]
    fn a_node_outside_the_span_page_is_foreign() {
        assert!(is_valid_bucket_node(
            PAGE + 0xff0,
            0,
            0,
            active_span(),
            POOL_BEGIN,
            POOL_END
        ));
        assert!(!is_valid_bucket_node(
            PAGE - 0x10,
            0,
            0,
            active_span(),
            POOL_BEGIN,
            POOL_END
        ));
        assert!(!is_valid_bucket_node(
            PAGE + 0x1000,
            0,
            0,
            active_span(),
            POOL_BEGIN,
            POOL_END
        ));
    }

    #[test]
    fn a_node_outside_the_arena_region_is_foreign() {
        let begin = PAGE;
        let end = PAGE + 0x800;
        let span = ArenaSpan {
            address: PAGE + 0x40,
            ..active_span()
        };
        let node = PAGE + 0x900;
        assert!(is_active_span(node, span));
        assert!(!is_valid_bucket_node(node, 0, 0, span, begin, end));
    }

    #[test]
    fn the_arena_word_is_read_at_the_page_base() {
        let page = 0x1_0000_1000;
        assert_eq!(arena_page_base(page), page);
        assert_eq!(arena_page_base(page + 0xfff), page);
        assert_eq!(arena_page_base(page + 0x1000), page + 0x1000);
    }

    #[test]
    fn the_page_check_keeps_the_header_flags() {
        assert!(is_arena_page(PAGE, 0x3908_0002_5fc0));
        assert!(is_arena_page(PAGE, 0x1e82_003e_5fc0));
        assert!(!is_arena_page(PAGE, 0x3908_0002_0000));
        assert!(!is_arena_page(PAGE + 0x10, 0x3908_0002_5fc0));
        assert!(!is_arena_page(0, 0x3908_0002_5fc0));
    }

    #[test]
    fn a_null_link_is_a_terminator_inside_a_region() {
        assert!(is_arena_link(0, POOL_BEGIN, POOL_END));
        assert!(!is_arena_link(0, 0, 0));
        assert!(!is_arena_link(1, 0, 0));
    }

    #[test]
    fn a_link_outside_the_arena_region_is_foreign() {
        let host_pointer = 0x7ffa_1234_0000;
        assert!(!valid_node(host_pointer, 0, active_span()));
        assert!(!valid_node(0, host_pointer, active_span()));
        assert!(!valid_node(POOL_END, 0, active_span()));
        assert!(!valid_node(0, POOL_BEGIN - 0x10, active_span()));
        assert!(!valid_node((POOL_BEGIN - 0x10) | 0xf, 0, active_span()));
    }

    #[test]
    fn a_link_at_the_region_begin_is_valid() {
        assert!(valid_node(POOL_BEGIN, POOL_BEGIN, active_span()));
    }

    #[test]
    fn tagged_null_links_are_valid() {
        assert!(valid_node(0x7, 0xf, active_span()));
    }

    #[test]
    fn an_empty_region_is_foreign() {
        assert!(!is_valid_bucket_node(
            NODE,
            0,
            0,
            active_span(),
            0,
            POOL_END
        ));
        assert!(!is_valid_bucket_node(
            NODE,
            0,
            0,
            active_span(),
            POOL_BEGIN,
            POOL_BEGIN
        ));
    }
}
