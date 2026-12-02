//! The 64-byte structure header the title's rehydrated BVH uses.
//!
//! Layout, from `public-v082/docs/fork-ray-tracing.md:66-76` and the captures:
//! dword 0 low half is version 6, high half is marks; dword 1 is the node count
//! *after* the header (total bytes are `(dword1 + 1) * 64`); dword 3 is the
//! element count; dwords 4-9 are bounds; dword 10 is the box area's byte offset;
//! dword 12 is the root pointer; dword 13 is the element area's byte offset;
//! dword 14 is the parent table's offset (negative for statics).
//!
//! The root field packs a node kind in its low 3 bits and a node index in the
//! rest. For `0xcc7b80100`, root `0xaec` is kind 4 (box16), index 349 of 351;
//! for `0xdb4fa0000`, root `0x1a8b5` is kind 5 (box32), index 13,590 of 13,592.
//! The check is the one in the gate scanner's `Header::parse`
//! (`foxhound-polish` branch `ws/rt-m0`,
//! `crates/victory-shader/examples/arena_scan.rs`).

use std::fmt;

/// Bytes in one node and in the header.
pub const NODE_BYTES: u64 = 64;

/// Marks bits we know: bottom level, compacted, rehydrated, still packed.
pub const MARK_BOTTOM_LEVEL: u16 = 0x8000;
pub const MARK_COMPACTED: u16 = 0x0004;
pub const MARK_REHYDRATED: u16 = 0x0002;
pub const MARK_PACKED: u16 = 0x0100;

const KNOWN_MARKS: u16 = MARK_BOTTOM_LEVEL | MARK_COMPACTED | MARK_REHYDRATED | MARK_PACKED;

/// A parsed structure header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StructureHeader {
    pub version: u16,
    pub marks: u16,
    /// dword 1: nodes after the 64-byte header.
    pub nodes_after_header: u32,
    pub elements: u32,
    /// dwords 4-9, as raw bits (bounds are not interpreted here).
    pub bounds: [u32; 6],
    pub box_offset: u32,
    /// dword 12: low 3 bits are the node kind (4 box16, 5 box32); the rest is
    /// the root node index.
    pub root: u32,
    pub element_offset: u32,
    /// dword 14, as raw bits; negative for static structures.
    pub parent_offset: u32,
}

impl StructureHeader {
    /// Parses exactly 64 bytes.
    pub fn parse(bytes: &[u8; 64]) -> Result<Self, HeaderError> {
        let dword = |index: usize| {
            u32::from_le_bytes([
                bytes[index * 4],
                bytes[index * 4 + 1],
                bytes[index * 4 + 2],
                bytes[index * 4 + 3],
            ])
        };
        let first = dword(0);
        let version = (first & 0xffff) as u16;
        let marks = (first >> 16) as u16;
        let header = StructureHeader {
            version,
            marks,
            nodes_after_header: dword(1),
            elements: dword(3),
            bounds: [dword(4), dword(5), dword(6), dword(7), dword(8), dword(9)],
            box_offset: dword(10),
            root: dword(12),
            element_offset: dword(13),
            parent_offset: dword(14),
        };
        header.validate()?;
        Ok(header)
    }

    fn validate(&self) -> Result<(), HeaderError> {
        if self.version != 6 {
            return Err(HeaderError::UnsupportedVersion(self.version));
        }
        if self.marks & !KNOWN_MARKS != 0 {
            return Err(HeaderError::Implausible("unknown marks bits"));
        }
        if self.elements == 0 {
            return Err(HeaderError::Implausible("no elements"));
        }
        let total_bytes = self.total_bytes();
        if !(320..=4_048_576).contains(&total_bytes) {
            return Err(HeaderError::Implausible(
                "size outside the observed 320 B .. 3.86 MiB",
            ));
        }
        if self.element_offset < NODE_BYTES as u32
            || !(self.element_offset as u64).is_multiple_of(NODE_BYTES)
        {
            return Err(HeaderError::Implausible(
                "element offset is not an aligned node offset",
            ));
        }
        let elements_end = self.element_offset as u64 + self.elements as u64 * NODE_BYTES;
        if elements_end > total_bytes {
            return Err(HeaderError::Implausible(
                "element area runs past the structure",
            ));
        }
        if elements_end > self.box_offset as u64 {
            return Err(HeaderError::Implausible(
                "element area overlaps the box area",
            ));
        }
        if self.box_offset < NODE_BYTES as u32
            || !(self.box_offset as u64).is_multiple_of(NODE_BYTES)
        {
            return Err(HeaderError::Implausible(
                "box offset is not an aligned node offset",
            ));
        }
        if self.box_offset as u64 >= total_bytes {
            return Err(HeaderError::Implausible(
                "box area starts past the structure",
            ));
        }
        let kind = self.root & 7;
        if !(4..=5).contains(&kind) {
            return Err(HeaderError::Implausible("root is not a box node"));
        }
        if u64::from(self.root >> 3) >= self.total_nodes() {
            return Err(HeaderError::Implausible("root node is out of range"));
        }
        Ok(())
    }

