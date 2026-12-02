//! Prepares a title image for the Windows loader.
//!
//! This is the first half of N0. `prepare()` turns a copy of the title into a DLL
//! that Windows maps, relocates and gives static TLS, but whose entry point and
//! imports do not run; the loader binds imports and starts the entry point itself.
//! The on-disk entry RVA is zeroed so Windows runs nothing; the original RVA is
//! still in `PreparedImage.info.entry_rva`, and the loader calls
//! `base + info.entry_rva` itself after binding and after the TLS callbacks.
//!
//! Ported from `foxhound-polish/crates/victory-loader/src/prepare.rs` at commit
//! `91fa02e8aacdc7a4d6c33a4dc8cd1303936ecba0`; see `NOTICE`.

pub mod bind;
pub mod plan;
mod prepare;

pub use bind::{BindRecord, Convention, Provenance, SignatureClaim, Symbol, claim};
pub use plan::{BindReport, Resolution, Resolver, plan_image, plan_imports};
pub use prepare::{PrepareError, PreparedImage, prepare};
