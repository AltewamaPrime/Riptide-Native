//! Deterministic budget sweep: find the largest request each resource accepts
//! under a cap, then repeat with the cap doubled.
//!
//! The output is evidence for #244. It has no timing and no GPU dependency.

use riptide_mem::{AddressSpace, MemoryBudget, PAGE_SIZE};

fn budget_for(resource: &str, cap: u64) -> MemoryBudget {
    let mut budget = MemoryBudget::low_memory();
    budget.physical_pages = 64;
    budget.alias_pages = 16;
    budget.staging_bytes = 64;
    budget.shader_directory_entries = 64;
    match resource {
        "physical" => budget.physical_pages = cap,
        "alias" => budget.alias_pages = cap,
        "staging" => budget.staging_bytes = cap,
        "directory" => budget.shader_directory_entries = cap,
        _ => unreachable!(),
    }
    budget
}

fn attempt(resource: &str, request: u64, cap: u64) -> bool {
    let mut space = AddressSpace::with_budget(budget_for(resource, cap));
    match resource {
        "physical" => space.allocate_physical(request as usize).is_ok(),
        "alias" => {
            if request == 0 {
                return true;
            }
            let bytes = request * 2 * PAGE_SIZE;
            if space.reserve(0..bytes).is_err() {
                return false;
            }
            let pages = match space.allocate_physical(request as usize) {
                Ok(pages) => pages,
                Err(_) => return false,
            };
            if space.map(0, &pages).is_err() {
                return false;
            }
            space
                .alias(request * PAGE_SIZE, 0, request * PAGE_SIZE)
                .is_ok()
        }
        "staging" => space.reserve_staging(request).is_ok(),
        "directory" => space.reserve_directory_entries(request).is_ok(),
        _ => unreachable!(),
    }
}

fn largest_success(cap: u64, mut accepts: impl FnMut(u64) -> bool) -> u64 {
    let mut low = 0;
    let mut high = cap.saturating_add(1);
    while low + 1 < high {
        let mid = low + (high - low) / 2;
        if accepts(mid) {
            low = mid;
        } else {
            high = mid;
        }
    }
    low
}

fn main() {
    for (resource, cap) in [
        ("physical", 16),
        ("alias", 16),
        ("staging", 64),
        ("directory", 64),
    ] {
        let first = largest_success(cap, |request| attempt(resource, request, cap));
        let doubled = cap * 2;
        let second = largest_success(doubled, |request| attempt(resource, request, doubled));
        assert!(
            second >= first,
            "{resource}: doubled cap accepted fewer requests ({second} < {first})"
        );
        println!("{resource}: cap={cap} max={first}; doubled_cap={doubled} max={second}");
    }
}
