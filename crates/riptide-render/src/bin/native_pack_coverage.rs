//! Report native pack key coverage for shader dump containers.
//!
//! Usage:
//!   `native_pack_coverage --dump <dir> <pack.hsh> [--node-mask N] [--flags N] [--expect-fingerprint <hex>]`
//!   `native_pack_coverage <dump-dir|<id>-stream.txt|<hash>.bin> <pack.hsh> [--expect-fingerprint <hex>]`
//!
//! The dump directory may hold the current hook's `<blake3[:16]>.bin`
//! containers, legacy `<id>-stream.txt` plus `<id>-vertex.bin`/`<id>-pixel.bin`
//! pairs, or both. Use the same translator revision, build profile, features,
//! and settings as the loader. The audit checks pack entries, not shader or PSO
//! validity. When the pack has a `<pack>.fingerprint` sidecar, the tool prints
//! it in the header and refuses a pack built by another translator before any
//! container is audited.

use std::collections::{BTreeMap, HashSet};
use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use riptide_pack::{PackLookupError, PackReader, native_stage};
use riptide_render::roots::native_pack_key;
use riptide_shader::HwStage;

const USAGE: &str = "\
usage: native_pack_coverage --dump <dir> <pack.hsh> [--node-mask N] [--flags N] [--expect-fingerprint <hex>]
       native_pack_coverage <dump-dir|<id>-stream.txt|<hash>.bin> <pack.hsh> [--expect-fingerprint <hex>]

Audit a native translation pack against dumped console containers. The dump
directory may hold the current hook's <blake3[:16]>.bin containers, legacy
<id>-stream.txt plus <id>-vertex.bin>/<id>-pixel.bin pairs, or both. The exit
status is 1 when a key is missing, a container has no known stage, or a legacy
container file is absent. A mismatched --expect-fingerprint or pack
fingerprint sidecar exits 2 before any container is audited.

Options:
  --dump <dir>             The dump directory to scan.
  --node-mask <N>          Key node mask, decimal or 0x hex (default 0).
                           Compute containers use mask 1 when this is 0.
  --flags <N>              Key flags, decimal or 0x hex (default 0).
  --expect-fingerprint <hex>
                           Require the current translator fingerprint: full
                           hex or its first 16 bytes, case-insensitive.
  -h, --help               Print this help.
";

#[derive(Debug, PartialEq, Eq)]
struct Options {
    dump: PathBuf,
    pack: PathBuf,
    node_mask: u32,
    flags: u32,
    expect_fingerprint: Option<Vec<u8>>,
}

fn number(text: &str) -> Option<u32> {
    match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => text.parse().ok(),
    }
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Decodes an even number of hex digits. The caller decides which byte
/// lengths are acceptable.
fn decode_hex(digits: &[u8]) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(digits.len() / 2);
    for pair in digits.as_chunks::<2>().0 {
        bytes.push(hex_digit(pair[0])? << 4 | hex_digit(pair[1])?);
    }
    Some(bytes)
}

/// A full fingerprint or its 16-byte truncated form. Any other byte length,
/// an odd number of digits or a non-hex character is malformed.
fn fingerprint(text: &str, full_len: usize) -> Option<Vec<u8>> {
    let digits = text.as_bytes();
    if !digits.len().is_multiple_of(2) {
        return None;
    }
    let bytes_len = digits.len() / 2;
    if bytes_len != 16 && bytes_len != full_len {
        return None;
    }
    decode_hex(digits)
}

/// Decodes the pack sidecar exactly as the loader does
/// (`crates/riptide-loader/src/hle/native_pack.rs:64-81`); keep the two in
/// step. UTF-8, surrounding whitespace ignored, any non-empty even-length hex.
/// A different length is valid here and is refused by the byte comparison,
/// not by the decoder.
fn decode_sidecar(bytes: &[u8]) -> Result<Vec<u8>, &'static str> {
    let text = std::str::from_utf8(bytes).map_err(|_| "is not UTF-8")?;
    let text = text.trim();
    if text.is_empty() {
        return Err("is empty");
    }
    let digits = text.as_bytes();
    if !digits.len().is_multiple_of(2) {
        return Err("has an odd number of hex digits");
    }
    decode_hex(digits).ok_or("contains a non-hex character")
}

fn full_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The header value: the first 16 bytes, as `RIPTIDE_KEY_LOG` prints them.
fn fingerprint_hex(bytes: &[u8]) -> String {
    full_hex(&bytes[..bytes.len().min(16)])
}

fn fingerprint_matches(expected: &[u8], current: &[u8]) -> bool {
    if expected.len() == 16 {
        current.get(..16) == Some(expected)
    } else {
        expected == current
    }
}

/// `<pack>.fingerprint`: the sidecar `native_pack` writes beside the pack.
fn pack_fingerprint_path(pack: &Path) -> PathBuf {
    let mut path = pack.as_os_str().to_owned();
    path.push(".fingerprint");
    PathBuf::from(path)
}

/// Reads the sidecar when it exists. A missing sidecar is an older pack, not
/// an error; an empty, malformed or unreadable one cannot be verified. Any
/// non-empty even-length hex is valid, matching the loader.
fn read_pack_fingerprint(pack: &Path) -> Result<Option<Vec<u8>>, String> {
    let path = pack_fingerprint_path(pack);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("read {}: {error}", path.display())),
    };
    decode_sidecar(&bytes)
        .map(Some)
        .map_err(|reason| format!("{} {reason}", path.display()))
}

fn parse_args(args: impl Iterator<Item = OsString>, full_len: usize) -> Result<Options, String> {
    let mut dump = None;
    let mut node_mask = None;
    let mut flags = None;
    let mut expect_fingerprint = None;
    let mut positional = Vec::new();
    let mut args = args;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--dump") => {
                let value = args.next().ok_or("--dump needs a directory")?;
                if dump.replace(PathBuf::from(value)).is_some() {
                    return Err("--dump was given twice".to_owned());
                }
            }
            Some("--node-mask") => {
                let value = args.next().ok_or("--node-mask needs a number")?;
                let parsed = value
                    .to_str()
                    .and_then(number)
                    .ok_or("--node-mask needs a decimal or 0x hex number")?;
                if node_mask.replace(parsed).is_some() {
                    return Err("--node-mask was given twice".to_owned());
                }
            }
            Some("--flags") => {
                let value = args.next().ok_or("--flags needs a number")?;
                let parsed = value
                    .to_str()
                    .and_then(number)
                    .ok_or("--flags needs a decimal or 0x hex number")?;
                if flags.replace(parsed).is_some() {
                    return Err("--flags was given twice".to_owned());
                }
            }
            Some("--expect-fingerprint") => {
                let value = args
                    .next()
                    .ok_or("--expect-fingerprint needs a hex value")?;
                expect_fingerprint = Some(
                    value
                        .to_str()
                        .and_then(|text| fingerprint(text, full_len))
                        .ok_or("--expect-fingerprint needs a full or 16-byte hex fingerprint")?,
                );
            }
            Some(text) if text.starts_with('-') => {
                return Err(format!("unknown option {text}"));
            }
            _ => positional.push(arg),
        }
    }
    let (dump, pack) = match (dump, positional.as_slice()) {
        (Some(dump), [pack]) => (dump, PathBuf::from(pack)),
        (None, [dump, pack]) => (PathBuf::from(dump), PathBuf::from(pack)),
        _ => return Err(USAGE.to_owned()),
    };
    Ok(Options {
        dump,
        pack,
        node_mask: node_mask.unwrap_or(0),
        flags: flags.unwrap_or(0),
        expect_fingerprint,
    })
}

fn dump_id(path: &Path) -> Option<&str> {
    let id = path.file_name()?.to_str()?.strip_suffix("-stream.txt")?;
    (!id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit())).then_some(id)
}

fn hook_container(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("bin"))
        && path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .is_some_and(|stem| {
                stem.len() == 16 && stem.bytes().all(|byte| byte.is_ascii_hexdigit())
            })
}

