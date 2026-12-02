//! Offline reader for a Riptide title-memory arena capture.
//!
//! A capture is a directory containing `pages.txt` and `arena-<n>.bin` files. The
//! page directory maps each 64 KiB page of the title's 40-bit address space to an
//! arena file and a byte offset; see `public-v082/docs/rt-m0-gate.md:49-60`.
//!
//! This crate is deliberately pure: it opens files the caller names, returns data,
//! and knows nothing about a GPU, a device or the title process. That is what lets
//! the page map and structure headers be tested without the game.
//!
//! ```no_run
//! use riptide_dump::Dump;
//!
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let dump = Dump::open("C:/dumps/2026-12-02")?;
//!     let at = dump.resolve(0xcc7b80100).expect("page is mapped");
//!     let header = dump.header(0xcc7b80100)?;
//!     assert_eq!(header.version, 6);
//!     println!("arena {} + {:#x}, {} elements", at.arena, at.offset, header.elements);
//!     Ok(())
//! }
//! ```

mod dump;
mod header;
mod pages;

pub use dump::{Dump, Error, Scan, ScanEntry};
pub use header::{
    HeaderError, MARK_BOTTOM_LEVEL, MARK_COMPACTED, MARK_PACKED, MARK_REHYDRATED, NODE_BYTES,
    StructureHeader,
};
pub use pages::{LineCounts, PAGE, PageDirectory, PageEntry, ParseError, Resolved};
