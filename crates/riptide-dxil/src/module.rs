//! The console module's typed view: target strings, types, module-level values,
//! constants and function bodies.
//!
//! Value IDs follow DXIL's layout: globals, functions and aliases first (in
//! module-record order), then the module constants, then each function's local
//! constants and instructions. This is the input the converter maps to the
//! writer's typed module.

use crate::bitcode::{self, Block, Error, Operand};
use crate::constants::{CONSTANTS_BLOCK, ConstantTable};
use crate::function::{FUNCTION_BLOCK, FunctionBody};
use crate::metadata::Metadata;
use crate::types::{TYPE_BLOCK, TyId, TypeTable, record_values};

pub const MODULE_BLOCK: u64 = 8;
pub const MODULE_TRIPLE: u64 = 2;
pub const MODULE_DATA_LAYOUT: u64 = 3;
pub const MODULE_GLOBAL: u64 = 7;
pub const MODULE_FUNCTION: u64 = 8;
pub const MODULE_ALIAS: u64 = 9;
pub const VALUE_SYMTAB_BLOCK: u64 = 14;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    Global(u32),
    Function(u32),
    Alias,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Value {
    pub ty: TyId,
    pub kind: ValueKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Function {
    pub name: String,
    pub ty: TyId,
    pub declaration: bool,
    pub param_attrs: u32,
    pub body: Option<FunctionBody>,
}

/// A module global's pointee type and `MODULE_GLOBAL` address space.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Global {
    pub ty: TyId,
    pub space: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Module {
    pub triple: String,
    pub data_layout: String,
    pub types: TypeTable,
    /// Module-level values by ID (globals, functions, aliases).
    pub values: Vec<Value>,
    /// Globals in value-ID order, with the `MODULE_GLOBAL` address space.
    pub globals: Vec<Global>,
    pub functions: Vec<Function>,
    /// Module constants, at value IDs `values.len()..`.
    pub constants: ConstantTable,
    pub metadata: Metadata,
    pub root: Block,
}

impl Module {
    /// Reads a console DXIL 3.7 module into its typed view.
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        let root = bitcode::parse(bytes)?;
        let module = find_module(&root).ok_or(Error::NoModule)?.clone();
        Self::assemble(&module, root)
    }

    /// The value ID of the first module constant.
    pub fn constants_base(&self) -> u32 {
        self.values.len() as u32
    }

    pub fn value_type(&self, id: u32) -> Option<TyId> {
        if let Some(value) = self.values.get(id as usize) {
            return Some(value.ty);
        }
        self.constants
            .defs
            .get((id - self.constants_base()) as usize)
            .map(|constant| TyId(constant.ty))
    }

    fn assemble(module: &Block, root: Block) -> Result<Self, Error> {
        let triple = record_string(module, MODULE_TRIPLE).unwrap_or_default();
        let data_layout = record_string(module, MODULE_DATA_LAYOUT).unwrap_or_default();
        let mut types = module
            .children
            .iter()
            .find(|child| child.id == TYPE_BLOCK)
            .map(TypeTable::parse)
            .transpose()?
            .unwrap_or_default();

        let names = symbol_names(module)?;
        let mut values = Vec::new();
        let mut globals = Vec::new();
        let mut functions = Vec::new();
        for record in &module.records {
            let operands = record_values(record);
            match record.code {
                MODULE_GLOBAL => {
                    let ty = *operands.first().ok_or(Error::BadRecord)? as u32;
                    // [type, address space << 2 | explicit type | constant, ...]
                    let space = (operands.get(1).copied().unwrap_or(0) >> 2) as u32;
                    values.push(Value {
                        ty: TyId(ty),
                        kind: ValueKind::Global(values.len() as u32),
                    });
                    globals.push(Global {
                        ty: TyId(ty),
                        space,
                    });
                }
                MODULE_FUNCTION => {
                    let ty = *operands.first().ok_or(Error::BadRecord)? as u32;
                    let declaration = operands.get(2).copied().unwrap_or(0) != 0;
                    let param_attrs = operands.get(4).copied().unwrap_or(0) as u32;
                    let id = values.len() as u32;
                    let index = functions.len() as u32;
                    values.push(Value {
                        ty: TyId(ty),
                        kind: ValueKind::Function(index),
                    });
                    functions.push(Function {
                        name: names
                            .get(id as usize)
                            .cloned()
                            .flatten()
                            .unwrap_or_default(),
                        ty: TyId(ty),
                        declaration,
                        param_attrs,
                        body: None,
                    });
                }
                MODULE_ALIAS => {
                    let ty = *operands.first().ok_or(Error::BadRecord)? as u32;
                    values.push(Value {
                        ty: TyId(ty),
                        kind: ValueKind::Alias,
                    });
                }
                _ => {}
            }
        }

        let metadata = Metadata::parse(&module.children)?;
        let constants = module
            .children
            .iter()
            .find(|child| child.id == CONSTANTS_BLOCK)
            .map(ConstantTable::parse)
            .transpose()?
            .unwrap_or_default();
        let value_base = (values.len() + constants.defs.len()) as u32;
        let module_values = module_value_types(&values, &constants);

        // One body per definition, in module order.
        let mut bodies = module
            .children
            .iter()
            .filter(|child| child.id == FUNCTION_BLOCK);
        for function in &mut functions {
            if function.declaration {
                continue;
            }
            let block = bodies.next().ok_or(Error::BadRecord)?;
            function.body = Some(FunctionBody::parse(
                block,
                &module_values,
                value_base,
                &mut types,
            )?);
        }
        if bodies.next().is_some() {
            return Err(Error::BadRecord);
        }

        Ok(Self {
            triple,
            data_layout,
            types,
            values,
            globals,
            functions,
            constants,
            metadata,
            root,
        })
    }
}

