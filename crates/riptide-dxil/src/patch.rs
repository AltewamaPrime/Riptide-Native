//! In-place patch of the original console module (route b).
//!
//! The console module is a single 4-parameter `ResRet.i32` declaration named
//! `xbox.TypedLoad.i32`, called twice with opcode 138 and format 65. Those are
//! the *same* signature and shape as `dx.op.bufferLoad.i32` (opcode 68), so the
//! whole lowering is:
//!
//! 1. rename that declaration in the value symbol table;
//! 2. change its opcode constant from 138 to 68 and the fourth constant from 65
//!    to 0.
//!
//! No function-body record changes, no value-ID shift, no re-emission. The
//! patcher walks the original bitstream with positions, rewrites the two
//! constant operands in place (same VBR width, padded if needed) and rebuilds
//! the single value-symbol-table block with the longer name (the only length
//! change; the block and module lengths are updated).

use std::collections::HashMap;

use crate::bitcode::{Error, Operand};

const CONSOLE_NAME: &str = "xbox.TypedLoad.i32";
const HOST_NAME: &str = "dx.op.bufferLoad.i32";
const TYPED_LOAD_OPCODE: u64 = 276; // 138, sign-rotated
const FORMAT_OPERAND: u64 = 130; // 65, sign-rotated
const BUFFER_LOAD_OPCODE: u64 = 136; // 68
const ZERO_OPERAND: u64 = 0;
/// Upper bound for a single record/array count, before any allocation.
const MAX_COUNT: u64 = 1 << 20;

pub fn patch_typed_load(bytes: &[u8]) -> Result<Vec<u8>, Error> {
    let mut walker = Walker {
        bytes,
        pos: 32,
        blockinfo: HashMap::new(),
    };
    if walker.read(2)? != 1 {
        return Err(Error::NotBitcode);
    }
    let root_start = 32;
    let root = walker.block(root_start)?;

    // The value symbol table holds the function names; value 6 is the console
    // typed load.
    let symtab = find_block(&root, 14).ok_or(Error::BadRecord)?;
    let rename = symtab
        .records
        .iter()
        .position(|record| match record.operands.as_slice() {
            [Operand::Value(_), Operand::Array(chars)] => chars_text(chars) == CONSOLE_NAME,
            _ => false,
        })
        .ok_or(Error::BadRecord)?;
    let old_words = (symtab.content_end - symtab.content_start) / 32;

    let mut out = bytes.to_vec();
    // Constants first: same-length operand rewrites, so no positions move.
    for block in blocks(&root) {
        if block.id != 11 {
            continue;
        }
        for record in &block.records {
            if record.code != 4 || record.operands.len() != 1 {
                continue;
            }
            let value = match record.operands[0] {
                Operand::Value(value) => value,
                _ => continue,
            };
            let target = match value {
                TYPED_LOAD_OPCODE => BUFFER_LOAD_OPCODE,
                FORMAT_OPERAND => ZERO_OPERAND,
                _ => continue,
            };
            let abbrev = record.abbrev.as_ref().ok_or(Error::BadRecord)?;
            let width = abbrev.ops.get(1).ok_or(Error::BadRecord)?;
            if std::env::var_os("RIPTIDE_PATCH_TRACE").is_some() {
                eprintln!(
                    "const value={value} block={} code={} start={} end={} ops={:?}",
                    block.id, block.code_width, record.start, record.end, abbrev.ops
                );
            }
            let start = record.start + block.code_width as usize;
            let available = record.end - start;
            let bits = encode_padded(target, width, available)?;
            write_bits(&mut out, start, available, &bits);
        }
    }

    // Rebuild the value symbol table block with the host name.
    let mut content = BitBuf::default();
    for (index, record) in symtab.records.iter().enumerate() {
        let mut operands = record.operands.clone();
        if index == rename {
            if let Some(Operand::Array(chars)) = operands.get_mut(1) {
                *chars = HOST_NAME.bytes().map(u64::from).collect();
            } else {
                return Err(Error::BadRecord);
            }
        }
        match &record.abbrev {
            Some(abbrev) => {
                content.write(record.abbrev_id, symtab.code_width);
                for (op, operand) in abbrev.ops.iter().skip(1).zip(&operands) {
                    content.write_operand(op, operand)?;
                }
            }
            None => {
                content.write(3, symtab.code_width);
                content.vbr(record.code, 6);
                content.vbr(operands.len() as u64, 6);
                for operand in &operands {
                    match operand {
                        Operand::Value(value) => content.vbr(*value, 6),
                        _ => return Err(Error::BadRecord),
                    }
                }
            }
        }
    }
    content.write(0, symtab.code_width); // END_BLOCK
    content.align32();
    let new_words = content.bits / 32;

    let mut block = BitBuf::default();
    copy_bits(
        &mut block,
        bytes,
        symtab.header_start,
        symtab.content_start - symtab.header_start,
    );
    let length_offset = symtab.length_word - symtab.header_start;
    block.write_at(length_offset, 32, new_words as u64);
    block.append(&content);
    let old_block_bits = symtab.content_end - symtab.header_start;

    out = splice(&out, symtab.header_start, old_block_bits, &block)?;

    // The module block's length covers this child; adjust by the word delta.
    let delta = new_words as i64 - old_words as i64;
    if delta != 0 {
        let length = read_bits(&out, root.length_word, 32) as i64 + delta;
        write_value(&mut out, root.length_word, 32, length as u64);
    }
    Ok(out)
}

