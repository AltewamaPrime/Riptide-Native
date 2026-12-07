//! Narrow #526 workaround: materialize a raw-load value through a volatile
//! private slot before the LDS atomic that consumes it.
//!
//! NVIDIA's compiler returns `E_OUTOFMEMORY` for the direct dependency from a
//! `rawBufferLoad` through `sub` into an `atomicrmw` on LDS. A volatile private
//! store/reload breaks the dependency without changing the value. The pass only
//! fires when the atomic's operand traces to a raw load; the load's own form and
//! every other load stay as emitted.

use std::collections::HashMap;

use riptide_dxil::{
    ConstKind, FunctionBody, Inst, Module, Op, TypeDef, TypedLoadLowering, ValueRef, lower_with,
};

/// Why the hop could not be applied after it recognised the #526 shape.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub(crate) enum HopError {
    #[error("SHADER-HOP: no i32 constant 1 to size the volatile slot")]
    MissingOne,
    #[error("SHADER-HOP: the atomic value's type is unknown")]
    UnknownValueType,
    #[error("SHADER-HOP: the atomic's result type disagrees with its value")]
    ValueTypeMismatch,
    #[error("SHADER-HOP: the atomic is not in any block")]
    AtomicBlockMissing,
    #[error("SHADER-HOP: the hopped module does not re-emit: {0}")]
    Lower(#[from] riptide_dxil::bitcode::Error),
}

/// Re-emit `bitcode` with the private volatile hop, or `None` when the pattern
/// is absent (the bitcode is returned unchanged). A recognised pattern that
/// cannot be hopped or re-emitted is an error, never the unhopped bytes.
pub(crate) fn dependency_hop(bitcode: &[u8]) -> Result<Option<Vec<u8>>, HopError> {
    let Ok(mut module) = Module::parse(bitcode) else {
        return Ok(None);
    };
    hop(&mut module)
}

/// [`dependency_hop`] on an already parsed module; a failure is logged before
/// it is returned.
fn hop(module: &mut Module) -> Result<Option<Vec<u8>>, HopError> {
    let result = hop_module(module);
    if let Err(error) = &result {
        log_hop_error(error);
    }
    result
}

fn log_hop_error(error: &HopError) {
    eprintln!("{error}");
    #[cfg(test)]
    LAST_HOP_LOG.with(|slot| *slot.borrow_mut() = Some(error.to_string()));
}

#[cfg(test)]
thread_local! {
    static LAST_HOP_LOG: std::cell::RefCell<Option<String>> =
        const { std::cell::RefCell::new(None) };
}