/// The types of every module value, constants included, by value ID.
fn module_value_types(values: &[Value], constants: &ConstantTable) -> Vec<TyId> {
    let mut types: Vec<TyId> = values.iter().map(|value| value.ty).collect();
    types.extend(constants.defs.iter().map(|constant| TyId(constant.ty)));
    types
}

fn find_module(block: &Block) -> Option<&Block> {
    if block.id == MODULE_BLOCK {
        return Some(block);
    }
    block.children.iter().find_map(find_module)
}

fn record_string(block: &Block, code: u64) -> Option<String> {
    let record = block.records.iter().find(|record| record.code == code)?;
    let values: Vec<u64> = match record.operands.as_slice() {
        [Operand::Array(values)] => values.clone(),
        [Operand::Blob(values)] => values.iter().map(|&byte| u64::from(byte)).collect(),
        operands => operands
            .iter()
            .filter_map(|operand| match operand {
                Operand::Value(value) => Some(*value),
                _ => None,
            })
            .collect(),
    };
    let bytes: Vec<u8> = values.into_iter().map(|value| value as u8).collect();
    String::from_utf8(bytes).ok()
}

/// Names from `VALUE_SYMTAB_BLOCK`, indexed by value ID.
fn symbol_names(module: &Block) -> Result<Vec<Option<String>>, Error> {
    let mut names: Vec<Option<String>> = Vec::new();
    let Some(symtab) = module
        .children
        .iter()
        .find(|child| child.id == VALUE_SYMTAB_BLOCK)
    else {
        return Ok(names);
    };
    for record in &symtab.records {
        // VST_ENTRY: [id, name chars...]
        if record.code != 1 {
            continue;
        }
        let values = record_values(record);
        let raw_id = *values.first().ok_or(Error::BadRecord)?;
        if raw_id > bitcode::MAX_COUNT {
            return Err(Error::CountTooLarge(raw_id));
        }
        let id = raw_id as usize;
        let bytes: Vec<u8> = values.iter().skip(1).map(|&value| value as u8).collect();
        let name = String::from_utf8(bytes).map_err(|_| Error::BadRecord)?;
        if names.len() <= id {
            names.resize(id + 1, None);
        }
        names[id] = Some(name);
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bitcode::Record;
    use crate::constants::ConstKind;

    fn record(code: u64, values: &[u64]) -> Record {
        Record {
            code,
            operands: values.iter().map(|&value| Operand::Value(value)).collect(),
        }
    }

    fn string_record(code: u64, text: &str) -> Record {
        Record {
            code,
            operands: vec![Operand::Array(text.bytes().map(u64::from).collect())],
        }
    }

    fn named_record(id: u64, text: &str) -> Record {
        Record {
            code: 1,
            operands: vec![
                Operand::Value(id),
                Operand::Array(text.bytes().map(u64::from).collect()),
            ],
        }
    }

    #[test]
    fn symbol_table_rejects_an_out_of_range_id() {
        for id in [1u64 << 32, u64::MAX] {
            let module = Block {
                id: MODULE_BLOCK,
                records: Vec::new(),
                children: vec![Block {
                    id: VALUE_SYMTAB_BLOCK,
                    records: vec![named_record(id, "x")],
                    children: Vec::new(),
                }],
            };
            assert!(matches!(
                symbol_names(&module),
                Err(Error::CountTooLarge(actual)) if actual == id
            ));
        }
    }

    #[test]
    fn assembles_values_constants_and_a_body() {
        // type 0 = void, 1 = void(), 2 = i32
        let types = Block {
            id: TYPE_BLOCK,
            records: vec![
                record(1, &[3]),
                record(2, &[]),
                record(21, &[0, 0]),
                record(7, &[32]),
            ],
            children: Vec::new(),
        };
        let constants = Block {
            id: CONSTANTS_BLOCK,
            records: vec![record(1, &[2]), record(4, &[64])],
            children: Vec::new(),
        };
        let body = Block {
            id: FUNCTION_BLOCK,
            records: vec![
                record(1, &[1]),
                // call @main with an explicit function type; callee delta 2
                // (instruction ID 2 back to function value 0).
                record(34, &[0, 1 << 15, 1, 2]),
                record(10, &[]),
            ],
            children: Vec::new(),
        };
        let symtab = Block {
            id: VALUE_SYMTAB_BLOCK,
            records: vec![named_record(0, "main")],
            children: Vec::new(),
        };
        let module = Block {
            id: MODULE_BLOCK,
            records: vec![
                record(1, &[1]),
                string_record(MODULE_TRIPLE, "dxil-ms-xb2"),
                string_record(MODULE_DATA_LAYOUT, "e-m:e-p:32:32"),
                record(MODULE_FUNCTION, &[1, 0, 0, 0, 0]),
            ],
            children: vec![types, constants, symtab, body],
        };
        let parsed = Module::assemble(&module, module.clone()).expect("module");
        assert_eq!(parsed.triple, "dxil-ms-xb2");
        assert_eq!(parsed.functions.len(), 1);
        assert_eq!(parsed.functions[0].name, "main");
        assert!(!parsed.functions[0].declaration);
        assert_eq!(parsed.constants.defs.len(), 1);
        assert_eq!(parsed.constants.defs[0].kind, ConstKind::Integer(32));
        assert_eq!(parsed.constants_base(), 1);
        let body = parsed.functions[0].body.as_ref().expect("body");
        // One module value + one module constant => instructions start at 2.
        assert_eq!(body.value_base, 2);
        assert_eq!(body.insts.len(), 2);
        assert_eq!(body.insts[0].value, None);
        assert_eq!(body.blocks[0].term, Some(crate::function::Term::Ret(None)));
    }
}
