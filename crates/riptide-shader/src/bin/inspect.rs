//! Offline inspection of one console container: native stages, resources and
//! the GFX10 disassembly in AMD's SP3 syntax. Reads a file; no device.

use std::path::PathBuf;

use riptide_shader::{Container, FourCC, gfx10, native_programs};

fn main() {
    let Some(input) = std::env::args_os().nth(1) else {
        eprintln!("usage: inspect <container>");
        std::process::exit(2);
    };
    let input = PathBuf::from(input);
    let bytes = match std::fs::read(&input) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("INSPECT-READ {}: {error}", input.display());
            std::process::exit(2);
        }
    };
    let container = match Container::parse(&bytes) {
        Ok(container) => container,
        Err(error) => {
            eprintln!("INSPECT-CONTAINER {error}");
            std::process::exit(1);
        }
    };
    let Some(part) = container
        .part(FourCC::DXIL)
        .or(container.part(FourCC::ACCC))
    else {
        eprintln!("INSPECT no DXIL/ACCC part");
        std::process::exit(1);
    };
    let programs = match native_programs(part.data) {
        Ok(programs) => programs,
        Err(error) => {
            eprintln!("INSPECT-NATIVE {error}");
            std::process::exit(1);
        }
    };
    if programs.is_empty() {
        eprintln!("INSPECT no native program");
        std::process::exit(1);
    }
    for program in programs {
        println!(
            "stage={:?} wave64={} vgprs={} layout={:?} used={:?} io={:?} code={}",
            program.stage,
            program.wave64,
            program.vgprs,
            program.layout,
            program.used,
            program.io,
            program.code.len()
        );
        match gfx10::decode(&program.code) {
            Ok(instructions) => {
                for instruction in instructions {
                    println!(
                        "{:04x}: {} words={:08x?}",
                        instruction.offset,
                        instruction.text(program.wave64),
                        instruction.words
                    );
                }
            }
            Err(error) => eprintln!("INSPECT-ISA {error}"),
        }
    }
}
