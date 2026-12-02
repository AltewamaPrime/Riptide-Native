//! Budget conformance for every `BudgetResource` and every growable path.
//!
//! These tests are deliberately table-driven where the operation is a simple
//! counter, and explicit where the operation needs a mapped resource. Each
//! rejection must be atomic: the named error and unchanged `usage()` are both
//! asserted.

use std::io::{self, Write};

use riptide_mem::{
    AddressSpace, BudgetResource, Directory, DirectoryBuildError, MAX_PAGE_INDEX, MemError,
    MemoryBudget, PAGE_SIZE,
};

fn small_budget() -> MemoryBudget {
    let mut budget = MemoryBudget::low_memory();
    budget.physical_pages = 2;
    budget.alias_pages = 1;
    budget.staging_bytes = 3;
    budget.shader_directory_entries = 3;
    budget
}

fn expect_budget<T>(
    result: Result<T, MemError>,
    resource: BudgetResource,
    requested: u64,
    in_use: u64,
    cap: u64,
) -> MemError {
    match result {
        Err(error) => {
            assert_eq!(
                error,
                MemError::BudgetExceeded {
                    resource,
                    requested,
                    in_use,
                    cap,
                }
            );
            error
        }
        Ok(_) => panic!("expected {resource} budget rejection"),
    }
}

#[test]
fn counter_resources_reject_the_next_unit_atomically() {
    let cases = [
        (
            BudgetResource::StagingBytes,
            AddressSpace::reserve_staging as fn(&mut AddressSpace, u64) -> Result<(), MemError>,
        ),
        (
            BudgetResource::ShaderDirectoryEntries,
            AddressSpace::reserve_directory_entries
                as fn(&mut AddressSpace, u64) -> Result<(), MemError>,
        ),
    ];

    for (resource, reserve) in cases {
        let mut budget = small_budget();
        budget.staging_bytes = 3;
        budget.shader_directory_entries = 3;
        let mut space = AddressSpace::with_budget(budget);
        reserve(&mut space, 2).unwrap();
        let before = space.usage();

        expect_budget(reserve(&mut space, 2), resource, 2, 2, 3);
        assert_eq!(space.usage(), before, "{resource}: rejection changed usage");

        reserve(&mut space, 1).unwrap();
        let full = space.usage();
        expect_budget(reserve(&mut space, 1), resource, 1, 3, 3);
        assert_eq!(
            space.usage(),
            full,
            "{resource}: full rejection changed usage"
        );
    }
}

#[test]
fn physical_pages_reject_the_next_page_atomically() {
    let mut budget = small_budget();
    budget.physical_pages = 2;
    let mut space = AddressSpace::with_budget(budget);

    let before = space.usage();
    expect_budget(
        space.allocate_physical(3),
        BudgetResource::PhysicalPages,
        3,
        0,
        2,
    );
    assert_eq!(space.usage(), before);

    space.allocate_physical(2).unwrap();
    let before = space.usage();
    expect_budget(
        space.allocate_physical(1),
        BudgetResource::PhysicalPages,
        1,
        2,
        2,
    );
    assert_eq!(space.usage(), before);
}

#[test]
fn alias_pages_charge_only_duplicates_and_reject_atomically() {
    let mut budget = small_budget();
    budget.physical_pages = 2;
    budget.alias_pages = 1;
    let mut space = AddressSpace::with_budget(budget);
    space.reserve(0..3 * PAGE_SIZE).unwrap();
    let pages = space.allocate_physical(2).unwrap();

    // First mapping is free; the duplicate p at the second target is the one
    // alias slot.
    space.map(0, &pages[..1]).unwrap();
    space.map(PAGE_SIZE, &pages).unwrap();
    let before = space.usage();
    assert_eq!(before.alias_pages.in_use, 1);

    // Replacing q at the third target with p would add a second duplicate.
    expect_budget(
        space.map(2 * PAGE_SIZE, &[pages[0]]),
        BudgetResource::AliasPages,
        1,
        1,
        1,
    );
    assert_eq!(space.usage(), before);
}

#[test]
fn directory_build_charges_all_entries_and_write_to_is_accounting_neutral() {
    let mut rejected_budget = small_budget();
    rejected_budget.shader_directory_entries = MAX_PAGE_INDEX - 1;
    let mut rejected = AddressSpace::with_budget(rejected_budget);
    let before = rejected.usage();
    let error = Directory::build(&mut rejected).unwrap_err();
    match error {
        DirectoryBuildError::Budget(MemError::BudgetExceeded {
            resource,
            requested,
            in_use,
            cap,
        }) => {
            assert_eq!(resource, BudgetResource::ShaderDirectoryEntries);
            assert_eq!(requested, MAX_PAGE_INDEX);
            assert_eq!(in_use, 0);
            assert_eq!(cap, MAX_PAGE_INDEX - 1);
        }
        other => panic!("expected a named directory budget error, got {other:?}"),
    }
    assert_eq!(rejected.usage(), before);

    let mut budget = small_budget();
    budget.shader_directory_entries = MAX_PAGE_INDEX;
    let mut space = AddressSpace::with_budget(budget);
    let directory = Directory::build(&mut space).unwrap();
    let before = space.usage();
    assert_eq!(
        before.shader_directory_entries.in_use, MAX_PAGE_INDEX,
        "a successful build reserves the dense directory"
    );

    let mut sink = CountingWriter::default();
    directory.write_to(&mut sink).unwrap();
    assert_eq!(sink.bytes, MAX_PAGE_INDEX as usize * 8);
    assert_eq!(
        space.usage(),
        before,
        "streaming the directory must not consume more budget"
    );

    drop(directory);
    space.release_directory_entries(MAX_PAGE_INDEX).unwrap();
    assert_eq!(space.usage().shader_directory_entries.in_use, 0);
}

#[derive(Default)]
struct CountingWriter {
    bytes: usize,
}

impl Write for CountingWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.bytes += buf.len();
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
