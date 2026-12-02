//! Read-only analysis of PE32+ (x86-64) images.
//!
//! Xbox Series X|S titles are ordinary x86-64 PE32+ images (the console CPU
//! is a Zen 2), so the same parser serves titles, console system DLLs and
//! host binaries alike. This crate never modifies anything; patching lives in
//! `riptide-loader`, which uses the raw offsets exported from [`layout`].
//!
//! Ported from `foxhound-polish/crates/victory-pe` at commit
//! `91fa02e8aacdc7a4d6c33a4dc8cd1303936ecba0`; see `NOTICE`.

mod image;
pub mod layout;

pub use image::{
    CodeViewInfo, ExportInfo, ImageInfo, ImportEntry, ImportModule, ImportSymbol, SectionInfo,
    TlsInfo,
};

/// Errors produced while parsing an image or import library.
#[derive(Debug, thiserror::Error)]
pub enum PeError {
    /// The file is a valid PE but not one we handle (e.g. 32-bit or ARM64).
    #[error("unsupported image: {0}")]
    Unsupported(String),
    /// The file is truncated or internally inconsistent.
    #[error("malformed image: {0}")]
    Malformed(String),
}

impl From<object::read::Error> for PeError {
    fn from(e: object::read::Error) -> Self {
        PeError::Malformed(e.to_string())
    }
}

/// `IMAGE_FILE_MACHINE_AMD64`.
pub const MACHINE_AMD64: u16 = 0x8664;
