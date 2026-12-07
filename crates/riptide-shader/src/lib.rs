//! Xbox Series shaders to host shaders.
//!
//! An Xbox Series shader is a standard DXBC container ([`dxbc`]). Its `DXIL`
//! part ([`dxil`]) may carry Xbox additions around the LLVM bitcode: an
//! `XDAT` table before it indexing blobs after it, among them `xbop`
//! (compiler options) and the zlib-compressed GFX10 code. The bitcode may use
//! console-only intrinsics, so the GFX10 code is translated in general.

// Ported from the reference translator at 70fb13b. Its workspace let these
// style lints through for the translator; keeping the same decisions keeps
// the port reviewable line for line (see NOTICE).
#![allow(
    clippy::chunks_exact_to_as_chunks,
    clippy::collapsible_match,
    clippy::needless_range_loop,
    clippy::type_complexity
)]

pub mod bvh;
pub mod dxbc;
pub mod dxil;
pub mod emit;
pub mod fold;
pub mod gfx10;
pub mod io;
pub mod ir;
pub mod native;
pub mod resource;
pub mod spill;
pub mod structure;

// The build script scans the sources with this module. It is compiled only for
// tests so the unreadable-tree path has a regression test; it is not part of
// the runtime library.
#[cfg(test)]
mod build_scan;

pub use dxbc::{Container, FourCC, Part};
pub use dxil::{DxilProgram, ShaderKind, XboxExtras};
pub use native::{
    HwStage, NativeProgram, ResourceType, RootParam, RootType, UsedResource, native_programs,
};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ShaderError {
    #[error("not a DXBC container")]
    NotDxbc,
    #[error("malformed shader: {0}")]
    Malformed(&'static str),
    #[error("GFX10 code at {offset:#x}: {reason}")]
    Isa { offset: usize, reason: &'static str },
    /// Valid code the translator cannot handle yet: an opcode name or a construct.
    #[error("GFX10 code at {offset:#x}: {what} is not supported")]
    Unsupported { offset: usize, what: &'static str },
}

#[cfg(test)]
mod build_output_tests {
    /// The scan must reach the sources that read switches. The translator
    /// reads `VICTORY_SHADER_CENSUS` in `emit/bitcode/census.rs`.
    ///
    /// The switch names are split because `build.rs` scans this file too: a
    /// contiguous `"VICTORY_` literal here would satisfy the assertion even
    /// when a real source read was swallowed.
    #[test]
    fn the_build_script_emits_a_known_translator_switch() {
        let switches = env!(concat!("VICTORY", "_SHADER_SWITCHES"));
        assert!(!switches.is_empty(), "empty switch list");
        assert!(
            switches
                .split(',')
                .any(|name| name == concat!("VICTORY", "_SHADER_CENSUS")),
            "census switch missing from {switches}"
        );
    }
}
