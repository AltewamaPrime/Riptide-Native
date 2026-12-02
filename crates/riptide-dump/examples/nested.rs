//! Reports scanned headers that lie inside another scanned header's byte range.
//!
//! ```text
//! cargo run --release -p riptide-dump --example nested -- <dump-dir>
//! ```

use std::process::ExitCode;

use riptide_dump::Dump;

fn main() -> ExitCode {
    let Some(dir) = std::env::args().nth(1) else {
        eprintln!("usage: nested <dump-dir>");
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
    println!("{} headers", scan.entries.len());
    let mut contained = Vec::new();
    for entry in &scan.entries {
        for other in &scan.entries {
            if entry.arena == other.arena
                && other.offset < entry.offset
                && entry.offset < other.offset + other.header.total_bytes()
            {
                contained.push((entry, other));
                break;
            }
        }
    }
    println!(
        "{} headers lie inside another header's range",
        contained.len()
    );
    let mut by_marks = std::collections::BTreeMap::new();
    for (entry, _) in &contained {
        *by_marks.entry(entry.header.marks).or_insert(0usize) += 1;
    }
    for (marks, count) in by_marks {
        println!("  marks {marks:#06x}: {count}");
    }
    for (entry, other) in contained.iter().take(20) {
        println!(
            "  arena {} + {:#x} (marks {:#06x}, {} bytes) inside arena {} + {:#x} (marks {:#06x}, {} bytes)",
            entry.arena,
            entry.offset,
            entry.header.marks,
            entry.header.total_bytes(),
            other.arena,
            other.offset,
            other.header.marks,
            other.header.total_bytes()
        );
    }
    Ok(())
}
