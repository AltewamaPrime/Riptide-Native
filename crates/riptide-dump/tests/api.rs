//! Public API reachability for the types `PageDirectory` exposes.

use riptide_dump::{LineCounts, PageDirectory};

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
