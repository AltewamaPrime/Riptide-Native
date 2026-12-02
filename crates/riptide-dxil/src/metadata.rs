//! The module's metadata: strings, value operands, nodes and named nodes.
//!
//! Metadata IDs are assigned by record order, one per string/value/node
//! record. `NAME` sets the name the next `NAMED_NODE` uses; `KIND` defines the
//! LLVM metadata kinds and consumes no ID. Node operands are 1-based (0 is
//! null); a named node's operands are direct IDs, as LLVM 3.7 writes them.

use crate::bitcode::{Block, Error};
use crate::types::record_values;

pub const METADATA_BLOCK: u64 = 15;

const MD_STRING: u64 = 1;
const MD_VALUE: u64 = 2;
const MD_NODE: u64 = 3;
const MD_NAME: u64 = 4;
const MD_DISTINCT_NODE: u64 = 5;
const MD_KIND: u64 = 6;
const MD_NAMED_NODE: u64 = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MdDef {
    String(String),
    Value {
        ty: u32,
        value: u32,
    },
    Node(Vec<Option<u32>>),
    DistinctNode(Vec<Option<u32>>),
    /// A metadata record this reader does not decode yet, by record code.
    Unknown(u64),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Metadata {
    pub defs: Vec<MdDef>,
    /// Named nodes by name, holding metadata definition IDs.
    pub named: Vec<(String, Vec<u32>)>,
    /// `!llvm.module.flags`-style kind declarations: (id, name).
    pub kinds: Vec<(u32, String)>,
}

impl Metadata {
    /// Parses every `METADATA_BLOCK` child. Definitions keep block order, so
    /// their IDs match the writer's creation order.
    pub fn parse(children: &[Block]) -> Result<Self, Error> {
        let mut metadata = Self::default();
        let mut pending_name: Option<String> = None;
        for block in children.iter().filter(|child| child.id == METADATA_BLOCK) {
            for record in &block.records {
                let values = record_values(record);
                match record.code {
                    MD_STRING => metadata.defs.push(MdDef::String(text(&values)?)),
                    MD_VALUE => metadata.defs.push(MdDef::Value {
                        ty: *values.first().ok_or(Error::BadRecord)? as u32,
                        value: *values.get(1).ok_or(Error::BadRecord)? as u32,
                    }),
                    MD_NODE => metadata.defs.push(MdDef::Node(node_operands(&values))),
                    MD_DISTINCT_NODE => metadata
                        .defs
                        .push(MdDef::DistinctNode(node_operands(&values))),
                    MD_NAME => pending_name = Some(text(&values)?),
                    MD_NAMED_NODE => {
                        let name = pending_name.take().ok_or(Error::BadRecord)?;
                        let nodes = values.iter().map(|&value| value as u32).collect();
                        metadata.named.push((name, nodes));
                    }
                    MD_KIND => metadata.kinds.push((
                        *values.first().ok_or(Error::BadRecord)? as u32,
                        text(values.get(1..).ok_or(Error::BadRecord)?)?,
                    )),
                    code => metadata.defs.push(MdDef::Unknown(code)),
                }
            }
        }
        Ok(metadata)
    }
}

fn node_operands(values: &[u64]) -> Vec<Option<u32>> {
    values
        .iter()
        .map(|&value| {
            if value == 0 {
                None
            } else {
                Some(value as u32 - 1)
            }
        })
        .collect()
}

fn text(values: &[u64]) -> Result<String, Error> {
    let bytes: Vec<u8> = values.iter().map(|&value| value as u8).collect();
    String::from_utf8(bytes).map_err(|_| Error::BadRecord)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bitcode::{Operand, Record};

    fn record(code: u64, operands: Vec<Operand>) -> Record {
        Record { code, operands }
    }

    fn chars(text: &str) -> Operand {
        Operand::Array(text.bytes().map(u64::from).collect())
    }

    fn value(value: u64) -> Operand {
        Operand::Value(value)
    }

    #[test]
    fn parses_strings_values_nodes_and_names() {
        let block = Block {
            id: METADATA_BLOCK,
            records: vec![
                record(MD_STRING, vec![chars("dx.version")]),
                record(MD_NODE, vec![value(1)]),
                record(MD_VALUE, vec![value(1), value(0)]),
                record(MD_NAME, vec![chars("dx.version")]),
                record(MD_NAMED_NODE, vec![value(1)]),
                record(MD_KIND, vec![value(0), chars("dbg")]),
            ],
            children: Vec::new(),
        };
        let metadata = Metadata::parse(&[block]).expect("metadata");
        assert_eq!(metadata.defs.len(), 3);
        assert_eq!(metadata.defs[0], MdDef::String("dx.version".into()));
        assert_eq!(metadata.defs[1], MdDef::Node(vec![Some(0)]));
        assert_eq!(metadata.defs[2], MdDef::Value { ty: 1, value: 0 });
        assert_eq!(metadata.named, vec![("dx.version".into(), vec![1])]);
        assert_eq!(metadata.kinds, vec![(0, "dbg".into())]);
    }

    #[test]
    fn a_zero_operand_is_null() {
        let block = Block {
            id: METADATA_BLOCK,
            records: vec![record(MD_NODE, vec![value(0), value(2)])],
            children: Vec::new(),
        };
        let metadata = Metadata::parse(&[block]).expect("metadata");
        assert_eq!(metadata.defs[0], MdDef::Node(vec![None, Some(1)]));
    }

    #[test]
    fn a_named_node_without_a_name_is_rejected() {
        let block = Block {
            id: METADATA_BLOCK,
            records: vec![record(MD_NAMED_NODE, vec![value(0)])],
            children: Vec::new(),
        };
        assert_eq!(Metadata::parse(&[block]), Err(Error::BadRecord));
    }
}
