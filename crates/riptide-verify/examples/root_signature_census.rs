//! Census of RTS0 root-signature versions and root-parameter kinds.
//!
//! Usage: `root_signature_census <root.dxbc|rts0.bin>...`
//! A DXBC file is read for its single RTS0 part; a bare RTS0 payload is used
//! directly. Versions 1 (1.0) and 2 (1.1) have the 12-byte parameter record
//! this census understands. A newer version is counted and reported as
//! unsupported instead of being parsed with the wrong stride.

#![forbid(unsafe_code)]

use std::{collections::BTreeMap, env, fs, path::Path, process::ExitCode};

use riptide_dxbc::Container;

#[derive(Debug, Default, PartialEq, Eq)]
struct Census {
    version: u32,
    supported: bool,
    parameters: u32,
    samplers: u32,
    kinds: BTreeMap<u32, u32>,
}

fn main() -> ExitCode {
    let paths: Vec<_> = env::args_os().skip(1).collect();
    if paths.is_empty() {
        eprintln!("Usage: root_signature_census <root.dxbc|rts0.bin>...");
        return ExitCode::from(2);
    }
    let mut failed = false;
    for path in paths {
        let path = Path::new(&path);
        match fs::read(path)
            .map_err(|error| error.to_string())
            .and_then(|bytes| census(&bytes))
        {
            Ok(report) => print(path, &report),
            Err(error) => {
                eprintln!("root_signature_census: {}: {error}", path.display());
                failed = true;
            }
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn print(path: &Path, report: &Census) {
    let version = match report.version {
        1 => "1.0".to_owned(),
        2 => "1.1".to_owned(),
        3 => "1.2 or newer".to_owned(),
        other => format!("unknown ({other})"),
    };
    println!(
        "{}: RTS0 version={} ({version}) supported={} parameters={} samplers={}",
        path.display(),
        report.version,
        report.supported,
        report.parameters,
        report.samplers
    );
    if !report.supported {
        println!("  parameter kinds: not parsed for this version");
        return;
    }
    for (&kind, &count) in &report.kinds {
        println!("  kind {kind} ({}): {count}", kind_name(kind));
    }
}

fn kind_name(kind: u32) -> &'static str {
    match kind {
        0 => "descriptor table",
        1 => "32-bit constants",
        2 => "CBV root descriptor",
        3 => "SRV root descriptor",
        4 => "UAV root descriptor",
        _ => "unknown",
    }
}

fn census(bytes: &[u8]) -> Result<Census, String> {
    let payload = payload(bytes)?;
    let [
        version,
        parameter_count,
        parameters,
        sampler_count,
        _samplers,
        _flags,
    ] = words_at::<6>(payload, 0).map_err(str::to_owned)?;
    let supported = matches!(version, 1 | 2);
    let mut kinds = BTreeMap::new();
    if supported {
        for parameter in records(payload, parameters, parameter_count, 12)
            .map_err(str::to_owned)?
            .as_chunks::<12>()
            .0
        {
            let [kind] = words_at::<1>(parameter, 0).map_err(str::to_owned)?;
            *kinds.entry(kind).or_insert(0) += 1;
        }
    }
    Ok(Census {
        version,
        supported,
        parameters: parameter_count,
        samplers: sampler_count,
        kinds,
    })
}

fn payload(bytes: &[u8]) -> Result<&[u8], String> {
    if !bytes.starts_with(b"DXBC") {
        return Ok(bytes);
    }
    let parts = Container::parse_parts(bytes).map_err(|error| error.to_string())?;
    let mut rts0 = parts.iter().filter(|part| part.fourcc == *b"RTS0");
    match (rts0.next(), rts0.next()) {
        (Some(part), None) => Ok(&bytes[part.data_range.clone()]),
        _ => Err("expected exactly one RTS0 part".to_owned()),
    }
}

fn words_at<const N: usize>(bytes: &[u8], offset: u32) -> Result<[u32; N], &'static str> {
    let table = records(bytes, offset, 1, N * 4)?;
    Ok(std::array::from_fn(|index| {
        let at = index * 4;
        u32::from_le_bytes(table[at..at + 4].try_into().unwrap())
    }))
}

fn records(bytes: &[u8], offset: u32, count: u32, stride: usize) -> Result<&[u8], &'static str> {
    if count == 0 {
        return Ok(&[]);
    }
    let size = (count as usize)
        .checked_mul(stride)
        .ok_or("record table size overflows")?;
    bytes
        .get(offset as usize..)
        .and_then(|tail| tail.get(..size))
        .ok_or("truncated record table")
}

#[cfg(test)]
mod tests {
    use super::{Census, census};

    fn payload(version: u32, parameters: &[[u32; 3]]) -> Vec<u8> {
        let header = [version, parameters.len() as u32, 24, 0, 0, 0];
        let mut bytes: Vec<u8> = header.iter().flat_map(|word| word.to_le_bytes()).collect();
        for parameter in parameters {
            bytes.extend(parameter.iter().flat_map(|word| word.to_le_bytes()));
        }
        bytes
    }

    #[test]
    fn counts_a_one_point_oh_parameter_kind() {
        let report = census(&payload(1, &[[1, 0, 0]])).expect("1.0 census");
        assert_eq!(
            report,
            Census {
                version: 1,
                supported: true,
                parameters: 1,
                samplers: 0,
                kinds: [(1, 1)].into(),
            }
        );
    }

    #[test]
    fn counts_a_one_point_one_parameter_kind() {
        let report = census(&payload(2, &[[0, 0, 0]])).expect("1.1 census");
        assert_eq!(report.version, 2);
        assert!(report.supported);
        assert_eq!(report.kinds.get(&0), Some(&1));
    }

    #[test]
    fn reports_a_newer_version_without_guessing_its_stride() {
        let report = census(&payload(3, &[])).expect("1.2 census");
        assert_eq!(report.version, 3);
        assert!(!report.supported);
        assert!(report.kinds.is_empty());
    }

    #[test]
    fn a_truncated_parameter_table_is_named() {
        let mut bytes = payload(1, &[]);
        bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
        let error = census(&bytes).expect_err("missing parameter record");
        assert!(error.contains("truncated"), "{error}");
    }
}
