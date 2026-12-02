//! Prints and verifies a DXBC container's retail checksum.
//!
//! ```text
//! cargo run -p riptide-dxbc --example checksum -- <container>
//! ```

use std::{env, process::ExitCode};

fn main() -> ExitCode {
    let Some(path) = env::args().nth(1) else {
        eprintln!("usage: checksum <container>");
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
    match container.verify_checksum() {
        Ok(()) => {
            println!("checksum ok digest={:02x?}", container.digest);
            ExitCode::SUCCESS
        }
        Err(error) => {
            println!(
                "checksum mismatch stored={:02x?} computed={:02x?}",
                error.stored, error.computed
            );
            ExitCode::FAILURE
        }
    }
}
