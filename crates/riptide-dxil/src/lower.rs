//! Maps the decoded console module onto the writer's typed module.
//!
//! The mapping is structural: module values, then constants (module and
//! function-local), then the body's blocks and instructions, then metadata.
//! The writer renumbers everything, so the decoded value IDs are only a lookup
//! table here.

use std::collections::{HashMap, HashSet};

use riptide_dxil_writer as w;

use crate::bitcode::Error;
use crate::constants::{ConstKind, Constant};
use crate::function::{FunctionBody, Inst, Op, Term, ValueRef};
use crate::metadata::MdDef;
use crate::module::{Module, ValueKind};
use crate::types::{TyId, TypeDef};

/// Re-emits `source` through the writer. The result is an LLVM 3.7 module with
/// the source's triple and data layout.
pub fn lower(source: &Module) -> Result<Vec<u8>, Error> {
    let mut lowerer = Lowerer {
        source,
        target: w::Module::default(),
        types: HashMap::new(),
        building: HashSet::new(),
        values: HashMap::new(),
        blocks: Vec::new(),
    };
    lowerer.run()?;
    Ok(lowerer
        .target
        .write(w::Target::new(&source.triple, &source.data_layout)))
}

struct Lowerer<'a> {
    source: &'a Module,
    target: w::Module,
    types: HashMap<u32, w::Ty>,
    building: HashSet<u32>,
    values: HashMap<u32, w::V>,
    blocks: Vec<usize>,
}

