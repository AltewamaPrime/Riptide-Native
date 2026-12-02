//! Prints, per marks value, how many scanned headers lie outside a page-directory page.
//!
//! ```text
//! cargo run --release -p riptide-dump --example layout -- <dump-dir>
//! ```

use std::collections::HashSet;
use std::process::ExitCode;

use riptide_dump::Dump;

fn main() -> ExitCode {
    let Some(dir) = std::env::args().nth(1) else {
        eprintln!("usage: layout <dump-dir>");
        return ExitCode::FAILURE;
    };
    match run(&dir) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("FAILED: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(dir: &str) -> Result<(), Box<dyn std::error::Error>> {
    let dump = Dump::open(dir)?;
    let scan = dump.scan()?;
    let mapped: HashSet<(u32, u64)> = dump
        .pages()
        .entries()
        .map(|entry| (entry.arena, entry.offset))
        .collect();
    println!("{} headers", scan.entries.len());
    for marks in [0x0000u16, 0x8000, 0x8002, 0x8004, 0x8102] {
        let entries: Vec<_> = scan
            .entries
            .iter()
            .filter(|entry| entry.header.marks == marks)
            .collect();
        let unmapped: Vec<_> = entries
            .iter()
            .filter(|entry| !mapped.contains(&(entry.arena, entry.offset & !0xffff)))
            .collect();
        println!(
            "marks {marks:#06x}: {} total, {} outside a page-directory page",
            entries.len(),
            unmapped.len()
        );
        for entry in unmapped.iter().take(15) {
            println!(
                "  unmapped sample: arena {} + {:#x}, elements={}",
                entry.arena, entry.offset, entry.header.elements
            );
        }
    }
    Ok(())
}