fn dump_inputs(dump: &Path) -> Result<(Vec<PathBuf>, Vec<PathBuf>), Box<dyn Error>> {
    let metadata = fs::metadata(dump).map_err(|error| format!("{}: {error}", dump.display()))?;
    if !metadata.is_dir() {
        if dump_id(dump).is_some() {
            return Ok((vec![dump.to_owned()], Vec::new()));
        }
        if hook_container(dump) {
            return Ok((Vec::new(), vec![dump.to_owned()]));
        }
        return Err(format!(
            "expected a dump directory, <id>-stream.txt, or <hash>.bin: {}",
            dump.display()
        )
        .into());
    }
    let (mut streams, mut containers) = (Vec::new(), Vec::new());
    for entry in fs::read_dir(dump)? {
        let path = entry?.path();
        if !path.is_file() {
            continue;
        }
        if dump_id(&path).is_some() {
            streams.push(path);
        } else if hook_container(&path) {
            containers.push(path);
        }
    }
    if streams.is_empty() && containers.is_empty() {
        return Ok((streams, containers));
    }
    streams.sort_unstable();
    containers.sort_unstable();
    Ok((streams, containers))
}

fn dump_layout(text: &str) -> String {
    let mut count = None;
    let mut elements = Vec::new();
    for row in text.lines().map(str::trim) {
        if let Some(value) = row.strip_prefix("input elements=") {
            count = value
                .split_ascii_whitespace()
                .next()
                .and_then(|count| count.parse::<usize>().ok());
        } else if row.starts_with('[') {
            elements.push(row);
        }
    }
    match count {
        None => "not recorded".to_owned(),
        Some(0) => "empty".to_owned(),
        Some(count) if count == elements.len() => elements.join("; "),
        Some(count) => format!("unavailable ({count} elements declared)"),
    }
}

fn declared_stages(text: &str) -> Vec<&str> {
    text.lines()
        .map(str::trim_start)
        .filter(|row| row.starts_with("at="))
        .filter_map(|row| {
            let fields = row.split_ascii_whitespace();
            if !fields.clone().any(|field| {
                field
                    .strip_prefix("bytes=")
                    .is_some_and(|bytes| bytes.parse::<usize>().is_ok_and(|bytes| bytes > 0))
            }) {
                return None;
            }
            fields
                .into_iter()
                .find_map(|field| field.strip_prefix("stage="))
        })
        .collect()
}

fn stage_name(stage: HwStage) -> &'static str {
    match stage {
        HwStage::Vs => "VS",
        HwStage::Ps => "PS",
        HwStage::Cs => "CS",
        HwStage::Ms => "MS",
        _ => "??",
    }
}

/// The pack key's node mask. The writer stores compute entries at the
/// single-GPU console mask 1 when 0 is requested; graphics keep 0.
fn key_node_mask(stage: HwStage, requested: u32) -> u32 {
    if requested == 0 && stage == HwStage::Cs {
        1
    } else {
        requested
    }
}

fn file_label(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Coverage {
    distinct: usize,
    present: usize,
    missing: usize,
    unknown_stage: usize,
    missing_input: usize,
}

impl Coverage {
    fn passes(&self) -> bool {
        self.distinct > 0 && self.missing == 0 && self.unknown_stage == 0 && self.missing_input == 0
    }
}

#[derive(Default)]
struct StageCoverage {
    distinct: usize,
    present: usize,
    missing: usize,
    first_missing: Vec<String>,
}

#[derive(Default)]
struct State {
    coverage: Coverage,
    stages: BTreeMap<HwStage, StageCoverage>,
    seen: HashSet<(HwStage, [u8; 32])>,
    unknown_seen: HashSet<[u8; 32]>,
}

struct Check<'a> {
    stage: HwStage,
    container: &'a [u8],
    prefix: String,
    suffix: String,
    node_mask: u32,
    flags: u32,
}

fn check_container(
    pack: &mut PackReader,
    state: &mut State,
    out: &mut impl Write,
    check: Check<'_>,
) -> Result<(), Box<dyn Error>> {
    let digest = *blake3::hash(check.container).as_bytes();
    if !state.seen.insert((check.stage, digest)) {
        return Ok(());
    }
    let key = native_pack_key(check.stage, check.container, check.node_mask, check.flags)
        .expect("a native stage has a pack key");
    let key_hex = blake3::Hash::from_bytes(key.hash).to_hex().to_string();
    let stage = state.stages.entry(check.stage).or_default();
    stage.distinct += 1;
    state.coverage.distinct += 1;
    let status = match pack.lookup(&key) {
        Ok(_) => {
            stage.present += 1;
            state.coverage.present += 1;
            "present"
        }
        Err(PackLookupError::Miss(_)) => {
            stage.missing += 1;
            state.coverage.missing += 1;
            if stage.first_missing.len() < 3 {
                stage.first_missing.push(key_hex.clone());
            }
            "missing"
        }
        Err(error) => return Err(format!("{} key={key_hex}: {error}", check.prefix).into()),
    };
    writeln!(
        out,
        "{status} {} key={key_hex}{}",
        check.prefix, check.suffix
    )?;
    Ok(())
}

fn audit(
    dump: &Path,
    pack_path: &Path,
    node_mask: u32,
    flags: u32,
    fingerprint: &[u8],
    pack_fingerprint: Option<&[u8]>,
    mut out: impl Write,
) -> Result<Coverage, Box<dyn Error>> {
    let (streams, containers) = dump_inputs(dump)?;
    let bytes =
        fs::read(pack_path).map_err(|error| format!("read {}: {error}", pack_path.display()))?;
    let mut pack = PackReader::open(bytes)
        .map_err(|error| format!("open {}: {error}", pack_path.display()))?;
    writeln!(out, "Coverage is limited to the supplied dump containers.")?;
    let mask_note = if node_mask == 0 {
        format!("{node_mask} [compute 1]")
    } else {
        node_mask.to_string()
    };
    writeln!(
        out,
        "Keys use this build and its translation settings (node mask={mask_note}, flags={flags})."
    )?;
    writeln!(out, "fingerprint={}", fingerprint_hex(fingerprint))?;
    match pack_fingerprint {
        Some(sidecar) => writeln!(out, "pack-fingerprint={}", fingerprint_hex(sidecar))?,
        None => writeln!(out, "pack-fingerprint=absent")?,
    }
    let mut state = State::default();

    for stream in &streams {
        let id = dump_id(stream).expect("selected stream path");
        let text = fs::read_to_string(stream)
            .map_err(|error| format!("read {}: {error}", stream.display()))?;
        let layout = dump_layout(&text);
        let stages = declared_stages(&text);
        for (stage, label, suffix) in [
            (HwStage::Vs, "VS", "vertex"),
            (HwStage::Ps, "PS", "pixel"),
            (HwStage::Cs, "CS", "compute"),
            (HwStage::Ms, "MS", "mesh"),
        ] {
            if !stages.contains(&suffix) {
                continue;
            }
            let file = format!("{id}-{suffix}.bin");
            let path = stream.with_file_name(&file);
            let prefix =
                format!("stream={id}-stream.txt layout={layout:?} stage={label} file={file}");
            let container = match fs::read(&path) {
                Ok(bytes) => bytes,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    writeln!(out, "missing-input {prefix}")?;
                    state.coverage.missing_input += 1;
                    continue;
                }
                Err(error) => return Err(format!("read {}: {error}", path.display()).into()),
            };
            check_container(
                &mut pack,
                &mut state,
                &mut out,
                Check {
                    stage,
                    container: &container,
                    prefix,
                    suffix: String::new(),
                    node_mask: key_node_mask(stage, node_mask),
                    flags,
                },
            )?;
        }
    }

    for path in &containers {
        let container =
            fs::read(path).map_err(|error| format!("read {}: {error}", path.display()))?;
        let Some(stage) = native_stage(&container) else {
            let digest = *blake3::hash(&container).as_bytes();
            if state.unknown_seen.insert(digest) {
                state.coverage.distinct += 1;
                state.coverage.unknown_stage += 1;
                writeln!(
                    out,
                    "unknown-stage file={} reason=no vertex, pixel, compute or mesh program",
                    file_label(path)
                )?;
            }
            continue;
        };
        let mask = key_node_mask(stage, node_mask);
        let prefix = format!("file={} stage={}", file_label(path), stage_name(stage));
        check_container(
            &mut pack,
            &mut state,
            &mut out,
            Check {
                stage,
                container: &container,
                prefix,
                suffix: format!(" mask={mask}"),
                node_mask: mask,
                flags,
            },
        )?;
    }

    for (stage, coverage) in &state.stages {
        let mut line = format!(
            "per-stage stage={} distinct={} present={} missing={}",
            stage_name(*stage),
            coverage.distinct,
            coverage.present,
            coverage.missing
        );
        if !coverage.first_missing.is_empty() {
            line.push_str(" first-missing=");
            line.push_str(&coverage.first_missing.join(","));
        }
        writeln!(out, "{line}")?;
    }
    if state.coverage.distinct == 0 {
        writeln!(out, "empty-audit reason=no containers audited")?;
    }
    writeln!(
        out,
        "totals distinct={} present={} missing={} unknown-stage={} missing-input={}",
        state.coverage.distinct,
        state.coverage.present,
        state.coverage.missing,
        state.coverage.unknown_stage,
        state.coverage.missing_input
    )?;
    Ok(state.coverage)
}