fn chars_text(chars: &[u64]) -> String {
    chars.iter().map(|&value| value as u8 as char).collect()
}

fn find_block(block: &PositionedBlock, id: u64) -> Option<&PositionedBlock> {
    if block.id == id {
        return Some(block);
    }
    block
        .children
        .iter()
        .find_map(|child| find_block(child, id))
}

fn blocks(block: &PositionedBlock) -> Vec<&PositionedBlock> {
    let mut out = vec![block];
    for child in &block.children {
        out.extend(blocks(child));
    }
    out
}

// ---- positions --------------------------------------------------------------

struct PositionedBlock {
    id: u64,
    code_width: u32,
    header_start: usize,
    length_word: usize,
    content_start: usize,
    content_end: usize,
    records: Vec<PositionedRecord>,
    children: Vec<PositionedBlock>,
}

struct PositionedRecord {
    code: u64,
    operands: Vec<Operand>,
    abbrev: Option<Abbrev>,
    abbrev_id: u64,
    start: usize,
    end: usize,
}

#[derive(Clone, Debug)]
enum Encoding {
    Literal(u64),
    Fixed(u32),
    Vbr(u32),
    Array(Box<Encoding>),
    Char6,
    Blob,
}

#[derive(Clone, Debug)]
struct Abbrev {
    ops: Vec<Encoding>,
}

struct Walker<'a> {
    bytes: &'a [u8],
    pos: usize,
    blockinfo: HashMap<u64, Vec<Abbrev>>,
}