impl Lowerer<'_> {
    fn run(&mut self) -> Result<(), Error> {
        self.module_values()?;
        self.constants()?;
        self.body()?;
        self.metadata()
    }

    fn module_values(&mut self) -> Result<(), Error> {
        let source = self.source;
        for (id, value) in source.values.iter().enumerate() {
            let mapped = match value.kind {
                ValueKind::Function(index) => {
                    let function = &source.functions[index as usize];
                    let ty = self.ty(function.ty)?;
                    // `type_of` on a function value needs its pointer type.
                    self.target.ptr(ty);
                    self.target.function(
                        &function.name,
                        ty,
                        attribute(function.param_attrs)?,
                        !function.declaration,
                    )
                }
                ValueKind::Global(_) => {
                    return Err(Error::Unsupported("global variables".into()));
                }
                ValueKind::Alias => {
                    return Err(Error::Unsupported("aliases".into()));
                }
            };
            self.values.insert(id as u32, mapped);
        }
        Ok(())
    }

    fn constants(&mut self) -> Result<(), Error> {
        let source = self.source;
        for (offset, constant) in source.constants.defs.iter().enumerate() {
            let mapped = self.constant(constant)?;
            self.values
                .insert(source.constants_base() + offset as u32, mapped);
        }
        for body in bodies(source) {
            let base = body.value_base - body.constants.defs.len() as u32;
            for (offset, constant) in body.constants.defs.iter().enumerate() {
                let mapped = self.constant(constant)?;
                self.values.insert(base + offset as u32, mapped);
            }
        }
        Ok(())
    }

    fn constant(&mut self, constant: &Constant) -> Result<w::V, Error> {
        let ty_id = TyId(constant.ty);
        let ty = self.ty(ty_id)?;
        let def = self.source.types.get(ty_id);
        Ok(match &constant.kind {
            ConstKind::Undef => self.target.undef(ty),
            ConstKind::Null => match def {
                Some(TypeDef::Integer(_)) => self.target.int_const(ty, 0),
                Some(TypeDef::Float) => self.target.f32(0),
                _ => self.target.undef(ty),
            },
            ConstKind::Integer(value) => self.target.int_const(ty, *value),
            ConstKind::Float(bits) => match def {
                Some(TypeDef::Float) => self.target.f32(*bits as u32),
                _ => return Err(Error::Unsupported("non-float floating constant".into())),
            },
            ConstKind::Aggregate(ids) => {
                let fields: Vec<w::V> = ids
                    .iter()
                    .map(|&id| self.value_id(id))
                    .collect::<Result<_, _>>()?;
                self.target.aggregate(ty, &fields)
            }
            other => {
                return Err(Error::Unsupported(format!("constant {other:?}")));
            }
        })
    }

    fn body(&mut self) -> Result<(), Error> {
        let source = self.source;
        let mut bodies = bodies(source);
        let body = bodies
            .next()
            .ok_or_else(|| Error::Unsupported("a module without a function body".into()))?;
        if bodies.next().is_some() {
            return Err(Error::Unsupported("more than one function body".into()));
        }
        self.blocks = (0..body.block_count)
            .map(|_| self.target.new_block())
            .collect();
        let mut deferred: Vec<(w::V, Vec<(u32, usize)>)> = Vec::new();

        for (index, block) in body.blocks.iter().enumerate() {
            let wb = self.blocks[index];
            for &inst_index in &block.phis {
                let inst = &body.insts[inst_index as usize];
                let ty = self.ty(inst.ty.ok_or(Error::BadRecord)?)?;
                let phi = self.target.phi(wb, ty);
                if let Some(value) = inst.value {
                    self.values.insert(value, phi);
                }
                let Op::Phi(incoming) = &inst.op else {
                    return Err(Error::BadRecord);
                };
                deferred.push((
                    phi,
                    incoming
                        .iter()
                        .map(|(value, block)| (value.id, self.blocks[*block as usize]))
                        .collect(),
                ));
            }
            for &inst_index in &block.body {
                let inst = &body.insts[inst_index as usize];
                if let Some(mapped) = self.instruction(wb, inst)?
                    && let Some(value) = inst.value
                {
                    self.values.insert(value, mapped);
                }
            }
            let term = block.term.as_ref().ok_or(Error::BadRecord)?;
            let mapped = self.term(term)?;
            self.target.terminate(wb, mapped);
        }

        for (phi, incoming) in deferred {
            let incoming = incoming
                .into_iter()
                .map(|(value, block)| Ok((self.value_id(value)?, block)))
                .collect::<Result<Vec<_>, Error>>()?;
            self.target.set_phi(phi, incoming);
        }
        Ok(())
    }

    fn instruction(&mut self, block: usize, inst: &Inst) -> Result<Option<w::V>, Error> {
        let mapped = match &inst.op {
            Op::Bin { op, lhs, rhs } => {
                self.target
                    .bin(block, binary(*op)?, self.value(lhs)?, self.value(rhs)?)
            }
            Op::Cast { op, value, to } => {
                let to = self.ty(*to)?;
                self.target.cast(block, cast(*op)?, self.value(value)?, to)
            }
            Op::Cmp { pred, lhs, rhs } => {
                self.target
                    .cmp(block, *pred, self.value(lhs)?, self.value(rhs)?)
            }
            Op::Select {
                cond,
                then_value,
                else_value,
            } => self.target.select(
                block,
                self.value(cond)?,
                self.value(then_value)?,
                self.value(else_value)?,
            ),
            Op::Extract { aggregate, indices } => {
                let mut value = self.value(aggregate)?;
                for &index in indices {
                    value = self.target.extract(block, value, index);
                }
                value
            }
            Op::InsertValue {
                aggregate,
                value,
                indices,
            } => self.target.insert_value(
                block,
                self.value(aggregate)?,
                self.value(value)?,
                indices.clone(),
            ),
            Op::Call { callee, args, .. } => {
                let callee = self.value(callee)?;
                let args = args
                    .iter()
                    .map(|arg| self.value(arg))
                    .collect::<Result<Vec<_>, _>>()?;
                self.target.call(block, callee, args)
            }
            Op::Gep {
                source,
                base,
                indices,
                ..
            } => {
                let source = self.ty(*source)?;
                let base = self.value(base)?;
                let indices = indices
                    .iter()
                    .map(|index| self.value(index))
                    .collect::<Result<Vec<_>, _>>()?;
                self.target.gep(block, source, base, indices)
            }
            Op::Load { ptr, .. } => self.target.load(block, self.value(ptr)?),
            Op::Store { ptr, value, .. } => {
                let ptr = self.value(ptr)?;
                let value = self.value(value)?;
                self.target.store(block, ptr, value);
                return Ok(None);
            }
            Op::Alloca { ty, size, .. } => {
                let ty = self.ty(*ty)?;
                self.target.alloca(block, ty, self.value(size)?)
            }
            Op::Phi(_) => return Err(Error::BadRecord),
            Op::ExtractElement { .. } => {
                return Err(Error::Unsupported("extractelement".into()));
            }
            Op::Terminator => return Err(Error::BadRecord),
        };
        Ok(Some(mapped))
    }

    fn term(&mut self, term: &Term) -> Result<w::Term, Error> {
        Ok(match term {
            Term::Ret(None) => w::Term::Ret,
            Term::Ret(Some(_)) => {
                return Err(Error::Unsupported("a function returning a value".into()));
            }
            Term::Br(target) => w::Term::Br(self.blocks[*target as usize]),
            Term::CondBr {
                cond,
                then_block,
                else_block,
            } => w::Term::CondBr(
                self.value(cond)?,
                self.blocks[*then_block as usize],
                self.blocks[*else_block as usize],
            ),
            Term::Switch {
                cond,
                default,
                cases,
            } => w::Term::Switch {
                cond: self.value(cond)?,
                default: self.blocks[*default as usize],
                cases: cases
                    .iter()
                    .map(|&(value, block)| Ok((self.value_id(value)?, self.blocks[block as usize])))
                    .collect::<Result<_, Error>>()?,
            },
            Term::Unreachable => {
                return Err(Error::Unsupported("unreachable terminators".into()));
            }
        })
    }

    fn metadata(&mut self) -> Result<(), Error> {
        let source = self.source;
        let mut defs: Vec<w::Md> = Vec::with_capacity(source.metadata.defs.len());
        for def in &source.metadata.defs {
            let md = match def {
                MdDef::String(text) => self.target.md_str(text),
                MdDef::Value { value, .. } => self.target.md_value(self.value_id(*value)?),
                MdDef::Node(operands) => {
                    let mut mapped = Vec::with_capacity(operands.len());
                    for operand in operands {
                        mapped.push(match operand {
                            None => None,
                            Some(id) => Some(*defs.get(*id as usize).ok_or(Error::BadRecord)?),
                        });
                    }
                    self.target.md_node(mapped)
                }
                MdDef::DistinctNode(_) => {
                    return Err(Error::Unsupported("distinct metadata nodes".into()));
                }
                MdDef::Unknown(code) => {
                    return Err(Error::Unsupported(format!("metadata record {code}")));
                }
            };
            defs.push(md);
        }
        for (name, nodes) in &source.metadata.named {
            let nodes = nodes
                .iter()
                .map(|&id| defs.get(id as usize).copied().ok_or(Error::BadRecord))
                .collect::<Result<Vec<_>, _>>()?;
            self.target.named_md(name, nodes);
        }
        Ok(())
    }

    fn ty(&mut self, id: TyId) -> Result<w::Ty, Error> {
        if let Some(&ty) = self.types.get(&id.0) {
            return Ok(ty);
        }
        if !self.building.insert(id.0) {
            return Err(Error::Unsupported("a recursive type".into()));
        }
        let def = self.source.types.get(id).ok_or(Error::BadRecord)?.clone();
        let ty = match def {
            TypeDef::Void => self.target.void(),
            TypeDef::Float => self.target.float(),
            TypeDef::Double => self.target.double(),
            TypeDef::Integer(width) => self.target.int(width),
            TypeDef::Pointer(to, space) => {
                let to = self.ty(to)?;
                self.target.ptr_in(to, space)
            }
            TypeDef::Array(count, element) => {
                let element = self.ty(element)?;
                self.target.array(count, element)
            }
            TypeDef::Vector(count, element) => {
                let element = self.ty(element)?;
                self.target.vector(count, element)
            }
            TypeDef::Struct { name, fields } => {
                let fields = fields
                    .iter()
                    .map(|&field| self.ty(field))
                    .collect::<Result<Vec<_>, _>>()?;
                match name {
                    Some(name) => self.target.named_struct(&name, fields),
                    None => self.target.struct_ty(fields),
                }
            }
            TypeDef::Function {
                vararg,
                ret,
                params,
            } => {
                if vararg {
                    return Err(Error::Unsupported("a vararg function type".into()));
                }
                let ret = self.ty(ret)?;
                let params = params
                    .iter()
                    .map(|&param| self.ty(param))
                    .collect::<Result<Vec<_>, _>>()?;
                self.target.func_ty(ret, params)
            }
            other => {
                return Err(Error::Unsupported(format!("type {other:?}")));
            }
        };
        self.building.remove(&id.0);
        self.types.insert(id.0, ty);
        Ok(ty)
    }

    fn value(&self, value: &ValueRef) -> Result<w::V, Error> {
        self.value_id(value.id)
    }

    fn value_id(&self, id: u32) -> Result<w::V, Error> {
        self.values.get(&id).copied().ok_or(Error::UnknownValue(id))
    }
}

