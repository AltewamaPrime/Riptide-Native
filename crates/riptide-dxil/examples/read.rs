//! Reads a DXIL 3.7 bitcode file and prints its module target strings.
//!
//! ```text
//! cargo run -p riptide-dxil --example read -- <bitcode>
//! ```

use std::{env, process::ExitCode};

use riptide_dxil::Module;

fn main() -> ExitCode {
    let Some(path) = env::args().nth(1) else {
        eprintln!("usage: read <bitcode>");
        return ExitCode::FAILURE;
    };
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("read {path}: {error}");
            return ExitCode::FAILURE;
        }
    };
    match Module::parse(&bytes) {
        Ok(module) => {
            println!("triple={:?}", module.triple);
            println!("data_layout={:?}", module.data_layout);
            println!(
                "module_block={} records={} children={}",
                module.root.id,
                module.root.records.len(),
                module.root.children.len()
            );
            for child in &module.root.children {
                println!(
                    "  block id={} records={} children={}",
                    child.id,
                    child.records.len(),
                    child.children.len()
                );
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("parse {path}: {error}");
            ExitCode::FAILURE
        }
    }
}
