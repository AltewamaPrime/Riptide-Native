//! Prints a DXBC container's parts and console extras.
//!
//! ```text
//! cargo run -p riptide-dxbc --example show -- <container>
//! ```

use std::{env, process::ExitCode};

fn main() -> ExitCode {
    let Some(path) = env::args().nth(1) else {
        eprintln!("usage: show <container>");
        return ExitCode::FAILURE;
    };
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("read {path}: {error}");
            return ExitCode::FAILURE;
        }
    };
    let container = match riptide_dxbc::Container::parse(&bytes) {
        Ok(container) => container,
        Err(error) => {
            eprintln!("parse {path}: {error}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "size={} version={:?} program={:#x} dxil={:#x} bitcode={}..{}",
        container.size,
        container.version,
        container.program_version,
        container.dxil_version,
        container.bitcode_range.start,
        container.bitcode_range.end
    );
    for part in &container.parts {
        println!(
            "part {} header={} data={}..{}",
            String::from_utf8_lossy(&part.fourcc),
            part.header_offset,
            part.data_range.start,
            part.data_range.end
        );
    }
    if let Some(xdat) = &container.xdat {
        println!(
            "xdat prefix={:?} header={:#x}",
            xdat.prefix_range, xdat.header_word
        );
        for entry in &xdat.entries {
            println!(
                "  xdat kind={:#x} data={}..{}",
                entry.kind, entry.data_range.start, entry.data_range.end
            );
        }
    }
    if let Some(xbop) = &container.xbop {
        println!("xbop={}..{}", xbop.start, xbop.end);
    }
    ExitCode::SUCCESS
}
