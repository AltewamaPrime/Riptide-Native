//! Prepares a title image for the Windows loader.
//!
//! This is the first half of N0. `prepare()` turns a copy of the title into a DLL
//! that Windows maps, relocates and gives static TLS, but whose entry point and
//! imports do not run; the loader binds imports and starts the entry point itself.
//! The pure patching is testable on any host. Mapping, binding, TLS callbacks and
//! entry are the next step and are Windows-only.
//!
//! Ported from `foxhound-polish/crates/victory-loader/src/prepare.rs` at commit
//! `91fa02e8aacdc7a4d6c33a4dc8cd1303936ecba0`; see `NOTICE`.

mod prepare;

pub use prepare::{PrepareError, PreparedImage, prepare};