impl Walker<'_> {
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

    fn vbr(&mut self, width: u32) -> Result<u64, Error> {
        if !(1..=32).contains(&width) {
            return Err(Error::WidthTooLarge(width));
        }
        let hi = 1u64 << (width - 1);
        let mask = hi - 1;
        let mut value = 0u64;
        let mut shift = 0u32;
        loop {
            let chunk = self.read(width)?;
            value |= (chunk & mask) << shift;
            if chunk & hi == 0 {
                return Ok(value);
            }
            if shift + (width - 1) > 64 {
                return Err(Error::WidthTooLarge(width));
            }
            shift += width - 1;
        }
    }

    fn remaining(&self) -> usize {
        self.bytes.len().saturating_mul(8).saturating_sub(self.pos)
    }

    fn align32(&mut self) {
        self.pos = (self.pos + 31) & !31;
    }

    fn block(&mut self, header_start: usize) -> Result<PositionedBlock, Error> {
        let id = self.vbr(8)?;
        let code_width = self.vbr(4)? as u32;
        self.align32();
        let length_word = self.pos;
        let len = self.read(32)? as usize;
        let content_start = self.pos;
        let content_end = content_start + len * 32;
        let mut abbrevs = self.blockinfo.get(&id).cloned().unwrap_or_default();
        let mut target: Option<u64> = None;
        let mut records = Vec::new();
        let mut children = Vec::new();
        while self.pos < content_end {
            let start = self.pos;
            let abbrev_id = self.read(code_width)?;
            match abbrev_id {
                0 => break,
                1 => {
                    let child = self.block(start)?;
                    if child.id == 0
                        && let Some(defined) = self.blockinfo.get(&id)
                    {
                        abbrevs.extend(defined.iter().cloned());
                    }
                    children.push(child);
                }
                2 => {
                    let abbrev = self.abbrev()?;
                    if id == 0
                        && let Some(target) = target
                    {
                        self.blockinfo.entry(target).or_default().push(abbrev);
                    } else {
                        abbrevs.push(abbrev);
                    }
                }
                3 => {
                    let code = self.vbr(6)?;
                    let count = self.vbr(6)?;
                    if count > MAX_COUNT || count > (self.remaining() / 6) as u64 {
                        return Err(Error::CountTooLarge(count));
                    }
                    let count = count as usize;
                    let mut operands = Vec::with_capacity(count);
                    for _ in 0..count {
                        operands.push(Operand::Value(self.vbr(6)?));
                    }
                    if id == 0
                        && code == 1
                        && let Some(Operand::Value(target_id)) = operands.first()
                    {
                        target = Some(*target_id);
                    }
                    records.push(PositionedRecord {
                        code,
                        operands,
                        abbrev: None,
                        abbrev_id: 3,
                        start,
                        end: self.pos,
                    });
                }
                other => {
                    let abbrev = abbrevs
                        .get((other - 4) as usize)
                        .cloned()
                        .ok_or(Error::BadAbbrev)?;
                    let operands = self.operands(&abbrev)?;
                    let code = match operands.first() {
                        Some(Operand::Value(value)) => *value,
                        _ => return Err(Error::BadRecord),
                    };
                    let mut operands = operands;
                    operands.remove(0);
                    records.push(PositionedRecord {
                        code,
                        operands,
                        abbrev: Some(abbrev),
                        abbrev_id: other,
                        start,
                        end: self.pos,
                    });
                }
            }
        }
        self.pos = content_end;
        Ok(PositionedBlock {
            id,
            code_width,
            header_start,
            length_word,
            content_start,
            content_end,
            records,
            children,
        })
    }

    fn abbrev(&mut self) -> Result<Abbrev, Error> {
        let count = self.vbr(5)?;
        if count > MAX_COUNT || count > self.remaining() as u64 {
            return Err(Error::CountTooLarge(count));
        }
        let count = count as usize;
        let mut ops = Vec::new();
        let mut index = 0;
        while index < count {
            if self.read(1)? == 1 {
                ops.push(Encoding::Literal(self.vbr(8)?));
                index += 1;
                continue;
            }
            match self.read(3)? {
                1 => {
                    ops.push(Encoding::Fixed(self.vbr(5)? as u32));
                    index += 1;
                }
                2 => {
                    ops.push(Encoding::Vbr(self.vbr(5)? as u32));
                    index += 1;
                }
                3 => {
                    ops.push(Encoding::Array(Box::new(self.encoding()?)));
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
        Ok(Abbrev { ops })
    }

    fn encoding(&mut self) -> Result<Encoding, Error> {
        if self.read(1)? == 1 {
            return Ok(Encoding::Literal(self.vbr(8)?));
        }
        match self.read(3)? {
            1 => Ok(Encoding::Fixed(self.vbr(5)? as u32)),
            2 => Ok(Encoding::Vbr(self.vbr(5)? as u32)),
            4 => Ok(Encoding::Char6),
            _ => Err(Error::BadAbbrev),
        }
    }

    fn operands(&mut self, abbrev: &Abbrev) -> Result<Vec<Operand>, Error> {
        let mut values = Vec::with_capacity(abbrev.ops.len());
        for op in &abbrev.ops {
            values.push(match op {
                Encoding::Literal(value) => Operand::Value(*value),
                Encoding::Fixed(width) => Operand::Value(self.read(*width)?),
                Encoding::Vbr(width) => Operand::Value(self.vbr(*width)?),
                Encoding::Char6 => Operand::Value(decode_char6(self.read(6)?)),
                Encoding::Array(element) => {
                    let count = self.vbr(6)?;
                    if count > MAX_COUNT || count > self.remaining() as u64 {
                        return Err(Error::CountTooLarge(count));
                    }
                    let count = count as usize;
                    let mut array = Vec::with_capacity(count);
                    for _ in 0..count {
                        array.push(self.scalar(element)?);
                    }
                    Operand::Array(array)
                }
                Encoding::Blob => {
                    let len = self.vbr(6)?;
                    if len > MAX_COUNT || len > self.remaining() as u64 / 8 {
                        return Err(Error::CountTooLarge(len));
                    }
                    let len = len as usize;
                    self.align32();
                    let mut blob = Vec::with_capacity(len);
                    for _ in 0..len {
                        blob.push(self.read(8)? as u8);
                    }
                    Operand::Blob(blob)
                }
            });
        }
        Ok(values)
    }

    fn scalar(&mut self, encoding: &Encoding) -> Result<u64, Error> {
        match encoding {
            Encoding::Literal(value) => Ok(*value),
            Encoding::Fixed(width) => self.read(*width),
            Encoding::Vbr(width) => self.vbr(*width),
            Encoding::Char6 => Ok(decode_char6(self.read(6)?)),
            _ => Err(Error::BadRecord),
        }
    }
}

const CHAR6: &[u8; 64] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789._";

fn decode_char6(code: u64) -> u64 {
    CHAR6
        .get(code as usize)
        .map(|&byte| u64::from(byte))
        .unwrap_or(0)
}

fn encode_char6(byte: u64) -> Result<u64, Error> {
    CHAR6
        .iter()
        .position(|&candidate| u64::from(candidate) == byte)
        .map(|index| index as u64)
        .ok_or(Error::BadRecord)
}

// ---- encoding ---------------------------------------------------------------

/// Encode `value` with `encoding`, padded to exactly `available` bits. VBRs may
/// carry extra zero continuation chunks; fixed fields must match.
fn encode_padded(value: u64, encoding: &Encoding, available: usize) -> Result<BitBuf, Error> {
    let mut out = BitBuf::default();
    match encoding {
        Encoding::Vbr(width) => {
            let width = *width;
            let hi = 1u64 << (width - 1);
            let mask = hi - 1;
            let mut chunks = Vec::new();
            let mut rest = value;
            while rest >= hi {
                chunks.push((rest & mask) | hi);
                rest >>= width - 1;
            }
            chunks.push(rest);
            if !available.is_multiple_of(width as usize) {
                return Err(Error::BadRecord);
            }
            let total = available / width as usize;
            if chunks.len() > total {
                return Err(Error::BadRecord);
            }
            if chunks.len() < total {
                // A shorter value can still occupy the original bits: keep the
                // last data chunk continuing and append zero chunks, which the
                // reader adds at a higher shift.
                let last = chunks.len() - 1;
                chunks[last] |= hi;
                while chunks.len() < total {
                    chunks.push(0);
                }
            }
            for chunk in chunks {
                out.write(chunk, width);
            }
        }
        Encoding::Fixed(width) => {
            out.write(value, *width);
            if out.bits != available {
                return Err(Error::BadRecord);
            }
        }
        Encoding::Char6 => {
            out.write(encode_char6(value)?, 6);
            if out.bits != available {
                return Err(Error::BadRecord);
            }
        }
        _ => return Err(Error::BadRecord),
    }
    while out.bytes.len() < available.div_ceil(8) {
        out.bytes.push(0);
    }
    Ok(out)
}

#[derive(Default)]
struct BitBuf {
    bytes: Vec<u8>,
    bits: usize,
}

impl BitBuf {
    fn write(&mut self, value: u64, width: u32) {
        for bit in 0..width {
            let at = self.bits;
            if at / 8 >= self.bytes.len() {
                self.bytes.push(0);
            }
            if (value >> bit) & 1 != 0 {
                self.bytes[at / 8] |= 1 << (at % 8);
            }
            self.bits += 1;
        }
    }

    fn vbr(&mut self, value: u64, width: u32) {
        let hi = 1u64 << (width - 1);
        let mut value = value;
        while value >= hi {
            self.write(value & (hi - 1) | hi, width);
            value >>= width - 1;
        }
        self.write(value, width);
    }

    fn write_at(&mut self, offset: usize, width: u32, value: u64) {
        for bit in 0..width {
            let at = offset + bit as usize;
            while at / 8 >= self.bytes.len() {
                self.bytes.push(0);
            }
            self.bytes[at / 8] &= !(1 << (at % 8));
            if (value >> bit) & 1 != 0 {
                self.bytes[at / 8] |= 1 << (at % 8);
            }
        }
        self.bits = self.bits.max(offset + width as usize);
    }

    fn write_operand(&mut self, encoding: &Encoding, operand: &Operand) -> Result<(), Error> {
        match (encoding, operand) {
            (Encoding::Literal(_), _) => {}
            (Encoding::Fixed(width), Operand::Value(value)) => self.write(*value, *width),
            (Encoding::Vbr(width), Operand::Value(value)) => self.vbr(*value, *width),
            (Encoding::Char6, Operand::Value(value)) => self.write(encode_char6(*value)?, 6),
            (Encoding::Array(element), Operand::Array(values)) => {
                self.vbr(values.len() as u64, 6);
                for &value in values {
                    self.write_operand(element, &Operand::Value(value))?;
                }
            }
            (Encoding::Blob, Operand::Blob(bytes)) => {
                self.vbr(bytes.len() as u64, 6);
                self.align32();
                for &byte in bytes {
                    self.write(u64::from(byte), 8);
                }
            }
            _ => return Err(Error::BadRecord),
        }
        Ok(())
    }

    fn align32(&mut self) {
        self.bits = (self.bits + 31) & !31;
        while self.bits > self.bytes.len() * 8 {
            self.bytes.push(0);
        }
    }

    fn append(&mut self, other: &BitBuf) {
        for bit in 0..other.bits {
            let value = (u64::from(other.bytes[bit / 8]) >> (bit % 8)) & 1;
            self.write(value, 1);
        }
    }
}

fn copy_bits(dst: &mut BitBuf, src: &[u8], start: usize, count: usize) {
    for bit in 0..count {
        let value = (u64::from(src[(start + bit) / 8]) >> ((start + bit) % 8)) & 1;
        dst.write(value, 1);
    }
}

fn read_bits(bytes: &[u8], start: usize, width: u32) -> u64 {
    let mut value = 0u64;
    for bit in 0..width {
        let at = start + bit as usize;
        value |= u64::from((bytes[at / 8] >> (at % 8)) & 1) << bit;
    }
    value
}

fn write_value(bytes: &mut [u8], start: usize, width: u32, value: u64) {
    for bit in 0..width {
        let at = start + bit as usize;
        bytes[at / 8] &= !(1 << (at % 8));
        if (value >> bit) & 1 != 0 {
            bytes[at / 8] |= 1 << (at % 8);
        }
    }
}

fn write_bits(bytes: &mut [u8], start: usize, count: usize, bits: &BitBuf) {
    for bit in 0..count {
        let value = (u64::from(bits.bytes[bit / 8]) >> (bit % 8)) & 1;
        let at = start + bit;
        bytes[at / 8] &= !(1 << (at % 8));
        bytes[at / 8] |= (value as u8) << (at % 8);
    }
}

fn splice(bytes: &[u8], start: usize, old_bits: usize, insert: &BitBuf) -> Result<Vec<u8>, Error> {
    let total = bytes.len() * 8;
    let new_bits = total - old_bits + insert.bits;
    let mut out = vec![0u8; new_bits.div_ceil(8)];
    let mut dst = BitBuf::default();
    copy_bits(&mut dst, bytes, 0, start);
    dst.append(insert);
    copy_bits(
        &mut dst,
        bytes,
        start + old_bits,
        total - (start + old_bits),
    );
    out[..dst.bytes.len()].copy_from_slice(&dst.bytes);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode_vbr(bytes: &[u8], pos: &mut usize, width: u32) -> u64 {
        let hi = 1u64 << (width - 1);
        let mask = hi - 1;
        let mut value = 0u64;
        let mut shift = 0;
        loop {
            let mut chunk = 0u64;
            for bit in 0..width {
                let at = *pos + bit as usize;
                chunk |= u64::from((bytes[at / 8] >> (at % 8)) & 1) << bit;
            }
            *pos += width as usize;
            value |= (chunk & mask) << shift;
            if chunk & hi == 0 {
                return value;
            }
            shift += width - 1;
        }
    }

    #[test]
    fn short_or_random_input_never_allocates_from_a_count() {
        for len in 0..32usize {
            let mut bytes = b"BC\xC0\xDE".to_vec();
            bytes.extend((0..len).map(|i| (i as u8).wrapping_mul(37)));
            let _ = patch_typed_load(&bytes);
        }
    }

    #[test]
    fn a_shorter_vbr_is_padded_without_moving_the_stream() {
        let long = encode_padded(136, &Encoding::Vbr(8), 16).expect("68");
        let short = encode_padded(0, &Encoding::Vbr(8), 16).expect("0");
        for (bits, expected) in [(long, 136u64), (short, 0)] {
            let mut pos = 0usize;
            assert_eq!(decode_vbr(&bits.bytes, &mut pos, 8), expected);
            assert_eq!(pos, 16, "the padded VBR must still consume its bits");
        }
    }
}
