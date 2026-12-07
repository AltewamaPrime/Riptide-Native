//! The drop pass must preserve SSA and types, round-trip through the writer,
//! and leave none of the selected calls behind.
//!
//! The fixture is not in the repository. Run with:
//!
//! ```text
//! RIPTIDE_PSO526_DXIL=<container> \
//!   cargo test -p riptide-dxil --test drop_group -- --ignored --nocapture
//! ```

use std::env;

use riptide_dxil::module::{Function as ModuleFunction, Value, ValueKind};
use riptide_dxil::{
    BasicBlock, Block, ConstKind, Constant, ConstantTable, Error, FunctionBody, Inst, Metadata,
    Module, Op, Term, TyId, TypeDef, TypeTable, TypedLoadLowering, ValueRef, drop_calls,
    drop_calls_window, lower_with,
};

const GROUP: &[&str] = &[
    "dx.op.rawBufferLoad.f32",
    "dx.op.rawBufferLoad.i32",
    "dx.op.bufferLoad.f32",
    "dx.op.rawBufferStore.i32",
    "dx.op.bufferStore.f32",
    "dx.op.tertiary.f32",
    "dx.op.unary.f32",
    "dx.op.binary.f32",
];

#[test]
fn rejects_a_dropped_extract_that_still_has_users() {
    let mut module = dropped_extract_module(TyId(1), ConstantTable::default());
    let error =
        drop_calls(&mut module, &["test.call"]).expect_err("the surviving add must be rejected");
    assert_eq!(
        error,
        Error::Unsupported("the dropped result 3 escapes the selected group".into())
    );
}

#[test]
fn replaces_a_dropped_float_extract_that_still_has_users() {
    let constants = ConstantTable {
        defs: vec![Constant {
            ty: 2,
            kind: ConstKind::Float(0),
        }],
    };
    let mut module = dropped_extract_module(TyId(2), constants);
    assert_eq!(drop_calls(&mut module, &["test.call"]).unwrap(), 2);
    let body = module.functions[1].body.as_ref().expect("body");
    let Op::Bin { lhs, rhs, .. } = &body.insts[2].op else {
        panic!("expected the surviving add");
    };
    assert_eq!((lhs.id, rhs.id), (2, 2), "the add reads the float fallback");
    lower_with(&module, TypedLoadLowering::Keep).expect("the dropped module lowers");
}

/// One body with `call @test.call -> extract 0 -> add`, where the add survives
/// the drop and still reads the dropped extract's result of `element_ty`.
///
/// Type IDs: 0 void, 1 i32, 2 float, 3 `{ element_ty }`, 4 the callee's
/// struct-returning function, 5 the body's void-returning function.
fn dropped_extract_module(element_ty: TyId, constants: ConstantTable) -> Module {
    let struct_ty = TyId(3);
    let fn_ty = TyId(4);
    let body_fn_ty = TyId(5);
    let value_base = 2 + constants.defs.len() as u32;
    let callee = ValueRef {
        id: 0,
        declared: None,
    };
    let aggregate = ValueRef {
        id: value_base,
        declared: None,
    };
    let extract = ValueRef {
        id: value_base + 1,
        declared: None,
    };
    Module {
        triple: "dxil-ms-xb2".into(),
        data_layout: "e-m:e-p:32:32".into(),
        types: TypeTable {
            defs: vec![
                TypeDef::Void,
                TypeDef::Integer(32),
                TypeDef::Float,
                TypeDef::Struct {
                    name: None,
                    fields: vec![element_ty],
                },
                TypeDef::Function {
                    vararg: false,
                    ret: struct_ty,
                    params: Vec::new(),
                },
                TypeDef::Function {
                    vararg: false,
                    ret: TyId(0),
                    params: Vec::new(),
                },
            ],
        },
        values: vec![
            Value {
                ty: fn_ty,
                kind: ValueKind::Function(0),
            },
            Value {
                ty: body_fn_ty,
                kind: ValueKind::Function(1),
            },
        ],
        globals: Vec::new(),
        functions: vec![
            ModuleFunction {
                name: "test.call".into(),
                ty: fn_ty,
                declaration: true,
                param_attrs: 0,
                body: None,
            },
            ModuleFunction {
                name: "main".into(),
                ty: body_fn_ty,
                declaration: false,
                param_attrs: 0,
                body: Some(FunctionBody {
                    constants: ConstantTable::default(),
                    value_base,
                    block_count: 1,
                    blocks: vec![BasicBlock {
                        phis: Vec::new(),
                        body: vec![0, 1, 2],
                        term: Some(Term::Ret(None)),
                    }],
                    insts: vec![
                        Inst {
                            value: Some(value_base),
                            ty: Some(struct_ty),
                            op: Op::Call {
                                fnty: fn_ty,
                                callee,
                                args: Vec::new(),
                            },
                        },
                        Inst {
                            value: Some(value_base + 1),
                            ty: Some(element_ty),
                            op: Op::Extract {
                                aggregate,
                                indices: vec![0],
                            },
                        },
                        Inst {
                            value: Some(value_base + 2),
                            ty: Some(element_ty),
                            op: Op::Bin {
                                op: 0,
                                lhs: extract,
                                rhs: extract,
                            },
                        },
                    ],
                }),
            },
        ],
        constants,
        metadata: Metadata::default(),
        root: Block {
            id: 0,
            records: Vec::new(),
            children: Vec::new(),
        },
    }
}

