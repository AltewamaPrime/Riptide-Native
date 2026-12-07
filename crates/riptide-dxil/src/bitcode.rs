//! The LLVM 3.7 DXIL bitstream: blocks, abbreviations and records.
//!
//! The format is the one DXIL fixes (`BC C0 DE`); the console module uses the
//! abbreviated-record encoding. This reader resolves abbreviations into
//! [`Operand`]s and keeps the block tree, so a later converter can map it to
//! the writer's typed module. It reads only.

use std::collections::HashMap;

const BLOCKINFO_BLOCK: u64 = 0;
const BLOCKINFO_SETBID: u64 = 1;

/// LLVM's char6 alphabet: a six-bit code names one character.
const CHAR6: &[u8; 64] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789._";

fn char6(code: u64) -> Result<u64, Error> {
    CHAR6
        .get(code as usize)
        .map(|&byte| u64::from(byte))
        .ok_or(Error::BadAbbrev)
}

fn trace_enabled() -> bool {
    static TRACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *TRACE.get_or_init(|| std::env::var_os("RIPTIDE_DXIL_TRACE").is_some())
}

macro_rules! trace {
    ($($arg:tt)*) => {
        if trace_enabled() {
            eprintln!($($arg)*);
        }
    };
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    #[error("not an LLVM bitcode stream")]
    NotBitcode,
    #[error("unexpected end of the bitstream")]
    Eof,
    #[error("bad or undefined abbreviation")]
    BadAbbrev,
    #[error("bad record")]
    BadRecord,
    #[error("truncated atomicrmw record with {0} operands (expected 6)")]
    TruncatedAtomicRmw(usize),
    #[error("no module block")]
    NoModule,
    #[error("unknown instruction record code {0}")]
    UnknownInstruction(u64),
    #[error("converter does not support {0}")]
    Unsupported(String),
    #[error("unknown value id {0}")]
    UnknownValue(u32),
    #[error("bit width {0} exceeds 64")]
    WidthTooLarge(u32),
    #[error("count {0} exceeds the remaining bitstream")]
    CountTooLarge(u64),
    #[error("writer: {0}")]
    Writer(#[from] riptide_dxil_writer::WriteError),
}

/// Upper bound for a single record/array count, before any allocation.
pub(crate) const MAX_COUNT: u64 = 1 << 20;

/// One operand of a decoded record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operand {
    /// A scalar field.
    Value(u64),
    /// An `Array` field (for example a char6 string).
    Array(Vec<u64>),
    /// A `Blob` field.
    Blob(Vec<u8>),
}

/// A decoded record: its code and its data operands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub code: u64,
    pub operands: Vec<Operand>,
}

/// A decoded block and its nested blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub id: u64,
    pub records: Vec<Record>,
    pub children: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Encoding {
    Literal(u64),
    Fixed(u32),
    Vbr(u32),
    Array(Box<Encoding>),
    Char6,
    Blob,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Abbrev {
    ops: Vec<Encoding>,
}

struct BitReader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> BitReader<'a> {
    fn read(&mut self, width: u32) -> Result<u64, Error> {
        if width > 64 {
            return Err(Error::WidthTooLarge(width));
        }
        let mut value = 0u64;
        for bit in 0..width {
            let byte = *self.bytes.get(self.pos / 8).ok_or(Error::Eof)?;
            value |= u64::from((byte >> (self.pos % 8)) & 1) << bit;
            self.pos += 1;
        }
        Ok(value)
    }

    /// LLVM's VBR: each chunk carries `width - 1` payload bits and a top
    /// continuation bit.
    fn vbr(&mut self, width: u32) -> Result<u64, Error> {
        if !(1..=32).contains(&width) {
            return Err(Error::BadRecord);
        }
        let hi = 1u64 << (width - 1);
        let mask = hi - 1;
        let mut value = 0u64;
        let mut shift = 0u32;
        loop {
            let chunk = self.read(width)?;
            if shift + (width - 1) > 64 {
                trace!(
                    "  vbr overflow width={width} shift={shift} pos={}",
                    self.pos
                );
                return Err(Error::BadRecord);
            }
            value |= (chunk & mask) << shift;
            if chunk & hi == 0 {
                return Ok(value);
            }
            shift += width - 1;
        }
    }

    fn align32(&mut self) {
        self.pos = (self.pos + 31) & !31;
    }

    fn remaining(&self) -> usize {
        self.bytes.len().saturating_mul(8).saturating_sub(self.pos)
    }

    fn read_bytes(&mut self, len: usize) -> Result<Vec<u8>, Error> {
        if len as u64 > MAX_COUNT || len > self.remaining() / 8 {
            return Err(Error::CountTooLarge(len as u64));
        }
        let mut out = Vec::with_capacity(len);
        for _ in 0..len {
            out.push(self.read(8)? as u8);
        }
        Ok(out)
    }
}

