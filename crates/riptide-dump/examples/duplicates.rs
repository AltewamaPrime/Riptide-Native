//! Reports repeated 64-byte header images in a capture, to explain a scan count
//! that differs from the gate report by a small number.
//!
//! ```text
//! cargo run --release -p riptide-dump --example duplicates -- <dump-dir>
//! ```

use std::collections::HashMap;
use std::process::ExitCode;

use riptide_dump::Dump;

fn main() -> ExitCode {
    let Some(dir) = std::env::args().nth(1) else {
        eprintln!("usage: duplicates <dump-dir>");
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
    let mut groups: HashMap<[u8; 64], Vec<(u32, u64)>> = HashMap::new();
    for entry in &scan.entries {
        groups
            .entry(entry.raw)
            .or_default()
            .push((entry.arena, entry.offset));
    }
    let repeated: Vec<_> = groups.iter().filter(|(_, at)| at.len() > 1).collect();
    let extra: usize = repeated.iter().map(|(_, at)| at.len() - 1).sum();
    println!(
        "{} headers, {} distinct images, {} repeated groups, {} extra occurrences",
        scan.entries.len(),
        groups.len(),
        repeated.len(),
        extra
    );
    for (image, at) in repeated {
        let header = riptide_dump::StructureHeader::parse(image)?;
        println!(
            "  marks={:#06x} elements={} total_bytes={} at {:?}",
            header.marks,
            header.elements,
            header.total_bytes(),
            at
        );
    }
    Ok(())
}
