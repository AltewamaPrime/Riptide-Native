//! Bounded UTF-16/ANSI string reads for HLE entry points.
//!
//! A title-supplied pointer is only known to be readable up to the NUL it should
//! carry. These helpers stop the walk at a fixed unit cap and fail closed instead
//! of letting a malformed string run into unrelated memory.

/// Largest path/module/host name accepted from the title, in code units.
pub(crate) const MAX_TEXT_UNITS: usize = 4096;

/// Read a NUL-terminated UTF-16 string, or `None` when no NUL appears in `max`.
///
/// # Safety
/// `ptr` must be readable up to the first NUL or `max` units, whichever comes
/// first. A null pointer returns `None` without reading.
pub(crate) unsafe fn wide_text(ptr: *const u16, max: usize) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    let mut len = 0;
    while len < max {
        // SAFETY: the caller guarantees this unit is readable.
        if unsafe { *ptr.add(len) } == 0 {
            // SAFETY: `len` units before the NUL are readable.
            let units = unsafe { std::slice::from_raw_parts(ptr, len) };
            return Some(String::from_utf16_lossy(units));
        }
        len += 1;
    }
    None
}

/// Read a NUL-terminated ANSI/UTF-8 string, or `None` when no NUL appears in
/// `max` bytes.
///
/// # Safety
/// `ptr` must be readable up to the first NUL or `max` bytes, whichever comes
/// first. A null pointer returns `None` without reading.
pub(crate) unsafe fn narrow_text(ptr: *const u8, max: usize) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    let mut len = 0;
    while len < max {
        // SAFETY: the caller guarantees this byte is readable.
        if unsafe { *ptr.add(len) } == 0 {
            // SAFETY: `len` bytes before the NUL are readable.
            let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
            return Some(String::from_utf8_lossy(bytes).into_owned());
        }
        len += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{MAX_TEXT_UNITS, narrow_text, wide_text};

    #[test]
    fn wide_reads_the_exact_nul_terminated_string() {
        let text: Vec<u16> = "game\\data\0".encode_utf16().collect();
        // SAFETY: the vector carries the NUL.
        let read = unsafe { wide_text(text.as_ptr(), MAX_TEXT_UNITS) };
        assert_eq!(read.as_deref(), Some("game\\data"));
    }

    #[test]
    fn wide_refuses_a_full_unterminated_buffer() {
        let text = vec![u16::from(b'x'); MAX_TEXT_UNITS];
        // SAFETY: the vector is readable for `MAX_TEXT_UNITS` units.
        assert_eq!(unsafe { wide_text(text.as_ptr(), MAX_TEXT_UNITS) }, None);
    }

    #[test]
    fn narrow_reads_and_refuses_the_same_way() {
        let text = b"file.rpf\0";
        // SAFETY: the slice carries the NUL.
        assert_eq!(
            unsafe { narrow_text(text.as_ptr(), MAX_TEXT_UNITS) }.as_deref(),
            Some("file.rpf")
        );
        let unterminated = vec![b'x'; MAX_TEXT_UNITS];
        // SAFETY: the vector is readable for `MAX_TEXT_UNITS` bytes.
        assert_eq!(
            unsafe { narrow_text(unterminated.as_ptr(), MAX_TEXT_UNITS) },
            None
        );
    }
}