/// Reads the first (module) block of a bitcode stream.
pub fn parse(bytes: &[u8]) -> Result<Block, Error> {
    if bytes.len() < 4 || &bytes[..4] != b"BC\xC0\xDE" {
        return Err(Error::NotBitcode);
    }
    let mut reader = BitReader { bytes, pos: 32 };
    if reader.read(2)? != 1 {
        return Err(Error::NotBitcode);
    }
    let mut blockinfo: HashMap<u64, Vec<Abbrev>> = HashMap::new();
    read_block(&mut reader, &mut blockinfo)
}

fn read_block(
    reader: &mut BitReader<'_>,
    blockinfo: &mut HashMap<u64, Vec<Abbrev>>,
) -> Result<Block, Error> {
    let id = reader.vbr(8)?;
    let code = reader.vbr(4)? as u32;
    if !(1..=32).contains(&code) {
        return Err(Error::BadAbbrev);
    }
    reader.align32();
    let len = reader.read(32)? as usize;
    let start = reader.pos;
    let end = start.saturating_add(len.saturating_mul(32));
    let mut block = Block {
        id,
        records: Vec::new(),
        children: Vec::new(),
    };
    let mut abbrevs: Vec<Abbrev> = blockinfo.get(&id).cloned().unwrap_or_default();
    let mut target: Option<u64> = None;
    trace!("block id={id} code={code} len={len} start={start} end={end}");
    while reader.pos < end {
        // The abbreviation id is a fixed `code`-bit field, not a VBR. Reading
        // it as a VBR misaligns every block whose code width is 2.
        let aid = reader.read(code)?;
        trace!("  aid={aid} pos={}", reader.pos);
        match aid {
            0 => break,
            1 => {
                let child = read_block(reader, blockinfo)?;
                if child.id == BLOCKINFO_BLOCK
                    && let Some(defined) = blockinfo.get(&id)
                {
                    abbrevs.extend(defined.iter().cloned());
                }
                block.children.push(child);
            }
            2 => {
                let abbrev = read_abbrev(reader)?;
                if id == BLOCKINFO_BLOCK
                    && let Some(target) = target
                {
                    blockinfo.entry(target).or_default().push(abbrev);
                } else {
                    abbrevs.push(abbrev);
                }
            }
            3 => {
                let record_code = reader.vbr(6)?;
                let count = reader.vbr(6)?;
                if count > MAX_COUNT || count > (reader.remaining() / 6) as u64 {
                    return Err(Error::CountTooLarge(count));
                }
                let count = count as usize;
                trace!("  unabbrev code={record_code} count={count}");
                let mut operands = Vec::with_capacity(count);
                for _ in 0..count {
                    operands.push(Operand::Value(reader.vbr(6)?));
                }
                if id == BLOCKINFO_BLOCK
                    && record_code == BLOCKINFO_SETBID
                    && let Some(Operand::Value(target_id)) = operands.first()
                {
                    target = Some(*target_id);
                }
                block.records.push(Record {
                    code: record_code,
                    operands,
                });
            }
            other => {
                let index = (other - 4) as usize;
                trace!("  abbrev id={other} index={index} count={}", abbrevs.len());
                let abbrev = abbrevs.get(index).ok_or(Error::BadAbbrev)?;
                block.records.push(read_record(reader, abbrev)?);
            }
        }
    }
    // An END_BLOCK is followed by padding to the block's word length; the
    // parent resumes there, not at the bit after the END_BLOCK.
    if reader.pos < end {
        reader.pos = end;
    }
    Ok(block)
}