#[test]
#[ignore = "requires RIPTIDE_PSO526_DXIL"]
fn drop_group_roundtrips_and_removes_the_calls() {
    let Ok(path) = env::var("RIPTIDE_PSO526_DXIL") else {
        eprintln!("skip: RIPTIDE_PSO526_DXIL is not set");
        return;
    };
    let bytes = std::fs::read(&path).unwrap();
    let count = u32::from_le_bytes(bytes[28..32].try_into().unwrap()) as usize;
    let offsets: Vec<usize> = (0..count)
        .map(|i| u32::from_le_bytes(bytes[32 + i * 4..36 + i * 4].try_into().unwrap()) as usize)
        .collect();
    let dxil = (0..count)
        .find(|&i| &bytes[offsets[i]..offsets[i] + 4] == b"DXIL")
        .expect("DXIL part");
    let end = offsets.get(dxil + 1).copied().unwrap_or(bytes.len());
    let part = &bytes[offsets[dxil] + 8..end];
    assert_eq!(&part[8..12], b"DXIL");

    let baseline = count_calls(
        &Module::parse(&part[24..]).unwrap(),
        "dx.op.rawBufferLoad.f32",
    );
    let mut module = Module::parse(&part[24..]).unwrap();
    let dropped = drop_calls(&mut module, GROUP).unwrap();
    assert!(dropped > 0, "the group did not match");
    let reemitted = lower_with(&module, TypedLoadLowering::Keep).unwrap();
    let again = Module::parse(&reemitted).unwrap();

    assert_no_group_calls(&again, GROUP);

    // The window drops exactly one raw load and its single extract: the
    // 11th load is the one that flips the NVIDIA OOM.
    let mut windowed = Module::parse(&part[24..]).unwrap();
    let dropped =
        drop_calls_window(&mut windowed, &["dx.op.rawBufferLoad.f32"], 10, Some(1)).unwrap();
    assert_eq!(dropped, 2, "one load and one extract");
    let reemitted = lower_with(&windowed, TypedLoadLowering::Keep).unwrap();
    let again = Module::parse(&reemitted).unwrap();
    eprintln!("baseline rawBufferLoad.f32 = {baseline}");
    assert_eq!(count_calls(&again, "dx.op.rawBufferLoad.f32"), baseline - 1);
}

fn count_calls(module: &Module, wanted: &str) -> usize {
    module
        .functions
        .iter()
        .filter_map(|function| function.body.as_ref())
        .flat_map(|body| body.insts.iter())
        .filter(|inst| {
            let riptide_dxil::Op::Call { callee, .. } = &inst.op else {
                return false;
            };
            matches!(
                module.values.get(callee.id as usize).map(|value| &value.kind),
                Some(riptide_dxil::module::ValueKind::Function(index))
                    if module.functions[*index as usize].name == wanted
            )
        })
        .count()
}

fn assert_no_group_calls(module: &Module, group: &[&str]) {
    for function in &module.functions {
        let Some(body) = &function.body else {
            continue;
        };
        for inst in &body.insts {
            if let riptide_dxil::Op::Call { callee, .. } = &inst.op {
                let name = match module.values.get(callee.id as usize) {
                    Some(value) => match value.kind {
                        riptide_dxil::module::ValueKind::Function(index) => {
                            module.functions[index as usize].name.as_str()
                        }
                        _ => continue,
                    },
                    None => continue,
                };
                assert!(
                    !group.contains(&name),
                    "the dropped call {name} survived the pass"
                );
            }
        }
    }
}
