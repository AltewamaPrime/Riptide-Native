//! Offline: translate one native console container and write a one-entry pack.
//!
//! Usage: `native_pack <container> <out.hsh> [node_mask] [flags]`
//!
//! This is the only place the front end translates a native container. The
//! runtime looks the entry up by the same key (`native_pack_key`) and decodes
//! the `HostShader`; it never translates.

use std::path::PathBuf;

use riptide_pack::PackBuilder;
use riptide_render::roots::{native_pack_flags, native_pack_stage};
use riptide_shader::emit::{encode_host_shader, translate};

fn number(text: &str) -> Option<u32> {
    match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => text.parse().ok(),
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(input), Some(output)) = (args.next(), args.next()) else {
        eprintln!("usage: native_pack <container> <out.hsh> [node_mask] [flags]");
        std::process::exit(2);
    };
    let node_mask = args.next().as_deref().and_then(number).unwrap_or(0);
    let pso_flags = args.next().as_deref().and_then(number).unwrap_or(0);
    let input = PathBuf::from(input);
    let output = PathBuf::from(output);
    let container = match std::fs::read(&input) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("NATIVE-PACK read {}: {error}", input.display());
            std::process::exit(2);
        }
    };
    let host = match translate(&container) {
        Ok(host) => host,
        Err(error) => {
            eprintln!("NATIVE-PACK translate {}: {error}", input.display());
            std::process::exit(1);
        }
    };
    if let Err(diagnostics) = riptide_verify::verify_with_psv0(&host.dxil) {
        for diagnostic in diagnostics {
            eprintln!("NATIVE-PACK verify {diagnostic}");
        }
        std::process::exit(1);
    }
    let Some(stage) = native_pack_stage(host.stage) else {
        eprintln!("NATIVE-PACK unsupported stage {:?}", host.stage);
        std::process::exit(1);
    };
    let flags = native_pack_flags(node_mask, pso_flags);
    let blob = encode_host_shader(&host);
    let mut builder = PackBuilder::default();
    let key = match builder.add(stage, &container, &flags, blob) {
        Ok(key) => key,
        Err(error) => {
            eprintln!("NATIVE-PACK add: {error}");
            std::process::exit(1);
        }
    };
    let (bytes, _) = match builder.build() {
        Ok(built) => built,
        Err(error) => {
            eprintln!("NATIVE-PACK build: {error}");
            std::process::exit(1);
        }
    };
    if let Err(error) = std::fs::write(&output, &bytes) {
        eprintln!("NATIVE-PACK write {}: {error}", output.display());
        std::process::exit(2);
    }
    let key_hex: String = key.hash.iter().map(|byte| format!("{byte:02x}")).collect();
    println!(
        "NATIVE-PACK ok stage={:?} entries=1 key={key_hex} dxil={} pack={} path={}",
        host.stage,
        host.dxil.len(),
        bytes.len(),
        output.display()
    );
}