fn read_abbrev(reader: &mut BitReader<'_>) -> Result<Abbrev, Error> {
    let count = reader.vbr(5)?;
    if count > MAX_COUNT || count > (reader.remaining() as u64) {
        return Err(Error::CountTooLarge(count));
    }
    let count = count as usize;
    let mut ops = Vec::new();
    let mut index = 0usize;
    while index < count {
        if reader.read(1)? == 1 {
            ops.push(Encoding::Literal(reader.vbr(8)?));
            index += 1;
        } else {
            match reader.read(3)? {
                1 => {
                    ops.push(Encoding::Fixed(reader.vbr(5)? as u32));
                    index += 1;
                }
                2 => {
                    ops.push(Encoding::Vbr(reader.vbr(5)? as u32));
                    index += 1;
                }
                3 => {
                    ops.push(Encoding::Array(Box::new(read_encoding(reader)?)));
                    index += 2;
                }
                4 => {
                    ops.push(Encoding::Char6);
                    index += 1;
                }
                5 => {
                    ops.push(Encoding::Blob);
                    index += 1;
                }
                _ => return Err(Error::BadAbbrev),
            }
        }
    }
    trace!("  abbrev ops={ops:?}");
    Ok(Abbrev { ops })
}

fn read_encoding(reader: &mut BitReader<'_>) -> Result<Encoding, Error> {
    if reader.read(1)? == 1 {
        return Ok(Encoding::Literal(reader.vbr(8)?));
    }
    match reader.read(3)? {
        1 => Ok(Encoding::Fixed(reader.vbr(5)? as u32)),
        2 => Ok(Encoding::Vbr(reader.vbr(5)? as u32)),
        4 => Ok(Encoding::Char6),
        _ => Err(Error::BadAbbrev),
    }
}

fn read_record(reader: &mut BitReader<'_>, abbrev: &Abbrev) -> Result<Record, Error> {
    let mut values = Vec::with_capacity(abbrev.ops.len());
    for op in &abbrev.ops {
        match op {
            Encoding::Literal(value) => values.push(Operand::Value(*value)),
            Encoding::Fixed(width) => values.push(Operand::Value(reader.read(*width)?)),
            Encoding::Vbr(width) => values.push(Operand::Value(reader.vbr(*width)?)),
            Encoding::Char6 => values.push(Operand::Value(char6(reader.read(6)?)?)),
            Encoding::Array(element) => {
                let count = reader.vbr(6)?;
                if count > MAX_COUNT || count > reader.remaining() as u64 {
                    return Err(Error::CountTooLarge(count));
                }
                let count = count as usize;
                let mut array = Vec::with_capacity(count);
                for _ in 0..count {
                    array.push(read_scalar(reader, element)?);
                }
                values.push(Operand::Array(array));
            }
            Encoding::Blob => {
                let len = reader.vbr(6)?;
                if len > MAX_COUNT || len > reader.remaining() as u64 / 8 {
                    return Err(Error::CountTooLarge(len));
                }
                let len = len as usize;
                reader.align32();
                values.push(Operand::Blob(reader.read_bytes(len)?));
            }
        }
    }
    let code = match values.first() {
        Some(Operand::Value(value)) => *value,
        other => {
            trace!("  bad record first={other:?} ops={:?}", abbrev.ops);
            return Err(Error::BadRecord);
        }
    };
    values.remove(0);
    Ok(Record {
        code,
        operands: values,
    })
}

