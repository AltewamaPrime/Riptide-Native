//! Prepares a title image and prints what changed. No file is written, no
//! process is started, and no import is bound.
//!
//! ```text
//! cargo run -p riptide-loader --example prepare -- <exe>
//! ```

use riptide_loader::prepare;
use riptide_pe::{ImageInfo, layout::dll_flags};

/// Agility SDK opt-in, exported only when `RIPTIDE_AGILITY_SDK` builds the
/// examples (`build.rs`). Defined here too so every example links.
#[unsafe(no_mangle)]
pub static D3D12SDKVersion: u32 = 611;
static SDK_PATH: [u8; 9] = *b".\\D3D12\\\0";
#[unsafe(no_mangle)]
pub static D3D12SDKPath: &u8 = &SDK_PATH[0];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).ok_or("usage: prepare <exe>")?;
    let original = std::fs::read(&path)?;
    let prepared = prepare(&original)?;
    let patched = ImageInfo::parse(&prepared.bytes)?;

    println!("file: {path}");
    println!("original_blake3: {}", prepared.original_hash.to_hex());
    println!("patched_name: {}", prepared.file_name());
    println!("bytes: {}", prepared.bytes.len());
    println!("sections: {}", patched.sections.len());
    println!("dll: {}", patched.is_dll());
    println!("entry_rva: {:#x}", patched.entry_rva);
    println!("imports: {}", patched.import_count());
    println!("delay_imports: {}", patched.delay_imports.len());
    println!(
        "force_integrity: {}",
        patched.dll_characteristics & dll_flags::FORCE_INTEGRITY != 0
    );
    println!(
        "tls_callbacks_va: {}",
        patched.tls.as_ref().map_or(0, |tls| tls.callbacks_va)
    );
    Ok(())
}
