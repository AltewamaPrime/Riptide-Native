//! The console module's first typed fields: target triple and data layout.
//!
//! The triple and data layout are `Array` records of 8-bit characters (not the
//! char6 used for identifiers). Later steps add types, constants, functions,
//! instructions and metadata; this reader keeps the whole block tree so the
//! converter can walk it.

use crate::bitcode::{self, Block, Error, Operand};

pub const MODULE_BLOCK: u64 = 8;
pub const MODULE_TRIPLE: u64 = 2;
pub const MODULE_DATA_LAYOUT: u64 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Module {
    pub triple: String,
    pub data_layout: String,
    pub root: Block,
}

impl Module {
    /// Reads a console DXIL 3.7 module and its first two strings.
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        let root = bitcode::parse(bytes)?;
        let module = find_module(&root).ok_or(Error::NoModule)?;
        let triple = record_string(module, MODULE_TRIPLE).unwrap_or_default();
        let data_layout = record_string(module, MODULE_DATA_LAYOUT).unwrap_or_default();
        Ok(Self {
            triple,
            data_layout,
            root,
        })
    }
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