/// Give the translator the default adapter's host facts, as `native_pack`
/// does, so the fingerprint and pack keys match the builder and the loader.
fn configure_host() {
    if riptide_render::host::configure_default().is_none() {
        eprintln!("NATIVE-PACK host unknown; fingerprint keeps no host wave limit");
    }
}

fn run_with(args: impl Iterator<Item = OsString>, out: &mut impl Write) -> ExitCode {
    let args: Vec<_> = args.collect();
    if args.iter().any(|arg| {
        arg.to_str()
            .is_some_and(|text| text == "-h" || text == "--help")
    }) {
        print!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    configure_host();
    let current = riptide_shader::emit::translation_fingerprint();
    run_with_fingerprint(args.into_iter(), out, &current)
}

/// Gate and audit with the host facts the caller has configured. `run_with`
/// configures them once and computes `current` once; tests call this directly
/// to exercise a chosen host.
fn run_with_fingerprint(
    args: impl Iterator<Item = OsString>,
    out: &mut impl Write,
    current: &[u8],
) -> ExitCode {
    let options = match parse_args(args, current.len()) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("native_pack_coverage: {error}");
            return ExitCode::from(2);
        }
    };
    if let Some(expected) = options.expect_fingerprint.as_deref()
        && !fingerprint_matches(expected, current)
    {
        let (expected_text, current_text) = if expected.len() > 16 {
            (full_hex(expected), full_hex(current))
        } else {
            (fingerprint_hex(expected), fingerprint_hex(current))
        };
        writeln!(
            out,
            "fingerprint-mismatch expected={expected_text} current={current_text}"
        )
        .ok();
        return ExitCode::from(2);
    }
    let pack_fingerprint = match read_pack_fingerprint(&options.pack) {
        Ok(fingerprint) => fingerprint,
        Err(error) => {
            eprintln!("native_pack_coverage: {error}");
            return ExitCode::from(2);
        }
    };
    if let Some(sidecar) = pack_fingerprint.as_deref()
        && sidecar != current
    {
        writeln!(
            out,
            "pack-fingerprint-mismatch sidecar={} current={}",
            full_hex(sidecar),
            full_hex(current)
        )
        .ok();
        return ExitCode::from(2);
    }
    match audit(
        &options.dump,
        &options.pack,
        options.node_mask,
        options.flags,
        current,
        pack_fingerprint.as_deref(),
        out,
    ) {
        Ok(coverage) if coverage.passes() => ExitCode::SUCCESS,
        Ok(_) => ExitCode::from(1),
        Err(error) => {
            eprintln!("native_pack_coverage: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: impl Iterator<Item = OsString>) -> ExitCode {
    run_with(args, &mut io::stdout().lock())
}

fn main() -> ExitCode {
    run(std::env::args_os().skip(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use riptide_pack::{PackBuilder, PipelineKey, Stage};
    use riptide_render::roots::native_pack_flags;
    use riptide_shader::FourCC;
    use std::sync::Mutex;
    use std::time::{SystemTime, UNIX_EPOCH};

    /// The translator's host settings are process-wide, so one test at a time
    /// may configure them and derive keys from them.
    static HOST: Mutex<()> = Mutex::new(());

    struct HostGuard {
        _guard: std::sync::MutexGuard<'static, ()>,
    }

    impl HostGuard {
        fn new() -> Self {
            let guard = HOST.lock().unwrap_or_else(|error| error.into_inner());
            riptide_render::host::configure_default();
            Self { _guard: guard }
        }
    }

    /// Puts the process-wide wave cap back even when an assertion fails.
    struct RestoreWave(u32);

    impl Drop for RestoreWave {
        fn drop(&mut self) {
            riptide_shader::emit::set_host_max_wave(self.0);
        }
    }

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            let time = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
            let path = std::env::temp_dir().join(format!(
                "native-pack-coverage-{}-{}",
                std::process::id(),
                time.as_nanos()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn hex(key: &PipelineKey) -> String {
        blake3::Hash::from_bytes(key.hash).to_hex().to_string()
    }

    fn hex_bytes(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn current_fingerprint() -> Vec<u8> {
        riptide_shader::emit::translation_fingerprint()
    }

    #[test]
    fn configured_vendor_matches_a_full_sidecar_fingerprint_and_derives_its_keys() {
        let _host = HostGuard::new();
        let _restore = RestoreWave(riptide_shader::emit::host_settings()[0]);

        riptide_shader::emit::set_host_max_wave(0);
        let container = fspx_container();
        let zero_key = native_pack_key(HwStage::Cs, &container, 1, 0).unwrap();
        let zero_fingerprint = current_fingerprint();

        let profile = riptide_render::host::configure_vendor(riptide_render::host::VENDOR_NVIDIA);
        assert_eq!(profile.max, 32);
        let current = current_fingerprint();
        assert_ne!(
            current, zero_fingerprint,
            "the configured host must join the fingerprint"
        );
        let configured_key = native_pack_key(HwStage::Cs, &container, 1, 0).unwrap();
        assert_ne!(
            configured_key.hash, zero_key.hash,
            "the configured host must join the pack key"
        );

        let scratch = Scratch::new();
        let dir = &scratch.0;
        fs::write(dir.join("0123456789abcdef.bin"), &container).unwrap();
        let (pack_bytes, _) = pack_with_cs(&container);
        let pack = dir.join("fixture.hsh");
        fs::write(&pack, &pack_bytes).unwrap();
        // `native_pack` writes the full fingerprint as one hex line beside the
        // pack; the coverage tool must accept that same value.
        let sidecar = format!("{}\n", hex_bytes(&current));
        fs::write(dir.join("fixture.hsh.fingerprint"), &sidecar).unwrap();

        let mut output = Vec::new();
        let code = run_with_fingerprint(
            [
                OsString::from("--dump"),
                dir.clone().into_os_string(),
                OsString::from("--expect-fingerprint"),
                OsString::from(sidecar.trim()),
                pack.into_os_string(),
            ]
            .into_iter(),
            &mut output,
            &current,
        );
        let output = String::from_utf8(output).unwrap();
        assert_eq!(code, ExitCode::SUCCESS, "{output}");
        assert!(output.contains(&format!(
            "present file=0123456789abcdef.bin stage=CS key={} mask=1",
            hex(&configured_key)
        )));
        assert!(output.contains(&format!("fingerprint={}", fingerprint_hex(&current))));
    }

    fn dxbc(parts: &[(FourCC, &[u8])]) -> Vec<u8> {
        const HEADER: usize = 0x20;
        let table = HEADER + 4 * parts.len();
        let total = table + parts.iter().map(|(_, data)| 8 + data.len()).sum::<usize>();
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(b"DXBC");
        out.extend_from_slice(&[0; 16]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(total as u32).to_le_bytes());
        out.extend_from_slice(&(parts.len() as u32).to_le_bytes());
        let mut offset = table;
        for (_, data) in parts {
            out.extend_from_slice(&(offset as u32).to_le_bytes());
            offset += 8 + data.len();
        }
        for (fourcc, data) in parts {
            out.extend_from_slice(&fourcc.0);
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(data);
        }
        out
    }

    /// An `ACCC` part holding one FSPX compute program: enough of the native
    /// format for `native_stage` to name the stage, with no code.
    fn fspx_container() -> Vec<u8> {
        const PACKET_LEN: usize = 0x1c;
        const RECORDS: usize = 0x18;
        let packet_at = 0x10 + 3 * 16;
        let code_at = packet_at + PACKET_LEN;
        let metadata_at = code_at;
        let mut metadata = vec![0u8; RECORDS + 32];
        let metadata_size = metadata.len() - 0x14;
        metadata[0..4].copy_from_slice(&0x403u32.to_le_bytes());
        metadata[4..8].copy_from_slice(&(metadata_size as u32).to_le_bytes());
        metadata[0x14] = 0x40;
        metadata[RECORDS] = 0x43; // the shader-hash record ends the list

        let mut part = Vec::new();
        part.extend_from_slice(b"FSPX");
        part.extend_from_slice(&1u32.to_le_bytes());
        part.extend_from_slice(&3u32.to_le_bytes());
        part.extend_from_slice(&0u32.to_le_bytes());
        for (kind, offset, size) in [
            (0u32, packet_at, PACKET_LEN),
            (6, code_at, 0),
            (7, metadata_at, metadata.len()),
        ] {
            part.extend_from_slice(&kind.to_le_bytes());
            part.extend_from_slice(&(offset as u32).to_le_bytes());
            part.extend_from_slice(&(size as u32).to_le_bytes());
            part.extend_from_slice(&0u32.to_le_bytes());
        }
        part.extend_from_slice(&[0u8; PACKET_LEN]);
        part.extend_from_slice(&metadata);
        dxbc(&[(FourCC::ACCC, &part)])
    }

    fn pack_with_cs(container: &[u8]) -> (Vec<u8>, PipelineKey) {
        let flags = native_pack_flags(1, 0);
        let mut builder = PackBuilder::default();
        let key = builder
            .add(Stage::Cs, container, &flags, container.to_vec())
            .unwrap();
        (builder.build().unwrap().0, key)
    }

    #[test]
    fn dump_containers_report_per_stage_hits_misses_and_gate() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dir = &scratch.0;
        let present = fspx_container();
        let mut missing = Vec::new();
        for extra in 1..=4u8 {
            let mut container = present.clone();
            container.push(extra);
            missing.push(container);
        }
        fs::write(dir.join("0000000000000001.bin"), &present).unwrap();
        for (index, container) in missing.iter().enumerate() {
            fs::write(
                dir.join(format!("000000000000000{}.bin", index + 2)),
                container,
            )
            .unwrap();
        }
        // The same container under a second name is one distinct container.
        fs::write(dir.join("0000000000000006.bin"), &present).unwrap();
        fs::write(dir.join("ffffffffffffffff.bin"), b"not a native container").unwrap();
        let (pack_bytes, present_key) = pack_with_cs(&present);
        let pack = dir.join("fixture.hsh");
        fs::write(&pack, pack_bytes).unwrap();

        let mut output = Vec::new();
        let coverage = audit(dir, &pack, 0, 0, &current_fingerprint(), None, &mut output).unwrap();
        let output = String::from_utf8(output).unwrap();
        assert!(output.contains("Coverage is limited to the supplied dump containers."));
        assert!(output.contains(&format!(
            "present file=0000000000000001.bin stage=CS key={} mask=1",
            hex(&present_key)
        )));
        assert_eq!(output.matches("missing file=").count(), 4);
        let stage_line = output
            .lines()
            .find(|line| line.starts_with("per-stage stage=CS"))
            .expect("a CS stage summary");
        let first: Vec<_> = missing[..3]
            .iter()
            .map(|container| hex(&native_pack_key(HwStage::Cs, container, 1, 0).unwrap()))
            .collect();
        assert_eq!(
            stage_line,
            format!(
                "per-stage stage=CS distinct=5 present=1 missing=4 first-missing={}",
                first.join(",")
            )
        );
        let fourth = hex(&native_pack_key(HwStage::Cs, &missing[3], 1, 0).unwrap());
        assert!(output.contains("missing file=0000000000000005.bin"));
        assert!(!stage_line.contains(&fourth));
        assert!(output.contains(
            "unknown-stage file=ffffffffffffffff.bin reason=no vertex, pixel, compute or mesh program"
        ));
        assert!(
            output
                .contains("totals distinct=6 present=1 missing=4 unknown-stage=1 missing-input=0")
        );
        assert!(!coverage.passes());

        let code = run([
            OsString::from("--dump"),
            dir.clone().into_os_string(),
            pack.into_os_string(),
        ]
        .into_iter());
        assert_eq!(code, ExitCode::from(1));
    }

    #[test]
    fn a_fully_covered_dump_exits_success() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dir = &scratch.0;
        let container = fspx_container();
        fs::write(dir.join("0123456789abcdef.bin"), &container).unwrap();
        let (pack_bytes, _) = pack_with_cs(&container);
        let pack = dir.join("fixture.hsh");
        fs::write(&pack, pack_bytes).unwrap();

        let mut output = Vec::new();
        let coverage = audit(dir, &pack, 0, 0, &current_fingerprint(), None, &mut output).unwrap();
        assert!(coverage.passes());
        assert_eq!(
            run([
                OsString::from("--dump"),
                dir.clone().into_os_string(),
                pack.into_os_string(),
            ]
            .into_iter(),),
            ExitCode::SUCCESS
        );
    }

    #[test]
    fn a_corrupt_pack_blob_is_an_error_not_a_missing_key() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dir = &scratch.0;
        let container = fspx_container();
        fs::write(dir.join("0123456789abcdef.bin"), &container).unwrap();
        let (pack_bytes, key) = pack_with_cs(&container);
        let pack = dir.join("fixture.hsh");
        fs::write(&pack, &pack_bytes).unwrap();

        // Control: the unmodified pack still reports the entry present.
        let mut output = Vec::new();
        let coverage = audit(dir, &pack, 0, 0, &current_fingerprint(), None, &mut output).unwrap();
        let output = String::from_utf8(output).unwrap();
        assert!(coverage.passes(), "{output}");
        assert!(
            output.contains(&format!(
                "present file=0123456789abcdef.bin stage=CS key={} mask=1",
                hex(&key)
            )),
            "{output}"
        );

        // Locate the synthetic compute payload by its own bytes, then flip one
        // byte inside the blob. The pack header and directory stay intact.
        let container_at = pack_bytes
            .windows(container.len())
            .position(|window| window == container)
            .expect("the synthetic compute container in the pack");
        assert_eq!(
            pack_bytes
                .windows(container.len())
                .filter(|window| *window == container)
                .count(),
            1,
            "the container appears once, in the blob"
        );
        let mut corrupt = pack_bytes;
        corrupt[container_at + container.len() - 1] ^= 1;
        fs::write(&pack, &corrupt).unwrap();

        let mut output = Vec::new();
        let error = audit(dir, &pack, 0, 0, &current_fingerprint(), None, &mut output)
            .expect_err("a corrupt blob is an error, not a miss")
            .to_string();
        assert!(
            error.contains("file=0123456789abcdef.bin stage=CS"),
            "{error}"
        );
        assert!(error.contains(&format!("key={}", hex(&key))), "{error}");
        assert!(
            error.contains("blob hash does not match the bytes at entry 0"),
            "{error}"
        );
        assert!(!error.contains("is not in the pack"), "{error}");

        // The CLI path exits 1 with the audit error and never prints a missing
        // row for the corrupt entry.
        let mut cli_output = Vec::new();
        let code = run_with_fingerprint(
            [
                OsString::from("--dump"),
                dir.clone().into_os_string(),
                pack.into_os_string(),
            ]
            .into_iter(),
            &mut cli_output,
            &current_fingerprint(),
        );
        let cli_output = String::from_utf8(cli_output).unwrap();
        assert_eq!(code, ExitCode::from(1), "{cli_output}");
        assert!(!cli_output.contains("missing "), "{cli_output}");
        assert!(!cli_output.contains("present "), "{cli_output}");
    }

    #[test]
    fn legacy_stream_pairs_still_audit() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dir = &scratch.0;
        let first = dir.join("01-stream.txt");
        fs::write(
            &first,
            "\
call=1 size=72 stream=0x1000
  at=0x0 kind=1 size=24 stage=vertex code=0x2000 bytes=2
  at=0x18 kind=2 size=24 stage=pixel code=0x3000 bytes=2
  at=0x30 kind=12 size=24
    input elements=1 at=0x4000
    [0] POSITION index=0 format=6 slot=0 offset=0 class=0 step=0
",
        )
        .unwrap();
        fs::write(
            dir.join("02-stream.txt"),
            "\
call=2 size=72 stream=0x5000
  at=0x0 kind=6 size=24 stage=compute code=0x6000 bytes=2
  at=0x18 kind=2 size=24 stage=pixel code=0x7000 bytes=2
  at=0x30 kind=12 size=24
    input elements=1 at=0x8000
    [0] POSITION index=1 format=6 slot=0 offset=0 class=0 step=0
",
        )
        .unwrap();
        fs::write(dir.join("01-vertex.bin"), b"vs").unwrap();
        fs::write(dir.join("01-pixel.bin"), b"ps").unwrap();
        fs::write(dir.join("unrelated.txt"), "not a dump").unwrap();
        let pack = dir.join("fixture.hsh");
        let flags = native_pack_flags(0, 0);
        let mut builder = PackBuilder::default();
        let hit = builder.add(Stage::Vs, b"vs", &flags, vec![42]).unwrap();
        builder
            .add(Stage::Ps, b"ps", &native_pack_flags(0, 1), vec![43])
            .unwrap();
        let miss = PipelineKey::derive(Stage::Ps, b"ps", &flags);
        fs::write(&pack, builder.build().unwrap().0).unwrap();

        let mut output = Vec::new();
        let coverage = audit(dir, &pack, 0, 0, &current_fingerprint(), None, &mut output).unwrap();
        let output = String::from_utf8(output).unwrap();
        let hit = hex(&hit);
        let miss = hex(&miss);
        assert!(output.contains("Coverage is limited to the supplied dump containers."));
        assert!(output.contains(&format!(
            "present stream=01-stream.txt layout=\"[0] POSITION index=0 format=6 slot=0 offset=0 class=0 step=0\" stage=VS file=01-vertex.bin key={hit}"
        )));
        assert!(output.contains(&format!(
            "missing stream=01-stream.txt layout=\"[0] POSITION index=0 format=6 slot=0 offset=0 class=0 step=0\" stage=PS file=01-pixel.bin key={miss}"
        )));
        assert!(output.contains(
            "missing-input stream=02-stream.txt layout=\"[0] POSITION index=1 format=6 slot=0 offset=0 class=0 step=0\" stage=PS file=02-pixel.bin\n"
        ));
        assert!(output.contains(
            "missing-input stream=02-stream.txt layout=\"[0] POSITION index=1 format=6 slot=0 offset=0 class=0 step=0\" stage=CS file=02-compute.bin\n"
        ));
        assert!(output.contains("per-stage stage=VS distinct=1 present=1 missing=0"));
        assert!(output.contains(&format!(
            "per-stage stage=PS distinct=1 present=0 missing=1 first-missing={miss}"
        )));
        assert!(
            output
                .contains("totals distinct=2 present=1 missing=1 unknown-stage=0 missing-input=2")
        );
        assert!(!coverage.passes());
        assert_eq!(
            run([
                OsString::from("--dump"),
                dir.clone().into_os_string(),
                pack.clone().into_os_string(),
            ]
            .into_iter(),),
            ExitCode::from(1)
        );

        let mut output = Vec::new();
        audit(
            &first,
            &pack,
            0,
            0,
            &current_fingerprint(),
            None,
            &mut output,
        )
        .unwrap();
        let output = String::from_utf8(output).unwrap();
        assert!(!output.contains("02-stream.txt"));
        assert!(
            output
                .contains("totals distinct=2 present=1 missing=1 unknown-stage=0 missing-input=0")
        );
    }

    #[test]
    fn a_single_hash_bin_audits_like_a_one_container_directory() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dir = &scratch.0;
        let container = fspx_container();
        let single = dir.join("0123456789abcdef.bin");
        fs::write(&single, &container).unwrap();
        // A second, distinct container beside the named file. If the
        // single-file path scanned its parent directory, this decoy would
        // join the audit and the comparison below would fail.
        let mut decoy = container.clone();
        decoy.push(0xff);
        fs::write(dir.join("fedcba9876543210.bin"), &decoy).unwrap();
        let only = dir.join("only");
        fs::create_dir(&only).unwrap();
        fs::write(only.join("0123456789abcdef.bin"), &container).unwrap();
        let (pack_bytes, present_key) = pack_with_cs(&container);
        let pack = dir.join("fixture.hsh");
        fs::write(&pack, &pack_bytes).unwrap();

        let mut single_output = Vec::new();
        let single_coverage = audit(
            &single,
            &pack,
            0,
            0,
            &current_fingerprint(),
            None,
            &mut single_output,
        )
        .unwrap();
        let single_output = String::from_utf8(single_output).unwrap();
        let mut directory_output = Vec::new();
        let directory_coverage = audit(
            &only,
            &pack,
            0,
            0,
            &current_fingerprint(),
            None,
            &mut directory_output,
        )
        .unwrap();
        let directory_output = String::from_utf8(directory_output).unwrap();

        assert!(single_coverage.passes(), "{single_output}");
        assert_eq!(single_coverage, directory_coverage);
        assert_eq!(single_output, directory_output);
        assert!(
            single_output.contains(&format!(
                "present file=0123456789abcdef.bin stage=CS key={} mask=1",
                hex(&present_key)
            )),
            "{single_output}"
        );
        assert!(
            !single_output.contains("fedcba9876543210.bin"),
            "the named file must not pull in its sibling: {single_output}"
        );
        assert_eq!(
            run_with_fingerprint(
                [
                    single.clone().into_os_string(),
                    pack.clone().into_os_string(),
                ]
                .into_iter(),
                &mut Vec::new(),
                &current_fingerprint(),
            ),
            ExitCode::SUCCESS
        );

        // The parent directory holds the decoy, so scanning it is observable
        // in both the output and the coverage.
        let mut parent_output = Vec::new();
        let parent_coverage = audit(
            dir,
            &pack,
            0,
            0,
            &current_fingerprint(),
            None,
            &mut parent_output,
        )
        .unwrap();
        let parent_output = String::from_utf8(parent_output).unwrap();
        assert!(
            parent_output.contains(&format!(
                "missing file=fedcba9876543210.bin stage=CS key={} mask=1",
                hex(&native_pack_key(HwStage::Cs, &decoy, 1, 0).unwrap())
            )),
            "{parent_output}"
        );
        assert!(!parent_coverage.passes());
        assert_ne!(single_output, parent_output);

        // A pack without this container makes the same shape a miss. The single
        // file and the one-container directory must still agree.
        let (other_pack, _) = pack_with_cs(b"not the dumped container");
        fs::write(&pack, other_pack).unwrap();
        let missing_key = hex(&native_pack_key(HwStage::Cs, &container, 1, 0).unwrap());
        let mut single_output = Vec::new();
        let single_coverage = audit(
            &single,
            &pack,
            0,
            0,
            &current_fingerprint(),
            None,
            &mut single_output,
        )
        .unwrap();
        let single_output = String::from_utf8(single_output).unwrap();
        let mut directory_output = Vec::new();
        let directory_coverage = audit(
            &only,
            &pack,
            0,
            0,
            &current_fingerprint(),
            None,
            &mut directory_output,
        )
        .unwrap();
        let directory_output = String::from_utf8(directory_output).unwrap();

        assert!(!single_coverage.passes(), "{single_output}");
        assert_eq!(single_coverage, directory_coverage);
        assert_eq!(single_output, directory_output);
        assert!(
            single_output.contains(&format!(
                "missing file=0123456789abcdef.bin stage=CS key={missing_key} mask=1"
            )),
            "{single_output}"
        );
        assert!(
            !single_output.contains("fedcba9876543210.bin"),
            "{single_output}"
        );
        assert_eq!(
            run_with_fingerprint(
                [single.into_os_string(), pack.into_os_string()].into_iter(),
                &mut Vec::new(),
                &current_fingerprint(),
            ),
            ExitCode::from(1)
        );
    }

    #[test]
    fn a_single_stream_path_finds_its_siblings_beside_the_file() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dumps = scratch.0.join("dumps");
        fs::create_dir(&dumps).unwrap();
        let stream = dumps.join("07-stream.txt");
        fs::write(
            &stream,
            "\
call=7 size=48 stream=0x11000
  at=0x0 kind=1 size=24 stage=vertex code=0x12000 bytes=2
  at=0x18 kind=2 size=24 stage=pixel code=0x13000 bytes=2
",
        )
        .unwrap();
        fs::write(dumps.join("07-vertex.bin"), b"vs").unwrap();
        fs::write(dumps.join("07-pixel.bin"), b"ps").unwrap();
        let flags = native_pack_flags(0, 0);
        let mut builder = PackBuilder::default();
        let vs = builder.add(Stage::Vs, b"vs", &flags, vec![1]).unwrap();
        let ps = builder.add(Stage::Ps, b"ps", &flags, vec![2]).unwrap();
        let pack = scratch.0.join("fixture.hsh");
        fs::write(&pack, builder.build().unwrap().0).unwrap();

        let mut output = Vec::new();
        let coverage = audit(
            &stream,
            &pack,
            0,
            0,
            &current_fingerprint(),
            None,
            &mut output,
        )
        .unwrap();
        let output = String::from_utf8(output).unwrap();
        assert!(coverage.passes(), "{output}");
        assert!(
            output.contains(&format!(
                "present stream=07-stream.txt layout=\"not recorded\" stage=VS file=07-vertex.bin key={}",
                hex(&vs)
            )),
            "{output}"
        );
        assert!(
            output.contains(&format!(
                "present stream=07-stream.txt layout=\"not recorded\" stage=PS file=07-pixel.bin key={}",
                hex(&ps)
            )),
            "{output}"
        );
        assert_eq!(
            run_with_fingerprint(
                [stream.into_os_string(), pack.into_os_string()].into_iter(),
                &mut Vec::new(),
                &current_fingerprint(),
            ),
            ExitCode::SUCCESS
        );
    }

    #[test]
    fn an_unrecognized_single_path_is_refused_by_name_with_exit_one() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dir = &scratch.0;
        let pack = dir.join("fixture.hsh");
        fs::write(&pack, PackBuilder::default().build().unwrap().0).unwrap();
        let cases = [
            ("notes.txt", "not a stream or container"),
            ("not-a-number-stream.txt", "call=0\n"),
            ("0123456789abcde.bin", "15 hex digits"),
            (
                "0123456789abcdef.txt",
                "16 hex digits but the wrong extension",
            ),
            (
                "0123456789abcdef0.bin",
                "17 hex digits but the right extension",
            ),
            ("g123456789abcdef.bin", "non-hex stem"),
            ("-stream.txt", "empty stream id"),
        ];
        for (name, contents) in cases {
            let path = dir.join(name);
            fs::write(&path, contents).unwrap();
            let mut output = Vec::new();
            let error = audit(
                &path,
                &pack,
                0,
                0,
                &current_fingerprint(),
                None,
                &mut output,
            )
            .expect_err(name)
            .to_string();
            assert_eq!(
                error,
                format!(
                    "expected a dump directory, <id>-stream.txt, or <hash>.bin: {}",
                    path.display()
                ),
                "{name}"
            );
            assert!(
                output.is_empty(),
                "{name}: {}",
                String::from_utf8_lossy(&output)
            );
            assert_eq!(
                run_with_fingerprint(
                    [path.into_os_string(), pack.clone().into_os_string()].into_iter(),
                    &mut Vec::new(),
                    &current_fingerprint(),
                ),
                ExitCode::from(1),
                "{name}"
            );
        }
    }

    #[test]
    fn legacy_compute_uses_the_console_node_mask() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dir = &scratch.0;
        fs::write(
            dir.join("03-stream.txt"),
            "\
call=3 size=24 stream=0x9000
  at=0x0 kind=6 size=24 stage=compute code=0xa000 bytes=2
",
        )
        .unwrap();
        let container = fspx_container();
        fs::write(dir.join("03-compute.bin"), &container).unwrap();
        let mut builder = PackBuilder::default();
        let key = builder
            .add(Stage::Cs, &container, &native_pack_flags(1, 0), vec![1])
            .unwrap();
        let pack = dir.join("fixture.hsh");
        fs::write(&pack, builder.build().unwrap().0).unwrap();

        let mut output = Vec::new();
        let coverage = audit(dir, &pack, 0, 0, &current_fingerprint(), None, &mut output).unwrap();
        let output = String::from_utf8(output).unwrap();
        assert!(coverage.passes());
        assert!(output.contains(&format!(
            "present stream=03-stream.txt layout=\"not recorded\" stage=CS file=03-compute.bin key={}",
            hex(&key)
        )));
        assert!(output.contains("per-stage stage=CS distinct=1 present=1 missing=0"));
        assert!(
            output
                .contains("totals distinct=1 present=1 missing=0 unknown-stage=0 missing-input=0")
        );
        assert_eq!(
            run([
                OsString::from("--dump"),
                dir.clone().into_os_string(),
                pack.into_os_string(),
            ]
            .into_iter(),),
            ExitCode::SUCCESS
        );
    }

    #[test]
    fn an_empty_dump_directory_fails_with_a_named_reason() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dir = &scratch.0;
        let pack = dir.join("fixture.hsh");
        fs::write(&pack, PackBuilder::default().build().unwrap().0).unwrap();

        let mut output = Vec::new();
        let coverage = audit(dir, &pack, 0, 0, &current_fingerprint(), None, &mut output).unwrap();
        let output = String::from_utf8(output).unwrap();
        assert_eq!(coverage.distinct, 0);
        assert!(!coverage.passes());
        assert!(output.contains("empty-audit reason=no containers audited"));
        assert!(
            output
                .contains("totals distinct=0 present=0 missing=0 unknown-stage=0 missing-input=0")
        );
        assert_eq!(
            run([
                OsString::from("--dump"),
                dir.clone().into_os_string(),
                pack.into_os_string(),
            ]
            .into_iter(),),
            ExitCode::from(1)
        );
    }

    #[test]
    fn legacy_mesh_uses_the_graphics_node_mask() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dir = &scratch.0;
        fs::write(
            dir.join("05-stream.txt"),
            "\
call=5 size=24 stream=0xd000
  at=0x0 kind=24 size=24 stage=mesh code=0xe000 bytes=2
",
        )
        .unwrap();
        fs::write(dir.join("05-mesh.bin"), b"ms").unwrap();
        let mut builder = PackBuilder::default();
        let key = builder
            .add(Stage::Ms, b"ms", &native_pack_flags(0, 0), vec![2])
            .unwrap();
        let pack = dir.join("fixture.hsh");
        fs::write(&pack, builder.build().unwrap().0).unwrap();

        let mut output = Vec::new();
        let coverage = audit(dir, &pack, 0, 0, &current_fingerprint(), None, &mut output).unwrap();
        let output = String::from_utf8(output).unwrap();
        assert!(coverage.passes());
        assert!(output.contains(&format!(
            "present stream=05-stream.txt layout=\"not recorded\" stage=MS file=05-mesh.bin key={}",
            hex(&key)
        )));
        assert!(output.contains("per-stage stage=MS distinct=1 present=1 missing=0"));
        assert_eq!(
            run([
                OsString::from("--dump"),
                dir.clone().into_os_string(),
                pack.into_os_string(),
            ]
            .into_iter(),),
            ExitCode::SUCCESS
        );
    }

    #[test]
    fn a_stream_without_an_audited_container_fails_the_gate() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dir = &scratch.0;
        fs::write(
            dir.join("04-stream.txt"),
            "\
call=4 size=24 stream=0xb000
  at=0x0 kind=3 size=24 stage=domain code=0xc000 bytes=2
",
        )
        .unwrap();
        let pack = dir.join("fixture.hsh");
        fs::write(&pack, PackBuilder::default().build().unwrap().0).unwrap();

        let mut output = Vec::new();
        let coverage = audit(dir, &pack, 0, 0, &current_fingerprint(), None, &mut output).unwrap();
        let output = String::from_utf8(output).unwrap();
        assert_eq!(coverage.distinct, 0);
        assert!(!coverage.passes());
        assert!(output.contains("empty-audit reason=no containers audited"));
        assert!(
            output
                .contains("totals distinct=0 present=0 missing=0 unknown-stage=0 missing-input=0")
        );
        assert_eq!(
            run([
                OsString::from("--dump"),
                dir.clone().into_os_string(),
                pack.into_os_string(),
            ]
            .into_iter(),),
            ExitCode::from(1)
        );
    }

    #[test]
    fn an_unknown_stage_alone_fails_the_gate() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dir = &scratch.0;
        fs::write(dir.join("ffffffffffffffff.bin"), b"not a native container").unwrap();
        let pack = dir.join("fixture.hsh");
        fs::write(&pack, PackBuilder::default().build().unwrap().0).unwrap();

        let mut output = Vec::new();
        let coverage = audit(dir, &pack, 0, 0, &current_fingerprint(), None, &mut output).unwrap();
        let output = String::from_utf8(output).unwrap();
        assert!(output.contains(
            "unknown-stage file=ffffffffffffffff.bin reason=no vertex, pixel, compute or mesh program"
        ));
        assert!(
            output
                .contains("totals distinct=1 present=0 missing=0 unknown-stage=1 missing-input=0")
        );
        assert!(!coverage.passes());
        assert_eq!(
            run([
                OsString::from("--dump"),
                dir.clone().into_os_string(),
                pack.into_os_string(),
            ]
            .into_iter(),),
            ExitCode::from(1)
        );
    }

    #[test]
    fn explicit_node_mask_and_flags_select_the_pack_key() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dir = &scratch.0;
        let container = fspx_container();
        fs::write(dir.join("0123456789abcdef.bin"), &container).unwrap();
        let mut builder = PackBuilder::default();
        let key = builder
            .add(Stage::Cs, &container, &native_pack_flags(5, 9), vec![1])
            .unwrap();
        let pack = dir.join("fixture.hsh");
        fs::write(&pack, builder.build().unwrap().0).unwrap();

        let mut output = Vec::new();
        let coverage = audit(dir, &pack, 5, 9, &current_fingerprint(), None, &mut output).unwrap();
        let output = String::from_utf8(output).unwrap();
        assert!(coverage.passes());
        assert!(
            output.contains(
                "Keys use this build and its translation settings (node mask=5, flags=9)."
            )
        );
        assert!(output.contains(&format!(
            "present file=0123456789abcdef.bin stage=CS key={} mask=5",
            hex(&key)
        )));
        assert_eq!(
            run([
                OsString::from("--dump"),
                dir.clone().into_os_string(),
                OsString::from("--node-mask"),
                OsString::from("5"),
                OsString::from("--flags"),
                OsString::from("9"),
                pack.into_os_string(),
            ]
            .into_iter(),),
            ExitCode::SUCCESS
        );
    }

    fn full_fixture(dir: &Path) -> PathBuf {
        let container = fspx_container();
        fs::write(dir.join("0123456789abcdef.bin"), &container).unwrap();
        let (pack_bytes, _) = pack_with_cs(&container);
        let pack = dir.join("fixture.hsh");
        fs::write(&pack, pack_bytes).unwrap();
        pack
    }

    #[test]
    fn header_carries_the_translation_fingerprint() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dir = &scratch.0;
        let pack = full_fixture(dir);
        let fingerprint = current_fingerprint();

        let mut output = Vec::new();
        audit(dir, &pack, 0, 0, &fingerprint, None, &mut output).unwrap();
        let output = String::from_utf8(output).unwrap();
        let expected = format!("fingerprint={}", fingerprint_hex(&fingerprint));
        let header = output
            .lines()
            .find(|line| line.starts_with("fingerprint="))
            .expect("a fingerprint header line");
        assert_eq!(header, expected);
        assert!(output.find(&expected).unwrap() < output.find("present file=").unwrap());
    }

    #[test]
    fn matching_expected_fingerprint_audits() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dir = &scratch.0;
        let pack = full_fixture(dir);
        let current = riptide_shader::emit::translation_fingerprint();
        for expected in [
            fingerprint_hex(&current),
            hex_bytes(&current),
            fingerprint_hex(&current).to_uppercase(),
        ] {
            let mut output = Vec::new();
            let code = run_with(
                [
                    OsString::from("--dump"),
                    dir.clone().into_os_string(),
                    OsString::from("--expect-fingerprint"),
                    OsString::from(&expected),
                    pack.clone().into_os_string(),
                ]
                .into_iter(),
                &mut output,
            );
            let output = String::from_utf8(output).unwrap();
            assert_eq!(code, ExitCode::SUCCESS, "{output}");
            assert!(
                output.contains("present file=0123456789abcdef.bin"),
                "{output}"
            );
            assert!(output.contains(&format!("fingerprint={}", fingerprint_hex(&current))));
        }
    }

    #[test]
    fn a_different_expected_fingerprint_exits_two_without_auditing() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dir = &scratch.0;
        let pack = full_fixture(dir);
        let expected = "00".repeat(16);

        let mut output = Vec::new();
        let code = run_with(
            [
                OsString::from("--dump"),
                dir.clone().into_os_string(),
                OsString::from("--expect-fingerprint"),
                OsString::from(&expected),
                pack.into_os_string(),
            ]
            .into_iter(),
            &mut output,
        );
        let output = String::from_utf8(output).unwrap();
        assert_eq!(code, ExitCode::from(2), "{output}");
        let expected_line = format!(
            "fingerprint-mismatch expected={expected} current={}",
            fingerprint_hex(&riptide_shader::emit::translation_fingerprint())
        );
        assert_eq!(output.lines().next(), Some(expected_line.as_str()));
        assert!(!output.contains("present "), "{output}");
        assert!(!output.contains("missing "), "{output}");
        assert!(!output.contains("Coverage is limited"), "{output}");

        // The gate runs before any dump or pack read: paths that do not exist
        // still exit 2 with the mismatch line instead of the audit's exit 1.
        let mut output = Vec::new();
        assert_eq!(
            run_with(
                [
                    OsString::from("--expect-fingerprint"),
                    OsString::from(&expected),
                    OsString::from("missing-dump"),
                    OsString::from("missing.hsh"),
                ]
                .into_iter(),
                &mut output,
            ),
            ExitCode::from(2)
        );
        assert!(
            String::from_utf8(output)
                .unwrap()
                .starts_with("fingerprint-mismatch ")
        );
    }

    #[test]
    fn a_full_expected_fingerprint_mismatch_after_byte_sixteen_prints_both_values() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dir = &scratch.0;
        let pack = full_fixture(dir);
        let current = riptide_shader::emit::translation_fingerprint();
        let mut changed = current.clone();
        changed[20] ^= 0xff;
        assert_eq!(
            changed[..16],
            current[..16],
            "the difference starts after the truncation point"
        );
        let expected = hex_bytes(&changed);

        let mut output = Vec::new();
        let code = run_with(
            [
                OsString::from("--dump"),
                dir.clone().into_os_string(),
                OsString::from("--expect-fingerprint"),
                OsString::from(&expected),
                pack.into_os_string(),
            ]
            .into_iter(),
            &mut output,
        );
        let output = String::from_utf8(output).unwrap();
        assert_eq!(code, ExitCode::from(2), "{output}");
        let line = output.lines().next().expect("the mismatch line");
        assert_eq!(
            line,
            format!(
                "fingerprint-mismatch expected={expected} current={}",
                hex_bytes(&current)
            ),
            "a difference after byte 16 must show the full values"
        );
        assert!(!output.contains("present "), "{output}");
    }

    #[test]
    fn a_matching_pack_sidecar_prints_and_audits() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dir = &scratch.0;
        let pack = full_fixture(dir);
        let current = current_fingerprint();
        fs::write(
            dir.join("fixture.hsh.fingerprint"),
            format!("{}\n", hex_bytes(&current)),
        )
        .unwrap();

        let mut output = Vec::new();
        let code = run_with(
            [
                OsString::from("--dump"),
                dir.clone().into_os_string(),
                pack.into_os_string(),
            ]
            .into_iter(),
            &mut output,
        );
        let output = String::from_utf8(output).unwrap();
        assert_eq!(code, ExitCode::SUCCESS, "{output}");
        assert!(
            output.contains(&format!("pack-fingerprint={}", fingerprint_hex(&current))),
            "{output}"
        );
        assert!(
            output.contains("present file=0123456789abcdef.bin"),
            "{output}"
        );
    }

    #[test]
    fn a_different_pack_sidecar_exits_two_without_auditing() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dir = &scratch.0;
        let pack = full_fixture(dir);
        let current = current_fingerprint();
        let mut altered = current.clone();
        altered[20] ^= 0xff;
        assert_eq!(
            altered[..16],
            current[..16],
            "the difference starts after the truncation point"
        );
        fs::write(
            dir.join("fixture.hsh.fingerprint"),
            format!("{}\n", hex_bytes(&altered)),
        )
        .unwrap();

        let mut output = Vec::new();
        let code = run_with(
            [
                OsString::from("--dump"),
                dir.clone().into_os_string(),
                pack.into_os_string(),
            ]
            .into_iter(),
            &mut output,
        );
        let output = String::from_utf8(output).unwrap();
        assert_eq!(code, ExitCode::from(2), "{output}");
        let expected = format!(
            "pack-fingerprint-mismatch sidecar={} current={}",
            full_hex(&altered),
            full_hex(&current)
        );
        assert_eq!(
            output.lines().next(),
            Some(expected.as_str()),
            "a difference after byte 16 must show the full values"
        );
        assert!(!output.contains("present "), "{output}");
        assert!(!output.contains("missing "), "{output}");
        assert!(!output.contains("Coverage is limited"), "{output}");
    }

    #[test]
    fn a_different_length_pack_sidecar_exits_two_with_full_values() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dir = &scratch.0;
        let pack = full_fixture(dir);
        let current = current_fingerprint();
        assert!(
            current.len() > 16,
            "the full fingerprint is longer than its prefix"
        );
        // Valid even-length hex at lengths that are neither 16 bytes nor the
        // current full length: 17 bytes (shorter) and one byte longer. The
        // loader decodes both and refuses them as stale.
        for sidecar in ["ab".repeat(17), "cd".repeat(current.len() + 1)] {
            fs::write(dir.join("fixture.hsh.fingerprint"), format!("{sidecar}\n")).unwrap();

            let mut output = Vec::new();
            let code = run_with(
                [
                    OsString::from("--dump"),
                    dir.clone().into_os_string(),
                    pack.clone().into_os_string(),
                ]
                .into_iter(),
                &mut output,
            );
            let output = String::from_utf8(output).unwrap();
            assert_eq!(code, ExitCode::from(2), "{output}");
            assert_eq!(
                output,
                format!(
                    "pack-fingerprint-mismatch sidecar={sidecar} current={}\n",
                    full_hex(&current)
                ),
                "a valid sidecar of any length must name both full values and nothing else"
            );
        }
    }

    #[test]
    fn a_sixteen_byte_pack_sidecar_prefix_is_a_mismatch() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dir = &scratch.0;
        let pack = full_fixture(dir);
        let current = current_fingerprint();
        assert!(
            current.len() > 16,
            "the full fingerprint is longer than its prefix"
        );
        let prefix = full_hex(&current[..16]);
        fs::write(dir.join("fixture.hsh.fingerprint"), format!("{prefix}\n")).unwrap();

        let mut output = Vec::new();
        let code = run_with(
            [
                OsString::from("--dump"),
                dir.clone().into_os_string(),
                pack.into_os_string(),
            ]
            .into_iter(),
            &mut output,
        );
        let output = String::from_utf8(output).unwrap();
        assert_eq!(code, ExitCode::from(2), "{output}");
        assert_eq!(
            output,
            format!(
                "pack-fingerprint-mismatch sidecar={prefix} current={}\n",
                full_hex(&current)
            ),
            "the sidecar compares exactly as the loader does; a 16-byte prefix is stale"
        );
    }

    #[test]
    fn a_pack_sidecar_mismatch_is_the_only_output_before_any_read() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dir = &scratch.0;
        let current = current_fingerprint();
        let sidecar = "00".repeat(current.len());
        // No pack and no dump exist. The sidecar gate must run first and print
        // only its named line; the audit would otherwise fail with exit 1.
        fs::write(dir.join("missing.hsh.fingerprint"), format!("{sidecar}\n")).unwrap();

        let mut output = Vec::new();
        let code = run_with(
            [
                OsString::from("--dump"),
                dir.join("missing-dump").into_os_string(),
                dir.join("missing.hsh").into_os_string(),
            ]
            .into_iter(),
            &mut output,
        );
        let output = String::from_utf8(output).unwrap();
        assert_eq!(code, ExitCode::from(2), "{output}");
        assert_eq!(
            output,
            format!(
                "pack-fingerprint-mismatch sidecar={sidecar} current={}\n",
                full_hex(&current)
            ),
            "the mismatch line is the only output and the audit never runs"
        );
    }

    #[test]
    fn a_malformed_pack_sidecar_exits_two_without_auditing() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dir = &scratch.0;
        let pack = full_fixture(dir);
        for sidecar in [
            b"zz\n".as_slice(),
            b"0\n".as_slice(),
            b"".as_slice(),
            b" \n".as_slice(),
            b"\xff\xfe".as_slice(),
        ] {
            fs::write(dir.join("fixture.hsh.fingerprint"), sidecar).unwrap();

            let mut output = Vec::new();
            let code = run_with(
                [
                    OsString::from("--dump"),
                    dir.clone().into_os_string(),
                    pack.clone().into_os_string(),
                ]
                .into_iter(),
                &mut output,
            );
            assert_eq!(code, ExitCode::from(2), "{sidecar:?}");
            assert!(
                output.is_empty(),
                "{sidecar:?}: {}",
                String::from_utf8_lossy(&output)
            );
        }
    }

    #[test]
    fn an_absent_pack_sidecar_is_reported_and_audits() {
        let _host = HostGuard::new();
        let scratch = Scratch::new();
        let dir = &scratch.0;
        let pack = full_fixture(dir);

        let mut output = Vec::new();
        let code = run_with(
            [
                OsString::from("--dump"),
                dir.clone().into_os_string(),
                pack.into_os_string(),
            ]
            .into_iter(),
            &mut output,
        );
        let output = String::from_utf8(output).unwrap();
        assert_eq!(code, ExitCode::SUCCESS, "{output}");
        assert!(output.contains("pack-fingerprint=absent"), "{output}");
        assert!(
            output.contains("present file=0123456789abcdef.bin"),
            "{output}"
        );
    }

    #[test]
    fn malformed_expected_fingerprint_is_a_usage_error() {
        let _host = HostGuard::new();
        let full_len = current_fingerprint().len();
        let malformed = [
            "not-hex".to_owned(),
            "abc".to_owned(),
            "0011".to_owned(),
            "00".repeat(15),
            "00".repeat(17),
            format!("{}0", "00".repeat(16)),
        ];
        for value in &malformed {
            assert!(
                parse_args(
                    ["--expect-fingerprint", value, "dumps", "pack.hsh"]
                        .map(OsString::from)
                        .into_iter(),
                    full_len,
                )
                .is_err()
            );
            assert_eq!(
                run_with(
                    [
                        OsString::from("--expect-fingerprint"),
                        OsString::from(value),
                        OsString::from("dumps"),
                        OsString::from("pack.hsh"),
                    ]
                    .into_iter(),
                    &mut Vec::new(),
                ),
                ExitCode::from(2)
            );
        }
    }

    #[test]
    fn dump_and_key_options_parse() {
        let _host = HostGuard::new();
        let full_len = current_fingerprint().len();
        let options = parse_args(
            [
                "--dump",
                "dumps",
                "--node-mask",
                "0x7",
                "--flags",
                "19",
                "pack.hsh",
            ]
            .map(OsString::from)
            .into_iter(),
            full_len,
        )
        .unwrap();
        assert_eq!(
            options,
            Options {
                dump: PathBuf::from("dumps"),
                pack: PathBuf::from("pack.hsh"),
                node_mask: 7,
                flags: 19,
                expect_fingerprint: None,
            }
        );

        let legacy = parse_args(
            ["dumps", "pack.hsh"].map(OsString::from).into_iter(),
            full_len,
        )
        .unwrap();
        assert_eq!(
            legacy,
            Options {
                dump: PathBuf::from("dumps"),
                pack: PathBuf::from("pack.hsh"),
                node_mask: 0,
                flags: 0,
                expect_fingerprint: None,
            }
        );

        for malformed in [
            &["only-one"][..],
            &["--dump", "dumps", "pack.hsh", "extra"],
            &["--flags", "nope", "dumps", "pack.hsh"],
            &["--unknown", "dumps", "pack.hsh"],
        ] {
            assert!(
                parse_args(
                    malformed
                        .iter()
                        .map(OsString::from)
                        .collect::<Vec<_>>()
                        .into_iter(),
                    full_len,
                )
                .is_err()
            );
        }

        for (repeated, expected) in [
            (
                &["--node-mask", "1", "--node-mask", "2", "dumps", "pack.hsh"][..],
                "--node-mask was given twice",
            ),
            (
                &["--flags", "1", "--flags", "2", "dumps", "pack.hsh"][..],
                "--flags was given twice",
            ),
        ] {
            assert_eq!(
                parse_args(
                    repeated
                        .iter()
                        .map(OsString::from)
                        .collect::<Vec<_>>()
                        .into_iter(),
                    full_len,
                ),
                Err(expected.to_owned())
            );
        }
        assert_eq!(
            run([OsString::from("only-one")].into_iter()),
            ExitCode::from(2)
        );
    }
}
