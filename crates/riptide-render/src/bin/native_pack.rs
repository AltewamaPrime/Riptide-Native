//! Offline: translate one native console container and write a one-entry pack.
//!
//! Usage: `native_pack <container> <out.hsh> [node_mask] [flags]`
//!
//! This is the only place the front end translates a native container. The
//! runtime looks the entry up by the same key (`native_pack_key`) and decodes
//! the `HostShader`; it never translates.

use std::path::PathBuf;

use riptide_pack::{PackBuilder, PackError};
use riptide_render::roots::{native_pack_flags, native_pack_stage};
use riptide_shader::emit::{encode_host_shader, translate};

fn number(text: &str) -> Option<u32> {
    match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => text.parse().ok(),
    }
}

fn parse_key_args(args: &[String]) -> Result<(u32, u32), &'static str> {
    if args.len() > 2 {
        return Err("too many key arguments");
    }
    let parse = |index: usize| match args.get(index) {
        None => Ok(0),
        Some(value) => number(value).ok_or("invalid key argument"),
    };
    Ok((parse(0)?, parse(1)?))
}

fn log_key(stage: riptide_pack::Stage, key: riptide_pack::PipelineKey, flags: &[u8]) {
    let fingerprint = riptide_shader::emit::translation_fingerprint();
    let key_hex: String = key.hash.iter().map(|byte| format!("{byte:02x}")).collect();
    let fp_hex: String = fingerprint
        .iter()
        .take(16)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let flags_hex: String = flags
        .iter()
        .take(16)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    eprintln!(
        "NATIVE-PACK key stage={stage:?} key={key_hex} debug_assertions={} fp={fp_hex} fp_len={} flags={flags_hex} flags_len={}",
        cfg!(debug_assertions),
        fingerprint.len(),
        flags.len()
    );
}

fn main() {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--merge") {
        // Merge an existing pack with one or more translated containers:
        // `native_pack --merge <out.hsh> <existing.hsh> <container>...`.
        let (Some(output), Some(existing)) = (args.next(), args.next()) else {
            eprintln!("usage: native_pack --merge <out.hsh> <existing.hsh> <container>...");
            std::process::exit(2);
        };
        let output = PathBuf::from(output);
        let existing = PathBuf::from(existing);
        let mut builder = PackBuilder::default();
        let bytes = match std::fs::read(&existing) {
            Ok(bytes) => bytes,
            Err(error) => {
                eprintln!("NATIVE-PACK read {}: {error}", existing.display());
                std::process::exit(2);
            }
        };
        let mut reader = match riptide_pack::PackReader::open(bytes) {
            Ok(reader) => reader,
            Err(error) => {
                eprintln!("NATIVE-PACK open {}: {error}", existing.display());
                std::process::exit(2);
            }
        };
        let entries: Vec<_> = reader.entries().collect();
        for entry in entries {
            let blob = match reader.lookup(&entry.key) {
                Ok(blob) => blob.to_vec(),
                Err(error) => {
                    eprintln!("NATIVE-PACK lookup {}: {error}", existing.display());
                    std::process::exit(1);
                }
            };
            if let Err(error) = builder.insert(entry.key.hash, entry.key.stage, blob) {
                eprintln!("NATIVE-PACK insert: {error}");
                std::process::exit(1);
            }
        }
        let mut merged = 0;
        for input in args {
            let input = PathBuf::from(input);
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
            let flags = native_pack_flags(0, 0);
            let blob = encode_host_shader(&host);
            let key = match builder.add(stage, &container, &flags, blob) {
                Ok(key) => key,
                Err(PackError::DuplicateKey) => {
                    println!(
                        "NATIVE-PACK merged stage={:?} duplicate skipped",
                        host.stage
                    );
                    continue;
                }
                Err(error) => {
                    eprintln!("NATIVE-PACK add {}: {error}", input.display());
                    std::process::exit(1);
                }
            };
            let key_hex: String = key.hash.iter().map(|byte| format!("{byte:02x}")).collect();
            log_key(stage, key, &flags);
            println!("NATIVE-PACK merged stage={:?} key={key_hex}", host.stage);
            merged += 1;
        }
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
        println!(
            "NATIVE-PACK merged entries={merged} pack={} path={}",
            bytes.len(),
            output.display()
        );
        return;
    }
    let (Some(input), Some(output)) = (args.next(), args.next()) else {
        eprintln!("usage: native_pack <container> <out.hsh> [node_mask] [flags]");
        std::process::exit(2);
    };
    let key_args: Vec<_> = args.collect();
    let (node_mask, pso_flags) = match parse_key_args(&key_args) {
        Ok(values) => values,
        Err(error) => {
            eprintln!("NATIVE-PACK {error}");
            std::process::exit(2);
        }
    };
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
    log_key(stage, key, &flags);
    println!(
        "NATIVE-PACK ok stage={:?} entries=1 key={key_hex} dxil={} pack={} path={}",
        host.stage,
        host.dxil.len(),
        bytes.len(),
        output.display()
    );
}

#[cfg(test)]
mod tests {
    use super::parse_key_args;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn key_arguments_default_to_zero() {
        assert_eq!(parse_key_args(&[]), Ok((0, 0)));
        assert_eq!(parse_key_args(&args(&["7"])), Ok((7, 0)));
    }

    #[test]
    fn decimal_and_hex_key_arguments_are_equal() {
        assert_eq!(parse_key_args(&args(&["19", "0x13"])), Ok((19, 19)));
    }

    #[test]
    fn malformed_key_argument_is_rejected() {
        assert!(parse_key_args(&args(&["nope"])).is_err());
        assert!(parse_key_args(&args(&["4294967296"])).is_err());
    }

    #[test]
    fn extra_key_arguments_are_rejected() {
        assert!(parse_key_args(&args(&["1", "2", "3"])).is_err());
    }
}