fn hop_module(module: &mut Module) -> Result<Option<Vec<u8>>, HopError> {
    let Some(body_index) = module
        .functions
        .iter()
        .position(|function| function.body.is_some())
    else {
        return Ok(None);
    };
    let (atomic, atomic_value, value_ty) = {
        let body = module.functions[body_index]
            .body
            .as_ref()
            .expect("the body was just found");
        let defs = defs(body);
        let Some(atomic) = body
            .insts
            .iter()
            .enumerate()
            .filter(|(_, inst)| matches!(inst.op, Op::AtomicRmw { .. }))
            .map(|(index, _)| index)
            .next_back()
        else {
            return Ok(None);
        };
        let value = match &body.insts[atomic].op {
            Op::AtomicRmw { value, .. } => *value,
            _ => return Ok(None),
        };
        if !from_raw_load(module, body, &defs, value) {
            return Ok(None);
        }
        // The atomic's value is the slot's element: an i64 atomic gets an i64
        // slot, not the i32 one the #526 case happened to need.
        let value_ty = defs
            .get(&value.id)
            .and_then(|&index| body.insts[index].ty)
            .or_else(|| module.value_type(value.id))
            .ok_or(HopError::UnknownValueType)?;
        let atomic_ty = body.insts[atomic].ty.ok_or(HopError::ValueTypeMismatch)?;
        match (module.types.get(atomic_ty), module.types.get(value_ty)) {
            (Some(atomic), Some(value)) if atomic == value => {}
            _ => return Err(HopError::ValueTypeMismatch),
        }
        (atomic, value, value_ty)
    };

    let i32_ty = module.types.intern(TypeDef::Integer(32));
    let base = module.constants_base();
    let one = module
        .constants
        .defs
        .iter()
        .enumerate()
        .find_map(|(offset, c)| {
            (c.ty == i32_ty.0 && matches!(c.kind, ConstKind::Integer(1)))
                .then_some(base + offset as u32)
        })
        .ok_or(HopError::MissingOne)?;
    let (block, position) = {
        let body = module.functions[body_index]
            .body
            .as_ref()
            .expect("the body was just found");
        body.blocks
            .iter()
            .enumerate()
            .find_map(|(b, block)| {
                block
                    .body
                    .iter()
                    .position(|&index| index as usize == atomic)
                    .map(|p| (b, p))
            })
            .ok_or(HopError::AtomicBlockMissing)?
    };

    let body = module.functions[body_index]
        .body
        .as_mut()
        .expect("the body was just found");
    let next = body
        .insts
        .iter()
        .filter_map(|inst| inst.value)
        .max()
        .unwrap_or(0)
        + 1;
    let alloca_value = next;
    let load_value = next + 1;
    let ptr = ValueRef {
        id: alloca_value,
        declared: None,
    };
    // The re-emission writer fixes load/store/alloca alignment at 4 bytes
    // (`riptide-dxil-writer`), so carry that value rather than computing one
    // the writer will not emit.
    let align_log2 = 2;
    let alloca = body.insts.len() as u32;
    let store = alloca + 1;
    let load = alloca + 2;
    body.insts.push(Inst {
        value: Some(alloca_value),
        ty: None,
        op: Op::Alloca {
            ty: value_ty,
            size: ValueRef {
                id: one,
                declared: None,
            },
            align_log2,
        },
    });
    body.insts.push(Inst {
        value: None,
        ty: None,
        op: Op::Store {
            ptr,
            value: atomic_value,
            align_log2,
            volatile: true,
        },
    });
    body.insts.push(Inst {
        value: Some(load_value),
        ty: Some(value_ty),
        op: Op::Load {
            ptr,
            ty: value_ty,
            align_log2,
            volatile: true,
        },
    });
    // The store and load both live in the atomic's block, so every path into
    // that block executes the store immediately before the load. No single
    // predecessor is picked (the old placement missed the other paths).
    body.blocks[block].body.insert(position, store);
    body.blocks[block].body.insert(position + 1, load);
    body.blocks[0].body.insert(0, alloca);
    if let Op::AtomicRmw { value: operand, .. } = &mut body.insts[atomic].op {
        *operand = ValueRef {
            id: load_value,
            declared: None,
        };
    }
    lower_with(module, TypedLoadLowering::Keep)
        .map(Some)
        .map_err(HopError::Lower)
}

fn defs(body: &FunctionBody) -> HashMap<u32, usize> {
    body.insts
        .iter()
        .enumerate()
        .filter_map(|(index, inst)| inst.value.map(|value| (value, index)))
        .collect()
}

fn from_raw_load(
    module: &Module,
    body: &FunctionBody,
    defs: &HashMap<u32, usize>,
    value: ValueRef,
) -> bool {
    let mut id = value.id;
    for _ in 0..6 {
        let Some(&index) = defs.get(&id) else {
            return false;
        };
        match &body.insts[index].op {
            Op::Cast { value, .. } => id = value.id,
            Op::Bin { rhs, .. } => id = rhs.id,
            Op::Extract { aggregate, .. } => {
                let Some(&load) = defs.get(&aggregate.id) else {
                    return false;
                };
                let Op::Call { callee, .. } = &body.insts[load].op else {
                    return false;
                };
                return matches!(
                    call_name(module, callee.id),
                    Some("dx.op.rawBufferLoad.f32" | "dx.op.rawBufferLoad.i32")
                );
            }
            _ => return false,
        }
    }
    false
}

