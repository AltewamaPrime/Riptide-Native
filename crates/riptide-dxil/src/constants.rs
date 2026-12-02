//! The constants table from a DXIL 3.7 `CONSTANTS_BLOCK`.
//!
//! The block maintains an implicit current type: `SETTYPE` changes it and does
//! not create a value; every other record appends one constant. Value IDs are
//! assigned in that order, so `ConstantTable::defs[i]` is the constant at value
//! id `base + i`, where `base` is supplied by the caller (module or function).

use crate::bitcode::{Block, Error};
use crate::types::record_values;

pub const CONSTANTS_BLOCK: u64 = 11;

pub const CST_SETTYPE: u64 = 1;
pub const CST_NULL: u64 = 2;
pub const CST_UNDEF: u64 = 3;
pub const CST_INTEGER: u64 = 4;
pub const CST_WIDE_INTEGER: u64 = 5;
pub const CST_FLOAT: u64 = 6;
pub const CST_AGGREGATE: u64 = 7;
pub const CST_STRING: u64 = 8;
pub const CST_CSTRING: u64 = 9;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConstKind {
    /// `NULL` of the current type.
    Null,
    /// `UNDEF` of the current type.
    Undef,
    /// A sign-rotated integer, decoded to its two's-complement value.
    Integer(i64),
    /// A wide integer, one 64-bit word per element, little-endian.
    WideInteger(Vec<u64>),
    /// A float's raw bits for the current type.
    Float(u64),
    /// Value IDs of the aggregate's elements.
    Aggregate(Vec<u32>),
    /// A byte string.
    String(Vec<u8>),
    /// A NUL-terminated byte string.
    CString(Vec<u8>),
    /// A constant expression this reader does not decode yet, by record code.
    Unknown(u64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Constant {
    pub ty: u32,
    pub kind: ConstKind,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConstantTable {
    pub defs: Vec<Constant>,
}

impl ConstantTable {
    pub fn parse(block: &Block) -> Result<Self, Error> {
        if block.id != CONSTANTS_BLOCK {
            return Err(Error::BadRecord);
        }
        let mut table = Self::default();
        // The reader starts on i32 when no SETTYPE has been seen.
        let mut ty = 3u32;
        for record in &block.records {
            let values = record_values(record);
            match record.code {
                CST_SETTYPE => {
                    ty = *values.first().ok_or(Error::BadRecord)? as u32;
                }
                CST_NULL => table.defs.push(Constant {
                    ty,
                    kind: ConstKind::Null,
                }),
                CST_UNDEF => table.defs.push(Constant {
                    ty,
                    kind: ConstKind::Undef,
                }),
                CST_INTEGER => table.defs.push(Constant {
                    ty,
                    kind: ConstKind::Integer(decode_sign_rotated(
                        *values.first().ok_or(Error::BadRecord)?,
                    )),
                }),
                CST_WIDE_INTEGER => table.defs.push(Constant {
                    ty,
                    kind: ConstKind::WideInteger(values),
                }),
                CST_FLOAT => table.defs.push(Constant {
                    ty,
                    kind: ConstKind::Float(*values.first().ok_or(Error::BadRecord)?),
                }),
                CST_AGGREGATE => table.defs.push(Constant {
                    ty,
                    kind: ConstKind::Aggregate(values.iter().map(|&value| value as u32).collect()),
                }),
                CST_STRING => table.defs.push(Constant {
                    ty,
                    kind: ConstKind::String(bytes(&values)),
                }),
                CST_CSTRING => table.defs.push(Constant {
                    ty,
                    kind: ConstKind::CString(bytes(&values)),
                }),
                code => table.defs.push(Constant {
                    ty,
                    kind: ConstKind::Unknown(code),
                }),
            }
        }
        Ok(table)
    }
}

/// LLVM's sign-rotated integer: even values are positive halves, odd values are
/// negative halves, and 1 is the minimum.
pub fn decode_sign_rotated(value: u64) -> i64 {
    if value & 1 == 0 {
        (value >> 1) as i64
    } else if value != 1 {
        -((value >> 1) as i64)
    } else {
        i64::MIN
    }
}

fn bytes(values: &[u64]) -> Vec<u8> {
    values.iter().map(|&value| value as u8).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bitcode::Operand;

    fn record(code: u64, values: &[u64]) -> crate::bitcode::Record {
        crate::bitcode::Record {
            code,
            operands: values.iter().map(|&value| Operand::Value(value)).collect(),
        }
    }

    #[test]
    fn decodes_integers_and_the_implicit_type() {
        let block = Block {
            id: CONSTANTS_BLOCK,
            records: vec![
                record(CST_SETTYPE, &[3]),
                record(CST_INTEGER, &[64]),
                record(CST_NULL, &[]),
                record(CST_SETTYPE, &[8]),
                record(CST_INTEGER, &[9]),
            ],
            children: Vec::new(),
        };
        let table = ConstantTable::parse(&block).expect("constants");
        assert_eq!(table.defs.len(), 3);
        assert_eq!(
            table.defs[0],
            Constant {
                ty: 3,
                kind: ConstKind::Integer(32)
            }
        );
        assert_eq!(
            table.defs[1],
            Constant {
                ty: 3,
                kind: ConstKind::Null
            }
        );
        // 9 is odd, so it is -(9 >> 1) = -4.
        assert_eq!(
            table.defs[2],
            Constant {
                ty: 8,
                kind: ConstKind::Integer(-4)
            }
        );
    }

    #[test]
    fn decodes_floats_aggregates_and_strings() {
        let block = Block {
            id: CONSTANTS_BLOCK,
            records: vec![
                record(CST_SETTYPE, &[30]),
                record(CST_FLOAT, &[0x3f80_0000]),
                record(CST_AGGREGATE, &[1, 2, 3]),
                record(CST_SETTYPE, &[10]),
                record(CST_STRING, &[100, 120, 46, 105]),
                record(CST_CSTRING, &[120, 98, 111, 120]),
            ],
            children: Vec::new(),
        };
        let table = ConstantTable::parse(&block).expect("constants");
        assert_eq!(table.defs.len(), 4);
        assert_eq!(table.defs[0].kind, ConstKind::Float(0x3f80_0000));
        assert_eq!(table.defs[1].kind, ConstKind::Aggregate(vec![1, 2, 3]));
        assert_eq!(
            table.defs[2],
            Constant {
                ty: 10,
                kind: ConstKind::String(b"dx.i".to_vec())
            }
        );
        assert_eq!(
            table.defs[3],
            Constant {
                ty: 10,
                kind: ConstKind::CString(b"xbox".to_vec())
            }
        );
    }

    #[test]
    fn sign_rotated_round_trips_small_values() {
        for value in [-7i64, -1, 0, 1, 7, i32::MIN as i64, i32::MAX as i64] {
            let encoded = encode(value);
            assert_eq!(decode_sign_rotated(encoded), value, "value {value}");
        }
    }

    fn encode(value: i64) -> u64 {
        if value >= 0 {
            (value as u64) << 1
        } else {
            ((value.unsigned_abs()) << 1) | 1
        }
    }

    #[test]
    fn rejects_the_wrong_block() {
        let block = Block {
            id: 12,
            records: Vec::new(),
            children: Vec::new(),
        };
        assert_eq!(ConstantTable::parse(&block), Err(Error::BadRecord));
    }
}
