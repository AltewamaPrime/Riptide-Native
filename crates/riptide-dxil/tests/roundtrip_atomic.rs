//! Device-free regression for #762: a writer-emitted `atomicrmw` record in
//! address space 3 must come back as `Op::AtomicRmw`, not as `SIToFP`.
//!
//! Unlike `roundtrip_pc.rs`, this test needs neither `RIPTIDE_PSO526_DXIL` nor
//! dxc: the module is built with `riptide-dxil-writer` and read back with
//! `riptide-dxil`.

use riptide_dxil::function::FUNCTION_BLOCK;
use riptide_dxil::{Block, Error, FunctionBody, Module, Op, Operand, Record, TypeDef, TypeTable};
use riptide_dxil_writer as w;

/// `FUNCTION_BLOCK` record codes this test writes by hand.
const FUNC_DECLAREBLOCKS: u64 = 1;
const FUNC_RET: u64 = 10;
const FUNC_SITOFP: u64 = 38;

#[test]
fn addrspace3_atomicrmw_round_trips_through_the_writer() {
    let mut module = w::Module::default();
    let i32_ty = module.int(32);
    let void = module.void();
    let main_ty = module.func_ty(void, vec![]);
    module.function("main", main_ty, None, true);
    let generic = module.global("buf", i32_ty, 0);
    let shared_ty = module.ptr_in(i32_ty, 3);
    let one = module.i32(1);
    let entry = module.new_block();
    // A generic pointer cast to addrspace(3), then a sequentially consistent
    // read-modify-write through it: the record code 38 / six operands that
    // `roundtrip_pc.rs` saw in the console module.
    let shared = module.cast(entry, w::Cast::AddrSpaceCast, generic, shared_ty);
    module.atomic(entry, w::Rmw::Add, shared, one);
    module.terminate(entry, w::Term::Ret);

    let bytes = module.write(w::Target::host());
    let parsed = Module::parse(&bytes).expect("the writer's atomicrmw module parses");
    let i32_id = parsed.types.integer(32).expect("i32 type");
    assert!(
        parsed.types.defs.contains(&TypeDef::Pointer(i32_id, 3)),
        "the writer emitted an addrspace(3) pointer type"
    );

    let body = parsed.functions[0].body.as_ref().expect("main body");
    let (cast, cast_ty) = body
        .insts
        .iter()
        .find_map(|inst| match &inst.op {
            Op::Cast { op, to, .. } if *op == w::Cast::AddrSpaceCast as u8 => {
                Some((inst.value.expect("the cast has a value"), *to))
            }
            _ => None,
        })
        .expect("the addrspacecast survives the round-trip");
    assert_eq!(
        parsed.types.get(cast_ty),
        Some(&TypeDef::Pointer(i32_id, 3)),
        "the cast target is an addrspace(3) pointer"
    );

    let (op, ptr) = body
        .insts
        .iter()
        .find_map(|inst| match &inst.op {
            Op::AtomicRmw { op, ptr, .. } => Some((*op, *ptr)),
            _ => None,
        })
        .expect("code 38 with six operands is an atomicrmw");
    assert_eq!(
        op,
        w::Rmw::Add as u8,
        "the add opcode survives the round-trip"
    );
    assert_eq!(
        ptr.id, cast,
        "the atomic reads the addrspace(3) cast, not a dropped SIToFP operand"
    );
}

#[test]
fn a_three_to_five_operand_code_38_record_is_a_named_error() {
    let mut types = TypeTable::default();
    let i32_ty = types.intern(TypeDef::Integer(32));
    let ptr_ty = types.intern(TypeDef::Pointer(i32_ty, 3));

    for operands in 3..=5 {
        let block = Block {
            id: FUNCTION_BLOCK,
            records: vec![
                Record {
                    code: FUNC_DECLAREBLOCKS,
                    operands: vec![Operand::Value(1)],
                },
                Record {
                    code: FUNC_SITOFP,
                    operands: vec![Operand::Value(1); operands],
                },
                Record {
                    code: FUNC_RET,
                    operands: Vec::new(),
                },
            ],
            children: Vec::new(),
        };

        let error = FunctionBody::parse(&block, &[ptr_ty], 1, &mut types)
            .expect_err("a truncated atomic must not decode as SIToFP");
        assert!(
            matches!(&error, Error::TruncatedAtomicRmw(n) if *n == operands),
            "unexpected error for {operands} operands: {error:?}"
        );
        assert_eq!(
            error.to_string(),
            format!("truncated atomicrmw record with {operands} operands (expected 6)")
        );
    }
}
