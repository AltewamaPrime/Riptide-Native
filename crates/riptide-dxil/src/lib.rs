//! Console DXIL 3.7 bitcode reader, the input half of the typed-load converter.
//!
//! DXIL fixes the LLVM 3.7 bitcode format (`BC C0 DE`, abbreviated records).
//! The translator's writer emits that format; this crate reads a console module
//! into a record tree and, later, a typed module the writer can consume. It does
//! not serialize anything, and it does not touch the title or a device.

pub mod bitcode;
pub mod module;

pub use bitcode::{Block, Error, Operand, Record, parse};
pub use module::Module;
