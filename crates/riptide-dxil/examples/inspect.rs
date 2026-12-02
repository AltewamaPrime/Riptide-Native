//! Prints the DXIL metadata a container's bitcode carries.
//!
//! ```text
//! cargo run -p riptide-dxil --example inspect -- <container.dxbc>
//! ```

use std::{env, process::ExitCode};

use riptide_dxil::{MdDef, Module};

fn resolve(module: &Module, id: u32) -> String {
    match module.metadata.defs.get(id as usize) {
        Some(MdDef::String(text)) => format!("{text:?}"),
        Some(MdDef::Value { value, .. }) => {
            let base = module.constants_base();
            if *value >= base {
                match module.constants.defs.get((value - base) as usize) {
                    Some(constant) => format!("{:?}", constant.kind),
                    None => format!("value {value}"),
                }
            } else {
                match module.values.get(*value as usize) {
                    Some(value) => format!("{value:?}"),
                    None => format!("value {value}"),
                }
            }
        }
        Some(MdDef::Node(operands)) => {
            let text: Vec<String> = operands
                .iter()
                .map(|operand| match operand {
                    Some(id) => resolve(module, *id),
                    None => "null".to_string(),
                })
                .collect();
            format!("[{}]", text.join(", "))
        }
        Some(other) => format!("{other:?}"),
        None => format!("md {id}"),
    }
}

fn main() -> ExitCode {
    let Some(path) = env::args().nth(1) else {
        eprintln!("usage: inspect <container.dxbc>");
        return ExitCode::FAILURE;
    };
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("read {path}: {error}");
            return ExitCode::FAILURE;
        }
    };
    let bitcode = match dxil_part(&bytes) {
        Ok(bitcode) => bitcode,
        Err(error) => {
            eprintln!("container {path}: {error}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "container={} bytes dxil={} bytes",
        bytes.len(),
        bitcode.len()
    );
    let module = match Module::parse(bitcode) {
        Ok(module) => module,
        Err(error) => {
            eprintln!("module {path}: {error}");
            return ExitCode::FAILURE;
        }
    };
    println!("triple={:?}", module.triple);
    for (name, nodes) in &module.metadata.named {
        let text: Vec<String> = nodes.iter().map(|node| resolve(&module, *node)).collect();
        println!("!{name} = {}", text.join(" "));
    }
    ExitCode::SUCCESS
}

/// The `DXIL` part of a DXBC container, or the bytes themselves when they are
/// already a bitcode module. The container parser is kept minimal on purpose:
/// accepted shaders can have XDAT layouts the strict parser rejects.
fn dxil_part(bytes: &[u8]) -> Result<&[u8], &'static str> {
    if bytes.starts_with(b"BC\xC0\xDE") {
        return Ok(bytes);
    }
    if bytes.len() < 32 || &bytes[0..4] != b"DXBC" {
        return Err("not a DXBC container or bitcode module");
    }
    let count = u32::from_le_bytes(bytes[28..32].try_into().unwrap()) as usize;
    for index in 0..count {
        let at = 32 + index * 4;
        let offset = u32::from_le_bytes(
            bytes
                .get(at..at + 4)
                .ok_or("truncated part table")?
                .try_into()
                .unwrap(),
        ) as usize;
        let fourcc = bytes.get(offset..offset + 4).ok_or("bad part offset")?;
        if fourcc == b"DXIL" {
            let size = u32::from_le_bytes(
                bytes
                    .get(offset + 4..offset + 8)
                    .ok_or("bad part size")?
                    .try_into()
                    .unwrap(),
            ) as usize;
            return bytes
                .get(offset + 8..offset + 8 + size)
                .ok_or("truncated part data");
        }
    }
    Err("no DXIL part")
}