    /// dword 1 plus the header itself.
    pub fn total_nodes(&self) -> u64 {
        self.nodes_after_header as u64 + 1
    }

    /// `(dword1 + 1) * 64`.
    pub fn total_bytes(&self) -> u64 {
        self.total_nodes() * NODE_BYTES
    }

    pub fn is_bottom_level(&self) -> bool {
        self.marks & MARK_BOTTOM_LEVEL != 0
    }

    pub fn is_compacted(&self) -> bool {
        self.marks & MARK_COMPACTED != 0
    }

    pub fn is_rehydrated(&self) -> bool {
        self.marks & MARK_REHYDRATED != 0
    }

    pub fn is_packed(&self) -> bool {
        self.marks & MARK_PACKED != 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderError {
    UnsupportedVersion(u16),
    Implausible(&'static str),
}

impl fmt::Display for HeaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HeaderError::UnsupportedVersion(version) => {
                write!(f, "unsupported structure version {version}")
            }
            HeaderError::Implausible(reason) => write!(f, "implausible header: {reason}"),
        }
    }
}

impl std::error::Error for HeaderError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(words: [u32; 16]) -> [u8; 64] {
        let mut bytes = [0u8; 64];
        for (index, word) in words.iter().enumerate() {
            bytes[index * 4..index * 4 + 4].copy_from_slice(&word.to_le_bytes());
        }
        bytes
    }

    /// The known header at 0xcc7b80100, from the 2026-12-02 capture.
    fn known() -> [u32; 16] {
        [
            0x8002_0006,
            0x0000_015e,
            0x5a26_384c,
            0x0000_00c0,
            0xc14c_e400,
            0xbf45_0000,
            0xbe19_8000,
            0x3f2e_e010,
            0x3f2f_c000,
            0x40be_a401,
            0x0000_3300,
            0,
            0x0000_0aec,
            0x0000_0300,
            0xffff_fd40,
            0x808c_8f8b,
        ]
    }

    #[test]
    fn parses_the_known_header() {
        let parsed = StructureHeader::parse(&header(known())).unwrap();
        assert_eq!(parsed.version, 6);
        assert_eq!(parsed.marks, 0x8002);
        assert_eq!(parsed.nodes_after_header, 350);
        assert_eq!(parsed.total_nodes(), 351);
        assert_eq!(parsed.total_bytes(), 22_464);
        assert_eq!(parsed.elements, 192);
        assert_eq!(parsed.element_offset, 0x300);
        assert_eq!(parsed.box_offset, 0x3300);
        assert_eq!(parsed.root, 0xaec);
        assert!(parsed.is_bottom_level());
        assert!(parsed.is_rehydrated());
        assert!(!parsed.is_packed());
    }

    #[test]
    fn rejects_another_version() {
        let mut words = known();
        words[0] = 0x8002_0005;
        assert_eq!(
            StructureHeader::parse(&header(words)),
            Err(HeaderError::UnsupportedVersion(5))
        );
    }

    #[test]
    fn rejects_an_element_area_past_the_structure() {
        let mut words = known();
        words[13] = 0x0000_5000;
        assert!(matches!(
            StructureHeader::parse(&header(words)),
            Err(HeaderError::Implausible(_))
        ));
    }

    #[test]
    fn rejects_unknown_marks_bits() {
        let mut words = known();
        words[0] = 0x4002_0006;
        assert!(matches!(
            StructureHeader::parse(&header(words)),
            Err(HeaderError::Implausible(_))
        ));
    }

    #[test]
    fn rejects_a_root_that_is_not_a_box() {
        let mut words = known();
        words[12] = 0x0000_0000;
        assert!(matches!(
            StructureHeader::parse(&header(words)),
            Err(HeaderError::Implausible(_))
        ));
    }

    #[test]
    fn rejects_a_root_out_of_range() {
        let mut words = known();
        words[12] = (400 << 3) | 4;
        assert!(matches!(
            StructureHeader::parse(&header(words)),
            Err(HeaderError::Implausible(_))
        ));
    }
}
