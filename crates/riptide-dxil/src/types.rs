//! The typed type table from a DXIL 3.7 `TYPE_BLOCK`.
//!
//! Types are indices (`TyId`) so a struct can refer to itself through a
//! pointer. Every record in the block except `NUMENTRY` and `STRUCT_NAME`
//! creates one type; unknown records get [`TypeDef::Unknown`] so later type
//! indices never shift.

use crate::bitcode::{Block, Error, Operand, Record};

pub const TYPE_BLOCK: u64 = 17;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TyId(pub u32);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeDef {
    Void,
    Float,
    Double,
    Half,
    Integer(u32),
    Pointer(TyId, u32),
    Array(u32, TyId),
    Vector(u32, TyId),
    Struct {
        name: Option<String>,
        fields: Vec<TyId>,
    },
    Function {
        vararg: bool,
        ret: TyId,
        params: Vec<TyId>,
    },
    Label,
    Metadata,
    X86Fp80,
    Fp128,
    PpcFp128,
    Mmx,
    Opaque(String),
    /// A record this reader does not name yet; the index is preserved.
    Unknown(u64),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TypeTable {
    pub defs: Vec<TypeDef>,
}

impl TypeTable {
    pub fn get(&self, ty: TyId) -> Option<&TypeDef> {
        self.defs.get(ty.0 as usize)
    }

    pub fn integer(&self, width: u32) -> Option<TyId> {
        self.defs
            .iter()
            .position(|def| *def == TypeDef::Integer(width))
            .map(|index| TyId(index as u32))
    }

    /// Finds `def`, appending it when it is absent. Used for the pointer
    /// results of `gep`/`alloca`, which the type table may not name directly.
    pub fn intern(&mut self, def: TypeDef) -> TyId {
        if let Some(index) = self.defs.iter().position(|candidate| *candidate == def) {
            TyId(index as u32)
        } else {
            self.defs.push(def);
            TyId((self.defs.len() - 1) as u32)
        }
    }

    pub fn parse(block: &Block) -> Result<Self, Error> {
        if block.id != TYPE_BLOCK {
            return Err(Error::BadRecord);
        }
        let mut table = Self::default();
        let mut declared = None;
        let mut pending_name = None;
        for record in &block.records {
            let values = record_values(record);
            let first = values.first().copied().unwrap_or(0);
            match record.code {
                1 => declared = Some(first as usize),
                2 => table.defs.push(TypeDef::Void),
                3 => table.defs.push(TypeDef::Float),
                4 => table.defs.push(TypeDef::Double),
                5 => table.defs.push(TypeDef::Label),
                6 => table.defs.push(TypeDef::Opaque(text(&values)?)),
                7 => table.defs.push(TypeDef::Integer(first as u32)),
                8 => table.defs.push(TypeDef::Pointer(
                    TyId(first as u32),
                    values.get(1).copied().unwrap_or(0) as u32,
                )),
                10 => table.defs.push(TypeDef::Half),
                11 => table.defs.push(TypeDef::Array(
                    first as u32,
                    TyId(values.get(1).copied().unwrap_or(0) as u32),
                )),
                12 => table.defs.push(TypeDef::Vector(
                    first as u32,
                    TyId(values.get(1).copied().unwrap_or(0) as u32),
                )),
                13 => table.defs.push(TypeDef::X86Fp80),
                14 => table.defs.push(TypeDef::Fp128),
                15 => table.defs.push(TypeDef::PpcFp128),
                16 => table.defs.push(TypeDef::Metadata),
                17 => table.defs.push(TypeDef::Mmx),
                18 => {
                    pending_name = None;
                    table.defs.push(TypeDef::Struct {
                        name: None,
                        fields: fields(&values),
                    });
                }
                19 => pending_name = Some(text(&values)?),
                20 => table.defs.push(TypeDef::Struct {
                    name: pending_name.take(),
                    fields: fields(&values),
                }),
                21 => table.defs.push(TypeDef::Function {
                    vararg: first != 0,
                    ret: TyId(values.get(1).copied().unwrap_or(0) as u32),
                    params: values
                        .iter()
                        .skip(2)
                        .map(|&value| TyId(value as u32))
                        .collect(),
                }),
                other => table.defs.push(TypeDef::Unknown(other)),
            }
        }
        if let Some(declared) = declared
            && declared != table.defs.len()
        {
            return Err(Error::BadRecord);
        }
        Ok(table)
    }
}

pub fn record_values(record: &Record) -> Vec<u64> {
    let mut values = Vec::new();
    for operand in &record.operands {
        match operand {
            Operand::Value(value) => values.push(*value),
            Operand::Array(array) => values.extend(array),
            Operand::Blob(blob) => values.extend(blob.iter().map(|&byte| u64::from(byte))),
        }
    }
    values
}

fn fields(values: &[u64]) -> Vec<TyId> {
    // The first field is the struct's packed flag.
    values
        .iter()
        .skip(1)
        .map(|&value| TyId(value as u32))
        .collect()
}

fn text(values: &[u64]) -> Result<String, Error> {
    let bytes: Vec<u8> = values.iter().map(|&value| value as u8).collect();
    String::from_utf8(bytes).map_err(|_| Error::BadRecord)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(code: u64, operands: Vec<Operand>) -> Record {
        Record { code, operands }
    }

    fn value(value: u64) -> Operand {
        Operand::Value(value)
    }

    #[test]
    fn parses_a_synthetic_type_block() {
        let block = Block {
            id: TYPE_BLOCK,
            records: vec![
                record(1, vec![value(5)]),
                record(2, vec![]),
                record(7, vec![value(32)]),
                record(8, vec![value(2), value(0)]),
                record(11, vec![value(4), value(1)]),
                record(
                    19,
                    b"Thing"
                        .iter()
                        .map(|&byte| value(u64::from(byte)))
                        .collect(),
                ),
                record(20, vec![value(0), value(1), value(2)]),
            ],
            children: Vec::new(),
        };
        let table = TypeTable::parse(&block).expect("type table");
        assert_eq!(table.defs.len(), 5);
        assert_eq!(table.defs[0], TypeDef::Void);
        assert_eq!(table.defs[1], TypeDef::Integer(32));
        assert_eq!(table.defs[2], TypeDef::Pointer(TyId(2), 0));
        assert_eq!(table.defs[3], TypeDef::Array(4, TyId(1)));
        assert_eq!(
            table.defs[4],
            TypeDef::Struct {
                name: Some("Thing".to_string()),
                fields: vec![TyId(1), TyId(2)],
            }
        );
    }

    #[test]
    fn parses_anonymous_structs_and_functions() {
        let block = Block {
            id: TYPE_BLOCK,
            records: vec![
                record(1, vec![value(3)]),
                record(18, vec![value(0), value(1)]),
                record(21, vec![value(1), value(0), value(1), value(1)]),
                record(12, vec![value(3), value(1)]),
            ],
            children: Vec::new(),
        };
        let table = TypeTable::parse(&block).expect("type table");
        assert_eq!(
            table.defs[0],
            TypeDef::Struct {
                name: None,
                fields: vec![TyId(1)],
            }
        );
        assert_eq!(
            table.defs[1],
            TypeDef::Function {
                vararg: true,
                ret: TyId(0),
                params: vec![TyId(1), TyId(1)],
            }
        );
        assert_eq!(table.defs[2], TypeDef::Vector(3, TyId(1)));
    }

    #[test]
    fn rejects_the_wrong_block() {
        let block = Block {
            id: 8,
            records: Vec::new(),
            children: Vec::new(),
        };
        assert_eq!(TypeTable::parse(&block), Err(Error::BadRecord));
    }
}