fn call_name(module: &Module, id: u32) -> Option<&str> {
    match module.values.get(id as usize)?.kind {
        riptide_dxil::module::ValueKind::Function(index) => {
            Some(module.functions.get(index as usize)?.name.as_str())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emit::bitcode::{Attr, Bin, Cast, Module as Writer, Rmw, Term};

    /// The #526 chain: a raw load through a bitcast and a subtraction.
    fn raw_value(
        m: &mut Writer,
        block: usize,
        zero: crate::emit::bitcode::V,
    ) -> crate::emit::bitcode::V {
        let i32t = m.int(32);
        let f32t = m.float();
        let ret = m.named_struct("dx.types.ResRet.f32", vec![f32t, f32t, f32t, f32t, i32t]);
        let raw_ty = m.func_ty(ret, vec![i32t, i32t, i32t, i32t]);
        m.ptr(raw_ty);
        let raw = m.function(
            "dx.op.rawBufferLoad.f32",
            raw_ty,
            Some(Attr::ReadOnly),
            false,
        );
        let loaded = m.call(block, raw, vec![zero, zero, zero, zero]);
        let data = m.extract(block, loaded, 0);
        let bits = m.cast(block, Cast::Bitcast, data, i32t);
        let one = m.i32(1);
        m.bin(block, Bin::Sub, one, bits)
    }

    fn two_predecessor_module() -> Writer {
        let mut m = Writer::default();
        let (void, i32t) = (m.void(), m.int(32));
        let main_ty = m.func_ty(void, vec![]);
        m.function("main", main_ty, None, true);
        let entry = m.new_block();
        let left = m.new_block();
        let right = m.new_block();
        let merge = m.new_block();
        let zero = m.i32(0);
        let value = raw_value(&mut m, entry, zero);
        let arr = m.array(1, i32t);
        let lds = m.global("lds", arr, 3);
        let at = m.element(merge, lds, zero);
        let _ = m.atomic(merge, Rmw::Add, at, value);
        let cond = m.bool(true);
        m.terminate(entry, Term::CondBr(cond, left, right));
        m.terminate(left, Term::Br(merge));
        m.terminate(right, Term::Br(merge));
        m.terminate(merge, Term::Ret);
        m
    }

    fn i64_module() -> Writer {
        let mut m = Writer::default();
        let (void, i64t) = (m.void(), m.int(64));
        let main_ty = m.func_ty(void, vec![]);
        m.function("main", main_ty, None, true);
        let block = m.new_block();
        let zero = m.i32(0);
        let _one = m.i32(1);
        let value = raw_value(&mut m, block, zero);
        let value = m.cast(block, Cast::ZExt, value, i64t);
        let arr = m.array(1, i64t);
        let lds = m.global("lds", arr, 3);
        let at = m.element(block, lds, zero);
        let _ = m.atomic(block, Rmw::Add, at, value);
        m.terminate(block, Term::Ret);
        m
    }

    fn body(bitcode: &[u8]) -> riptide_dxil::FunctionBody {
        let module = Module::parse(bitcode).expect("parse hopped bitcode");
        module
            .functions
            .iter()
            .find_map(|function| function.body.clone())
            .expect("function body")
    }

    #[test]
    fn a_two_predecessor_atomic_stores_before_its_load() {
        let bitcode = two_predecessor_module().write();
        let hopped = dependency_hop(&bitcode)
            .expect("the hop does not fail")
            .expect("the hop fires");
        let body = body(&hopped);
        let atomic = body
            .insts
            .iter()
            .position(|inst| matches!(inst.op, Op::AtomicRmw { .. }))
            .expect("atomic");
        let block = body
            .blocks
            .iter()
            .find(|block| block.body.contains(&(atomic as u32)))
            .expect("atomic block");
        let position = block
            .body
            .iter()
            .position(|&index| index as usize == atomic)
            .expect("atomic position");
        assert!(position >= 2, "the store and load must precede the atomic");
        let store = &body.insts[block.body[position - 2] as usize];
        let load = &body.insts[block.body[position - 1] as usize];
        let Op::Store {
            ptr: store_ptr,
            volatile: true,
            ..
        } = store.op
        else {
            panic!("the store must sit immediately before the load in the atomic's block");
        };
        let Op::Load {
            ptr: load_ptr,
            volatile: true,
            ..
        } = load.op
        else {
            panic!("the load must sit immediately before the atomic");
        };
        assert_eq!(store_ptr, load_ptr, "the store and load share the slot");
        let load_value = load.value.expect("the load has a value");
        let Op::AtomicRmw { value, .. } = &body.insts[atomic].op else {
            unreachable!()
        };
        assert_eq!(
            value.id, load_value,
            "the atomic must consume the hoisted load"
        );
    }

    #[test]
    fn an_i64_atomic_gets_an_i64_slot() {
        let bitcode = i64_module().write();
        let hopped = dependency_hop(&bitcode)
            .expect("the hop does not fail")
            .expect("the hop fires");
        let body = body(&hopped);
        let alloca = body
            .insts
            .iter()
            .find_map(|inst| match inst.op {
                Op::Alloca { ty, .. } => Some(ty),
                _ => None,
            })
            .expect("alloca");
        let (load_value, load_ty) = body
            .insts
            .iter()
            .find_map(|inst| match inst.op {
                Op::Load { ty, .. } => Some((inst.value?, ty)),
                _ => None,
            })
            .expect("load");
        assert_eq!(load_ty, alloca, "the load must use the atomic value's type");
        let atomic = body
            .insts
            .iter()
            .position(|inst| matches!(inst.op, Op::AtomicRmw { .. }))
            .expect("atomic");
        let Op::AtomicRmw { value, .. } = &body.insts[atomic].op else {
            unreachable!()
        };
        assert_eq!(
            value.id, load_value,
            "the atomic must consume the hoisted load"
        );
        let module = Module::parse(&hopped).expect("parse");
        assert_eq!(
            module.types.get(alloca),
            Some(&TypeDef::Integer(64)),
            "the i64 atomic needs an i64 slot"
        );
    }

    #[test]
    fn a_duplicate_structural_type_id_is_not_a_mismatch() {
        let bitcode = two_predecessor_module().write();
        let mut module = Module::parse(&bitcode).expect("parse");
        module.types.defs.push(TypeDef::Integer(32));
        let duplicate = riptide_dxil::TyId((module.types.defs.len() - 1) as u32);
        let body = module
            .functions
            .iter_mut()
            .find_map(|function| function.body.as_mut())
            .expect("function body");
        let atomic = body
            .insts
            .iter()
            .position(|inst| matches!(inst.op, Op::AtomicRmw { .. }))
            .expect("atomic");
        body.insts[atomic].ty = Some(duplicate);
        let hopped = hop(&mut module)
            .expect("type ids are compared by structure")
            .expect("the hop fires");
        assert!(!hopped.is_empty());
    }

    #[test]
    fn a_failed_re_emission_is_a_named_shader_hop_error() {
        let bitcode = two_predecessor_module().write();
        let mut module = Module::parse(&bitcode).expect("parse");
        let body = module
            .functions
            .iter_mut()
            .find_map(|function| function.body.as_mut())
            .expect("function body");
        // `extractelement` parses but the re-emission rejects it, so the hop
        // reaches the lower failure instead of declining for a missing pattern.
        let index = body.insts.len() as u32;
        body.insts.push(Inst {
            value: None,
            ty: None,
            op: Op::ExtractElement {
                vector: ValueRef {
                    id: 0,
                    declared: None,
                },
                index: ValueRef {
                    id: 0,
                    declared: None,
                },
            },
        });
        body.blocks[0].body.push(index);
        let error = hop(&mut module).expect_err("the hop must not fall back");
        assert!(
            error.to_string().starts_with("SHADER-HOP"),
            "the error must be named: {error}"
        );
        let logged = LAST_HOP_LOG
            .with(|slot| slot.borrow_mut().take())
            .expect("the failure is logged");
        assert!(
            logged.starts_with("SHADER-HOP"),
            "the log line must be named: {logged}"
        );
    }
}
