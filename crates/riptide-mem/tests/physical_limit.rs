use riptide_mem::{AddressSpace, MemError};

#[test]
fn physical_allocation_is_bounded_by_the_page_number_space() {
    let mut space = AddressSpace::new();
    let error = space.allocate_physical(usize::MAX).unwrap_err();
    assert!(matches!(error, MemError::PhysicalPageLimit { .. }));
    assert_eq!(space.usage().physical_pages.in_use, 0);
}