fn bodies(source: &Module) -> impl Iterator<Item = &FunctionBody> {
    source
        .functions
        .iter()
        .filter_map(|function| function.body.as_ref())
}

fn attribute(id: u32) -> Result<Option<w::Attr>, Error> {
    Ok(match id {
        0 => None,
        1 => Some(w::Attr::ReadNone),
        2 => Some(w::Attr::NoUnwind),
        3 => Some(w::Attr::ReadOnly),
        4 => Some(w::Attr::NoDuplicate),
        other => {
            return Err(Error::Unsupported(format!(
                "parameter attribute group {other}"
            )));
        }
    })
}

fn binary(code: u8) -> Result<w::Bin, Error> {
    Ok(match code {
        0 => w::Bin::Add,
        1 => w::Bin::Sub,
        2 => w::Bin::Mul,
        3 => w::Bin::UDiv,
        4 => w::Bin::SDiv,
        5 => w::Bin::URem,
        6 => w::Bin::SRem,
        7 => w::Bin::Shl,
        8 => w::Bin::LShr,
        9 => w::Bin::AShr,
        10 => w::Bin::And,
        11 => w::Bin::Or,
        12 => w::Bin::Xor,
        other => {
            return Err(Error::Unsupported(format!("binary opcode {other}")));
        }
    })
}

