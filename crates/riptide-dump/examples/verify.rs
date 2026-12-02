//! Verifies a capture against the page directory and the known headers.
//!
//! ```text
//! cargo run --release -p riptide-dump --example verify -- <dump-dir>
//! cargo run --release -p riptide-dump --example verify -- <dump-dir> --no-scan
//! ```
//!
//! The scan reads all arenas (2.31 GiB for the 2026-12-02 capture) and is the slow
//! part; `--no-scan` skips it.

use std::process::ExitCode;

use riptide_dump::{Dump, Resolved};

struct Known {
    address: u64,
    arena: u32,
    offset: u64,
    marks: u16,
    elements: u32,
    element_offset: u32,
    total_bytes: u64,
}

const KNOWN: [Known; 3] = [
    Known {
        address: 0x0cc7_b80100,
        arena: 3,
        offset: 0x103_0100,
        marks: 0x8002,
        elements: 192,
        element_offset: 0x300,
        total_bytes: 22_464,
    },
    Known {
        address: 0x0db4_fa0000,
        arena: 0,
        offset: 0,
        marks: 0x0000,
        elements: 4_138,
        element_offset: 0x17500,
        total_bytes: 869_888,
    },
    Known {
        address: 0x0776_6df900,
        arena: 0,
        offset: 0x142_f900,
        marks: 0x8102,
        elements: 16,
        element_offset: 0x100,
        total_bytes: 1_728,
    },
];

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(dir) = args.next() else {
        eprintln!("usage: verify <dump-dir> [--no-scan]");
        return ExitCode::FAILURE;
    };
    let scan = !args.any(|arg| arg == "--no-scan");
    match run(&dir, scan) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("FAILED: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(dir: &str, scan: bool) -> Result<(), Box<dyn std::error::Error>> {
    let dump = Dump::open(dir)?;
    println!("dump: {dir}");
    println!("arenas: {}", dump.arena_count());
    println!("page entries: {}", dump.pages().len());
    let counts = dump.pages().counts();
    println!(
        "lines: pages={} built={} packed={} walked={} frame={} other={}",
        counts.pages, counts.built, counts.packed, counts.walked, counts.frame, counts.other
    );

    let mut checked = 0usize;
    for entry in dump.pages().entries() {
        let at_page = dump
            .resolve(entry.page)
            .ok_or_else(|| format!("page {:#x} does not resolve", entry.page))?;
        assert_eq!(
            at_page,
            Resolved {
                arena: entry.arena,
                offset: entry.offset
            }
        );
        let last = entry.page + 0xffff;
        let at_last = dump
            .resolve(last)
            .ok_or_else(|| format!("{last:#x} does not resolve"))?;
        assert_eq!(at_last.arena, entry.arena);
        assert_eq!(at_last.offset, entry.offset + 0xffff);
        let arena_len = dump
            .arena_len(entry.arena)
            .ok_or_else(|| format!("arena {} is not open", entry.arena))?;
        if entry.offset + 0x10000 > arena_len {
            return Err(format!(
                "page {:#x} points past arena {} ({} + 0x10000 > {})",
                entry.page, entry.arena, entry.offset, arena_len
            )
            .into());
        }
        checked += 1;
    }
    println!("page entries round-tripped: {checked}");

    for known in KNOWN {
        let at = dump
            .resolve(known.address)
            .ok_or_else(|| format!("known address {:#x} is not mapped", known.address))?;
        if at.arena != known.arena || at.offset != known.offset {
            return Err(format!(
                "known address {:#x} resolved to arena {} + {:#x}, expected arena {} + {:#x}",
                known.address, at.arena, at.offset, known.arena, known.offset
            )
            .into());
        }
        let header = dump.header(known.address)?;
        if header.marks != known.marks
            || header.elements != known.elements
            || header.element_offset != known.element_offset
            || header.total_bytes() != known.total_bytes
        {
            return Err(format!(
                "header at {:#x} is marks={:#06x} elements={} element_offset={:#x} total={}, expected marks={:#06x} elements={} element_offset={:#x} total={}",
                known.address,
                header.marks,
                header.elements,
                header.element_offset,
                header.total_bytes(),
                known.marks,
                known.elements,
                known.element_offset,
                known.total_bytes
            )
            .into());
        }
        println!(
            "known {:#x} -> arena {} + {:#x}: v{} marks={:#06x} nodes={} elements={} element_offset={:#x} box_offset={:#x} root={:#x}",
            known.address,
            at.arena,
            at.offset,
            header.version,
            header.marks,
            header.total_nodes(),
            header.elements,
            header.element_offset,
            header.box_offset,
            header.root
        );
    }

    if scan {
        let scan = dump.scan()?;
        println!("scan: {} candidates at 64-byte alignment", scan.candidates);
        println!(
            "scan: {} headers passed the layout check",
            scan.entries.len()
        );
        println!("scan: {} bytes in those headers", scan.total_bytes());
        for (marks, count) in scan.by_marks() {
            println!("scan: marks {marks:#06x}: {count}");
        }
    }
    Ok(())
}
