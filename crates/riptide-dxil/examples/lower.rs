//! Re-emits a console DXIL 3.7 module through the writer and reads it back.
//!
//! ```text
//! cargo run -p riptide-dxil --example lower -- <in.bitcode> [out.bitcode]
//! ```

use std::{env, process::ExitCode};

use riptide_dxil::{ConstKind, Module, Op, TypedLoadLowering};

fn main() -> ExitCode {
    let Some(path) = env::args().nth(1) else {
        eprintln!("usage: lower <in.bitcode> [out.bitcode] [keep]");
        return ExitCode::FAILURE;
    };
    let output = env::args().nth(2);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("read {path}: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut module = match Module::parse(&bytes) {
        Ok(module) => module,
        Err(error) => {
            eprintln!("read {path}: {error}");
            return ExitCode::FAILURE;
        }
    };
    if let Ok(text) = std::env::var("RIPTIDE_DXIL_ENTRY_FLAGS") {
        let value = text
            .strip_prefix("0x")
            .map(|hex| i64::from_str_radix(hex, 16))
            .unwrap_or_else(|| text.parse::<i64>());
        if let Ok(value) = value {
            for constant in &mut module.constants.defs {
                if constant.kind == ConstKind::Integer(9_437_200) {
                    constant.kind = ConstKind::Integer(value);
                }
            }
        }
    }
    let lowering = match env::args().nth(3).as_deref() {
        Some("keep") => TypedLoadLowering::Keep,
        _ => TypedLoadLowering::Lower,
    };
    println!("mode={lowering:?}");
    let triple = std::env::var("RIPTIDE_DXIL_TRIPLE").unwrap_or_else(|_| module.triple.clone());
    let layout =
        std::env::var("RIPTIDE_DXIL_LAYOUT").unwrap_or_else(|_| module.data_layout.clone());
    println!("target={triple:?}");
    let lowered = match riptide_dxil::lower_target(&module, lowering, &triple, &layout) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("lower {path}: {error}");
            return ExitCode::FAILURE;
        }
    };
    let magic: Vec<String> = lowered
        .iter()
        .take(6)
        .map(|byte| format!("{byte:02X}"))
        .collect();
    println!("magic={}", magic.join(" "));
    println!("bytes={} (input {})", lowered.len(), bytes.len());
    if let Some(output) = &output {
        if let Err(error) = std::fs::write(output, &lowered) {
            eprintln!("write {output}: {error}");
            return ExitCode::FAILURE;
        }
        println!("wrote {output}");
    }

    let read = match Module::parse(&lowered) {
        Ok(module) => module,
        Err(error) => {
            eprintln!("read back: {error}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "triple={:?} values={} constants={} metadata={} named={}",
        read.triple,
        read.values.len(),
        read.constants.defs.len(),
        read.metadata.defs.len(),
        read.metadata.named.len()
    );
    for function in read.functions.iter().filter(|f| f.body.is_some()) {
        let body = function.body.as_ref().unwrap();
        let calls = body
            .insts
            .iter()
            .filter(|inst| matches!(inst.op, Op::Call { .. }))
            .count();
        let typed = body
            .insts
            .iter()
            .filter(|inst| {
                let Op::Call { callee, .. } = &inst.op else {
                    return false;
                };
                matches!(
                    read.values.get(callee.id as usize),
                    Some(riptide_dxil::module::Value {
                        kind: riptide_dxil::module::ValueKind::Function(f),
                        ..
                    }) if read.functions[*f as usize].name.contains("TypedLoad")
                )
            })
            .count();
        println!(
            "{:?}: blocks={} insts={} calls={calls} typed_loads={typed}",
            function.name,
            body.block_count,
            body.insts.len()
        );
    }
    ExitCode::SUCCESS
}