fn read_scalar(reader: &mut BitReader<'_>, encoding: &Encoding) -> Result<u64, Error> {
    match encoding {
        Encoding::Literal(value) => Ok(*value),
        Encoding::Fixed(width) => reader.read(*width),
        Encoding::Vbr(width) => reader.vbr(*width),
        Encoding::Char6 => char6(reader.read(6)?),
        other => {
            trace!("  bad scalar encoding={other:?}");
            Err(Error::BadRecord)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::module::Module;

    #[derive(Default)]
    struct TestWriter {
        words: Vec<u32>,
        current: u64,
        bits: u32,
        stack: Vec<(u32, usize)>,
    }

    impl TestWriter {
        fn emit(&mut self, value: u64, width: u32) {
            self.current |= value << self.bits;
            self.bits += width;
            while self.bits >= 32 {
                self.words.push(self.current as u32);
                self.current >>= 32;
                self.bits -= 32;
            }
        }

        fn vbr(&mut self, mut value: u64, width: u32) {
            let hi = 1u64 << (width - 1);
            while value >= hi {
                self.emit(value & (hi - 1) | hi, width);
                value >>= width - 1;
            }
            self.emit(value, width);
        }

        fn align(&mut self) {
            if self.bits > 0 {
                self.words.push(self.current as u32);
                self.current = 0;
                self.bits = 0;
            }
        }

        fn width(&self) -> u32 {
            self.stack.last().map_or(2, |&(width, _)| width)
        }

        fn enter(&mut self, id: u64, code: u32) {
            self.emit(1, self.width());
            self.vbr(id, 8);
            self.vbr(u64::from(code), 4);
            self.align();
            self.words.push(0);
            self.stack.push((code, self.words.len()));
        }

        fn exit(&mut self) {
            let width = self.width();
            self.emit(0, width);
            self.align();
            let (_, start) = self.stack.pop().expect("open block");
            self.words[start - 1] = (self.words.len() - start) as u32;
        }

        fn record(&mut self, code: u64, operands: &[u64]) {
            let width = self.width();
            self.emit(3, width);
            self.vbr(code, 6);
            self.vbr(operands.len() as u64, 6);
            for &operand in operands {
                self.vbr(operand, 6);
            }
        }

        /// `ops` entries are `(kind, value)`: 1 Fixed, 2 VBR, 3 Array,
        /// 4 Char6, 5 Blob, 0 Literal.
        fn define_abbrev(&mut self, ops: &[(u8, u64)]) {
            let width = self.width();
            self.emit(2, width);
            self.vbr(ops.len() as u64, 5);
            for &(kind, value) in ops {
                match kind {
                    0 => {
                        self.emit(1, 1);
                        self.vbr(value, 8);
                    }
                    1 => {
                        self.emit(0, 1);
                        self.emit(1, 3);
                        self.vbr(value, 5);
                    }
                    2 => {
                        self.emit(0, 1);
                        self.emit(2, 3);
                        self.vbr(value, 5);
                    }
                    3 => {
                        self.emit(0, 1);
                        self.emit(3, 3);
                    }
                    4 => {
                        self.emit(0, 1);
                        self.emit(4, 3);
                    }
                    5 => {
                        self.emit(0, 1);
                        self.emit(5, 3);
                    }
                    _ => unreachable!(),
                }
            }
        }

        /// A record for `Fixed(1), Array, Char6`.
        fn abbrev_string(&mut self, id: u64, code: u64, text: &str) {
            let width = self.width();
            self.emit(id, width);
            self.emit(code, 1);
            self.vbr(text.len() as u64, 6);
            for byte in text.bytes() {
                self.emit(u64::from(char6_code(byte)), 6);
            }
        }

        /// A record for `Fixed(2), Array, Fixed(8)` (a byte string).
        fn abbrev_bytes(&mut self, id: u64, code: u64, text: &str) {
            let width = self.width();
            self.emit(id, width);
            self.emit(code, 2);
            self.vbr(text.len() as u64, 6);
            for byte in text.bytes() {
                self.emit(u64::from(byte), 8);
            }
        }

        /// A record for `Fixed(2), VBR(6)`.
        fn abbrev_typed(&mut self, id: u64, code: u64, value: u64) {
            let width = self.width();
            self.emit(id, width);
            self.emit(code, 2);
            self.vbr(value, 6);
        }

        fn finish(&mut self) -> Vec<u8> {
            self.align();
            let mut bytes = b"BC\xC0\xDE".to_vec();
            for word in &self.words {
                bytes.extend_from_slice(&word.to_le_bytes());
            }
            bytes
        }
    }

    fn char6_code(byte: u8) -> u8 {
        CHAR6
            .iter()
            .position(|&candidate| candidate == byte)
            .expect("char6 alphabet") as u8
    }

    #[test]
    fn reads_vbr_values() {
        let mut writer = TestWriter::default();
        for value in [5u64, 100, 1000, 65535] {
            writer.vbr(value, 6);
        }
        let bytes = writer.finish();
        let mut reader = BitReader {
            bytes: &bytes,
            pos: 32,
        };
        assert_eq!(reader.vbr(6).unwrap(), 5);
        assert_eq!(reader.vbr(6).unwrap(), 100);
        assert_eq!(reader.vbr(6).unwrap(), 1000);
        assert_eq!(reader.vbr(6).unwrap(), 65535);
    }

    #[test]
    fn decodes_an_abbreviated_char6_array() {
        let mut writer = TestWriter::default();
        writer.enter(8, 3);
        writer.define_abbrev(&[(1, 1), (3, 0), (4, 0)]);
        writer.abbrev_string(4, 1, "abc");
        writer.exit();
        let bytes = writer.finish();
        let root = parse(&bytes).expect("parse");
        assert_eq!(root.id, 8);
        assert_eq!(root.records.len(), 1);
        assert_eq!(root.records[0].code, 1);
        assert_eq!(
            root.records[0].operands,
            vec![Operand::Array(vec![
                u64::from(b'a'),
                u64::from(b'b'),
                u64::from(b'c')
            ])]
        );
    }

    #[test]
    fn decodes_an_abbreviated_byte_string() {
        let mut writer = TestWriter::default();
        writer.enter(8, 3);
        writer.define_abbrev(&[(1, 2), (3, 0), (1, 8)]);
        writer.abbrev_bytes(4, 2, "dxil-ms-xb2");
        writer.exit();
        let bytes = writer.finish();
        let module = Module::parse(&bytes).expect("module");
        assert_eq!(module.triple, "dxil-ms-xb2");
    }

    #[test]
    fn inherits_blockinfo_abbreviations() {
        let mut writer = TestWriter::default();
        writer.enter(8, 3);
        writer.record(1, &[1]);
        writer.enter(0, 2);
        writer.record(1, &[17]); // SETBID: TYPE
        writer.define_abbrev(&[(1, 2), (2, 6)]); // Fixed(2) code, VBR(6) value
        writer.exit();
        writer.enter(17, 4);
        writer.abbrev_typed(4, 2, 42);
        writer.exit();
        writer.exit();
        let bytes = writer.finish();
        let root = parse(&bytes).expect("parse");
        let type_block = root
            .children
            .iter()
            .find(|block| block.id == 17)
            .expect("type block");
        assert_eq!(type_block.records.len(), 1);
        assert_eq!(type_block.records[0].code, 2);
        assert_eq!(type_block.records[0].operands, vec![Operand::Value(42)]);
    }

    #[test]
    fn parses_a_synthetic_module_target() {
        let mut writer = TestWriter::default();
        writer.enter(8, 3);
        writer.record(1, &[1]);
        let triple: Vec<u64> = b"dxil-ms-xb2".iter().map(|&b| u64::from(b)).collect();
        writer.record(2, &triple);
        let layout: Vec<u64> = b"e-m:e-p:32:32".iter().map(|&b| u64::from(b)).collect();
        writer.record(3, &layout);
        writer.exit();
        let bytes = writer.finish();
        let module = Module::parse(&bytes).expect("module");
        assert_eq!(module.triple, "dxil-ms-xb2");
        assert_eq!(module.data_layout, "e-m:e-p:32:32");
    }

    #[test]
    fn rejects_bit_widths_above_64() {
        let mut reader = BitReader {
            bytes: &[0u8; 8],
            pos: 0,
        };
        assert_eq!(reader.read(65), Err(Error::WidthTooLarge(65)));
    }

    #[test]
    fn rejects_a_count_larger_than_the_block() {
        let mut writer = TestWriter::default();
        writer.enter(8, 3);
        writer.emit(3, 3); // unabbreviated record
        writer.vbr(1, 6); // code
        writer.vbr(68_000_000_000, 6); // count
        writer.exit();
        let bytes = writer.finish();
        assert!(matches!(parse(&bytes), Err(Error::CountTooLarge(_))));
    }

    #[test]
    fn rejects_a_bad_magic() {
        assert_eq!(parse(b"nope"), Err(Error::NotBitcode));
        assert_eq!(parse(&[]), Err(Error::NotBitcode));
    }
}