fn cast(code: u8) -> Result<w::Cast, Error> {
    Ok(match code {
        0 => w::Cast::Trunc,
        1 => w::Cast::ZExt,
        2 => w::Cast::SExt,
        3 => w::Cast::FpToUi,
        4 => w::Cast::FpToSi,
        5 => w::Cast::UiToFp,
        6 => w::Cast::SiToFp,
        7 => w::Cast::FpTrunc,
        8 => w::Cast::FpExt,
        9 => w::Cast::PtrToInt,
        10 => w::Cast::IntToPtr,
        11 => w::Cast::Bitcast,
        12 => w::Cast::AddrSpaceCast,
        other => {
            return Err(Error::Unsupported(format!("cast opcode {other}")));
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lowers_a_written_module_back_through_the_reader() {
        let mut module = w::Module::default();
        let void = module.void();
        let main_ty = module.func_ty(void, vec![]);
        module.function("main", main_ty, None, true);
        let i32_ty = module.int(32);
        let callee_ty = module.func_ty(void, vec![i32_ty]);
        let callee = module.function("callee", callee_ty, Some(w::Attr::NoUnwind), false);
        let arg = module.i32(7);
        let entry = module.new_block();
        module.call(entry, callee, vec![arg]);
        module.terminate(entry, w::Term::Ret);

        let bytes = module.write(w::Target::host());
        let source = Module::parse(&bytes).expect("read the writer's module");
        let lowered = lower(&source).expect("lower");
        assert_eq!(&lowered[..6], b"BC\xC0\xDE\x21\x0C");

        let read = Module::parse(&lowered).expect("read the lowered module");
        assert_eq!(read.triple, "dxil-ms-dx");
        assert_eq!(read.functions.len(), 2);
        assert_eq!(read.functions[0].name, "main");
        let body = read.functions[0].body.as_ref().expect("main body");
        assert_eq!(body.insts.len(), 2);
        let Op::Call { callee, args, .. } = &body.insts[0].op else {
            panic!("expected the call first");
        };
        assert_eq!(args.len(), 1);
        assert_eq!(
            read.functions
                .iter()
                .find(|function| function.name == "callee")
                .map(|function| function.declaration),
            Some(true)
        );
        assert!(callee.id < read.values.len() as u32);
    }

    #[test]
    fn rejects_an_unknown_binary_opcode() {
        assert_eq!(
            binary(99),
            Err(Error::Unsupported("binary opcode 99".into()))
        );
    }
}
