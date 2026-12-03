use std::{env, fs, process::ExitCode};

use riptide_pack::{PackReader, PipelineKey, Stage};

const USAGE: &str = "usage: lookup <pack.hsh> <stage> <key-hex>";

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let (Some(path), Some(stage), Some(key)) = (args.next(), args.next(), args.next()) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    let Some(stage) = Stage::from_name(&stage) else {
        eprintln!("unknown stage {stage:?}");
        return ExitCode::FAILURE;
    };
    let Some(hash) = decode_key(&key) else {
        eprintln!("key must be 64 hexadecimal characters");
        return ExitCode::FAILURE;
    };
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("cannot read {path:?}: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut reader = match PackReader::open(bytes) {
        Ok(reader) => reader,
        Err(error) => {
            eprintln!("cannot open pack: {error}");
            return ExitCode::FAILURE;
        }
    };
    match reader.lookup(&PipelineKey { hash, stage }) {
        Ok(blob) => {
            println!("length={} hash={}", blob.len(), hash_hex(blob));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn decode_key(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 || !text.is_ascii() {
        return None;
    }
    let mut key = [0u8; 32];
    for (index, byte) in key.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(index * 2..index * 2 + 2)?, 16).ok()?;
    }
    Some(key)
}

fn hash_hex(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

#[cfg(test)]
mod tests {
    use super::decode_key;

    #[test]
    fn accepts_exactly_64_hex_characters() {
        let key = "aB".repeat(32);
        assert_eq!(decode_key(&key), Some([0xab; 32]));
    }

    #[test]
    fn rejects_wrong_lengths_and_non_hex() {
        assert_eq!(decode_key(&"a".repeat(63)), None);
        assert_eq!(decode_key(&"a".repeat(65)), None);
        assert_eq!(decode_key(&"g".repeat(64)), None);
    }

    #[test]
    fn rejects_a_non_ascii_byte_string_with_the_right_length() {
        let key = format!("aé{}", "a".repeat(61));
        assert_eq!(key.len(), 64);
        assert_eq!(decode_key(&key), None);
    }
}
