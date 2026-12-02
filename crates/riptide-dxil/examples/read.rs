//! Reads a DXIL 3.7 bitcode file and prints its module target strings.
//!
//! ```text
//! cargo run -p riptide-dxil --example read -- <bitcode>
//! ```

use std::{env, process::ExitCode};

use riptide_dxil::Module;

fn main() -> ExitCode {
    let Some(path) = env::args().nth(1) else {
        eprintln!("usage: read <bitcode> [block-id]");
        return ExitCode::FAILURE;
    };
    let dump_block = env::args().nth(2).and_then(|id| id.parse::<u64>().ok());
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
            println!(
                "metadata defs={} named={} kinds={}",
                module.metadata.defs.len(),
                module.metadata.named.len(),
                module.metadata.kinds.len()
            );
            for (index, def) in module.metadata.defs.iter().enumerate() {
                println!("  md{index}: {def:?}");
            }
            for (name, nodes) in &module.metadata.named {
                println!("  !{name} = {nodes:?}");
            }
            for (offset, constant) in module.constants.defs.iter().enumerate() {
                println!(
                    "  const{}: {constant:?}",
                    module.constants_base() + offset as u32
                );
            }
            for function in module.functions.iter().filter(|f| f.body.is_some()) {
                let body = function.body.as_ref().unwrap();
                let base = body.value_base - body.constants.defs.len() as u32;
                for (offset, constant) in body.constants.defs.iter().enumerate() {
                    println!("  const{}: {constant:?}", base + offset as u32);
                }
            }
            println!("types={}", module.types.defs.len());
            for (index, def) in module.types.defs.iter().enumerate() {
                println!("  ty{index}: {def:?}");
            }
            println!(
                "values={} constants={}",
                module.values.len(),
                module.constants.defs.len()
            );
            for (index, function) in module.functions.iter().enumerate() {
                let body = function
                    .body
                    .as_ref()
                    .map(|body| {
                        format!(
                            "body: base={} blocks={} insts={}",
                            body.value_base,
                            body.block_count,
                            body.insts.len()
                        )
                    })
                    .unwrap_or_else(|| "declaration".to_string());
                println!(
                    "  fn{index} name={:?} ty={:?} proto={} {body}",
                    function.name, function.ty, function.declaration
                );
            }
            for function in module.functions.iter().filter(|f| f.body.is_some()) {
                let body = function.body.as_ref().unwrap();
                let mut bins = std::collections::BTreeMap::new();
                let mut casts = std::collections::BTreeMap::new();
                let mut preds = std::collections::BTreeMap::new();
                for inst in &body.insts {
                    match &inst.op {
                        riptide_dxil::Op::Bin { op, .. } => *bins.entry(*op).or_insert(0) += 1,
                        riptide_dxil::Op::Cast { op, .. } => *casts.entry(*op).or_insert(0) += 1,
                        riptide_dxil::Op::Cmp { pred, .. } => *preds.entry(*pred).or_insert(0) += 1,
                        _ => {}
                    }
                }
                println!("  bin ops={bins:?}");
                println!("  cast ops={casts:?}");
                println!("  cmp preds={preds:?}");
                println!(
                    "calls in {:?}: {} total",
                    function.name,
                    body.insts
                        .iter()
                        .filter(|inst| matches!(inst.op, riptide_dxil::Op::Call { .. }))
                        .count()
                );
                for (index, inst) in body.insts.iter().enumerate() {
                    let riptide_dxil::Op::Call { callee, args, .. } = &inst.op else {
                        continue;
                    };
                    let name = match module.values.get(callee.id as usize) {
                        Some(riptide_dxil::module::Value {
                            kind: riptide_dxil::module::ValueKind::Function(f),
                            ..
                        }) => module.functions[*f as usize].name.clone(),
                        _ => format!("value {}", callee.id),
                    };
                    if name.contains("TypedLoad") {
                        println!(
                            "  inst{index} value={:?} call {name} args={:?}",
                            inst.value, args
                        );
                    }
                }
            }
            if let Some(id) = dump_block {
                dump(&module.root, id);
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("parse {path}: {error}");
            ExitCode::FAILURE
        }
    }
}

fn dump(block: &riptide_dxil::Block, id: u64) {
    if block.id == id {
        println!("dump block id={id} records={}", block.records.len());
        for (index, record) in block.records.iter().enumerate() {
            println!(
                "  rec{index} code={} operands={:?}",
                record.code, record.operands
            );
        }
    }
    for child in &block.children {
        dump(child, id);
    }
}
