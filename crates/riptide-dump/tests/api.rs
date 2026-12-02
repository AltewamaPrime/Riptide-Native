//! Public API reachability for the types `PageDirectory` exposes.

use riptide_dump::{
    LineCounts, MARK_BOTTOM_LEVEL, MARK_COMPACTED, MARK_PACKED, MARK_REHYDRATED, NODE_BYTES, PAGE,
    PageDirectory,
};

#[test]
fn line_counts_is_nameable_by_consumers() {
    let directory = PageDirectory::default();
    let counts: LineCounts = directory.counts();
    assert_eq!(counts, LineCounts::default());
}

#[test]
fn line_counts_fields_are_public() {
    let counts = LineCounts {
        pages: 1,
        ..LineCounts::default()
    };
    assert_eq!(counts.pages, 1);
}

#[test]
fn header_constants_are_nameable_by_consumers() {
    assert_eq!(NODE_BYTES, 64);
    assert_eq!(MARK_BOTTOM_LEVEL, 0x8000);
    assert_eq!(MARK_COMPACTED, 0x0004);
    assert_eq!(MARK_REHYDRATED, 0x0002);
    assert_eq!(MARK_PACKED, 0x0100);
}

#[test]
fn page_size_is_nameable_by_consumers() {
    assert_eq!(PAGE, 64 * 1024);
}
