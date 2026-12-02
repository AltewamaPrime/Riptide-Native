//! Sizes, address helpers and the opaque page number.

use crate::MemError;

/// A title page is 64 KiB.
pub const PAGE_SIZE: u64 = 64 << 10;
/// Page numbers count 4 KiB frames.
pub const FRAME_SIZE: u64 = 4 << 10;
/// Frames in one 64 KiB page.
pub const FRAMES_PER_PAGE: u64 = PAGE_SIZE / FRAME_SIZE;
/// The title keeps `number >> 4` in 21 bits, so 2^21 pages (128 GiB) are addressable
/// through the shader directory.
pub const MAX_PAGE_INDEX: u64 = 1 << 21;
/// The model accepts up to 47-bit titles, the widest the XMem flags describe.
pub const MAX_ADDRESS: u64 = 1 << 47;

/// The base of the page containing `address`.
pub const fn page_base(address: u64) -> u64 {
    address & !(PAGE_SIZE - 1)
}

/// The byte offset of `address` inside its page.
pub const fn page_offset(address: u64) -> u64 {
    address & (PAGE_SIZE - 1)
}

/// An opaque physical page number.
///
/// The title never interprets the number; it stores it and gives it back. The
/// encoding is ours, but it must preserve the console shape: a 4 KiB frame number,
/// a multiple of 16, with `number >> 4` fitting 21 bits. `0` is unused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PageNumber(u64);

impl PageNumber {
    /// Wraps a frame number after checking the console shape.
    pub fn from_frame(frame: u64) -> Result<Self, MemError> {
        if frame == 0 {
            return Err(MemError::PageNumberZero);
        }
        if !frame.is_multiple_of(FRAMES_PER_PAGE) {
            return Err(MemError::PageNumberNotAligned(frame));
        }
        if (frame >> 4) >= MAX_PAGE_INDEX {
            return Err(MemError::PageNumberOutOfRange(frame));
        }
        Ok(Self(frame))
    }

    /// Builds the number for a 21-bit page index.
    pub fn from_index(index: u64) -> Result<Self, MemError> {
        if index >= MAX_PAGE_INDEX {
            return Err(MemError::PageNumberOutOfRange(index));
        }
        Self::from_frame(index * FRAMES_PER_PAGE)
    }

    /// The 4 KiB frame number the title stores.
    pub const fn frame(self) -> u64 {
        self.0
    }

    /// The 21-bit page index (`frame >> 4`).
    pub const fn index(self) -> u64 {
        self.0 >> 4
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_number_is_a_frame_number_multiple_of_sixteen() {
        assert_eq!(PageNumber::from_frame(0), Err(MemError::PageNumberZero));
        assert_eq!(
            PageNumber::from_frame(1),
            Err(MemError::PageNumberNotAligned(1))
        );
        let page = PageNumber::from_frame(16).unwrap();
        assert_eq!(page.frame(), 16);
        assert_eq!(page.index(), 1);
    }

    #[test]
    fn the_index_is_twenty_one_bits() {
        let last = PageNumber::from_index(MAX_PAGE_INDEX - 1).unwrap();
        assert_eq!(last.index(), MAX_PAGE_INDEX - 1);
        assert_eq!(last.frame(), (MAX_PAGE_INDEX - 1) * FRAMES_PER_PAGE);
        assert_eq!(
            PageNumber::from_index(MAX_PAGE_INDEX),
            Err(MemError::PageNumberOutOfRange(MAX_PAGE_INDEX))
        );
    }

    #[test]
    fn page_helpers_are_consistent() {
        assert_eq!(page_base(0x12345), 0x10000);
        assert_eq!(page_offset(0x12345), 0x2345);
        assert_eq!(page_base(0x20000), 0x20000);
        assert_eq!(page_offset(0x20000), 0);
    }
}
