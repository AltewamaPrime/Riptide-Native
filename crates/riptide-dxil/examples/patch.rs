//! Patches a console DXIL 3.7 module in place (route b), then reads it back.
//!
//! ```text
//! cargo run -p riptide-dxil --example patch -- <in.bitcode> <out.bitcode>
//! ```

use std::{env, process::ExitCode};

use riptide_dxil::{Module, Op};

fn main() -> ExitCode {
    let Some(path) = env::args().nth(1) else {
        eprintln!("usage: patch <in.bitcode> <out.bitcode>");
        return ExitCode::FAILURE;
    };
    let Some(output) = env::args().nth(2) else {
        eprintln!("usage: patch <in.bitcode> <out.bitcode>");
        return ExitCode::FAILURE;
    };
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("read {path}: {error}");
            return ExitCode::FAILURE;
        }
    };
    let patched = match riptide_dxil::patch_typed_load(&bytes) {
        Ok(patched) => patched,
        Err(error) => {
            eprintln!("patch {path}: {error}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(error) = std::fs::write(&output, &patched) {
        eprintln!("write {output}: {error}");
        return ExitCode::FAILURE;
    }
    println!("bytes={} (input {})", patched.len(), bytes.len());
    let read = match Module::parse(&patched) {
        Ok(module) => module,
        Err(error) => {
            eprintln!("read patched: {error}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "triple={:?} values={} constants={}",
        read.triple,
        read.values.len(),
        read.constants.defs.len()
    );
    for (id, value) in read.values.iter().enumerate() {
        if let riptide_dxil::module::ValueKind::Function(index) = value.kind {
            let function = &read.functions[index as usize];
            if function.name.contains("bufferLoad") || function.name.contains("TypedLoad") {
                println!("value{id} name={:?} ty={:?}", function.name, function.ty);
            }
        }
    }
    for function in read.functions.iter().filter(|f| f.body.is_some()) {
        let body = function.body.as_ref().unwrap();
        for inst in &body.insts {
            let Op::Call { callee, args, .. } = &inst.op else {
                continue;
            };
            let name = match read.values.get(callee.id as usize) {
                Some(riptide_dxil::module::Value {
                    kind: riptide_dxil::module::ValueKind::Function(f),
                    ..
                }) => read.functions[*f as usize].name.clone(),
                _ => continue,
            };
            if name.contains("bufferLoad") || name.contains("TypedLoad") {
                println!("call {name} args={args:?}");
            }
        }
    }
    ExitCode::SUCCESS
}
