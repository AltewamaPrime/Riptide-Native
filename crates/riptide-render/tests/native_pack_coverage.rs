//! Exercise the `native_pack_coverage` binary's command-line exit contract.
//!
//! The binary's own tests call `run_with_fingerprint` and `audit` in process,
//! so they cannot see `main` -> `run` -> `run_with`, `--help`, or the process
//! exit codes. These tests run the built binary and check the 0/1/2 contract:
//! success and usage, plus an audit miss.

use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::{Mutex, MutexGuard},
};

/// The translator's host wave is process-wide. Tests that configure it must
/// not run beside each other, and must put it back even on failure.
static HOST: Mutex<()> = Mutex::new(());

struct HostGuard {
    _guard: MutexGuard<'static, ()>,
    previous: u32,
}

impl HostGuard {
    fn new() -> Self {
        let guard = HOST.lock().unwrap_or_else(|error| error.into_inner());
        let previous = riptide_shader::emit::host_settings()[0];
        Self {
            _guard: guard,
            previous,
        }
    }
}

impl Drop for HostGuard {
    fn drop(&mut self) {
        riptide_shader::emit::set_host_max_wave(self.previous);
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "native-pack-coverage-{name}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn run(args: &[&std::ffi::OsStr]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_native_pack_coverage"))
        .args(args)
        .output()
        .expect("run native_pack_coverage")
}

fn stderr(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn help_exits_zero() {
    for flag in ["--help", "-h"] {
        let output = run(&[flag.as_ref()]);
        assert_eq!(output.status.code(), Some(0), "{flag}: {}", stderr(&output));
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.starts_with("usage: native_pack_coverage "),
            "{flag}: {stdout}"
        );
        assert!(stdout.contains("-h, --help"), "{flag}: {stdout}");
    }
}

#[test]
fn no_arguments_exits_two() {
    let output = run(&[]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("usage: native_pack_coverage"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn a_missing_pack_argument_exits_two() {
    let dir = temp_dir("missing-pack");
    let output = run(&["--dump".as_ref(), dir.as_os_str()]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("usage: native_pack_coverage"),
        "{}",
        stderr(&output)
    );
    let _ = fs::remove_dir_all(dir);
}

/// A DXBC header and part table around one `ACCC` part holding a synthetic
/// FSPX compute program. It names a stage but carries no code or game bytes.
fn synthetic_compute_container() -> Vec<u8> {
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

    const HEADER: usize = 0x20;
    let table = HEADER + 4;
    let total = table + 8 + part.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"DXBC");
    out.extend_from_slice(&[0; 16]);
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&(table as u32).to_le_bytes());
    out.extend_from_slice(b"ACCC");
    out.extend_from_slice(&(part.len() as u32).to_le_bytes());
    out.extend_from_slice(&part);
    out
}

#[test]
fn a_clean_synthetic_pack_exits_zero() {
    // The binary configures the default host before it derives the
    // fingerprint, and the pack key includes that fingerprint. Apply the same
    // host facts here so the synthetic pack is keyed for the child's profile.
    let _host = HostGuard::new();
    let _ = riptide_render::host::configure_default();
    let dir = temp_dir("clean");
    let dump = dir.join("dump");
    fs::create_dir(&dump).unwrap();
    let container = synthetic_compute_container();
    fs::write(dump.join("0123456789abcdef.bin"), &container).unwrap();

    let flags = riptide_render::roots::native_pack_flags(1, 0);
    let mut builder = riptide_pack::PackBuilder::default();
    let key = riptide_render::roots::native_pack_key(riptide_shader::HwStage::Cs, &container, 1, 0)
        .unwrap();
    let added = builder
        .add(
            riptide_pack::Stage::Cs,
            &container,
            &flags,
            container.clone(),
        )
        .unwrap();
    assert_eq!(added, key);
    let (bytes, _) = builder.build().unwrap();
    let pack = dir.join("fixture.hsh");
    fs::write(&pack, bytes).unwrap();

    let output = run(&["--dump".as_ref(), dump.as_os_str(), pack.as_os_str()]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("present file=0123456789abcdef.bin stage=CS"),
        "{stdout}"
    );
    assert!(
        stdout.contains("totals distinct=1 present=1 missing=0 unknown-stage=0 missing-input=0"),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn an_uncovered_synthetic_pack_exits_one() {
    let dir = temp_dir("uncovered");
    let dump = dir.join("dump");
    fs::create_dir(&dump).unwrap();
    fs::write(
        dump.join("0123456789abcdef.bin"),
        synthetic_compute_container(),
    )
    .unwrap();
    let (bytes, _) = riptide_pack::PackBuilder::default().build().unwrap();
    let pack = dir.join("empty.hsh");
    fs::write(&pack, bytes).unwrap();

    let output = run(&["--dump".as_ref(), dump.as_os_str(), pack.as_os_str()]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("missing file=0123456789abcdef.bin stage=CS"),
        "{stdout}"
    );
    assert!(
        stdout.contains("totals distinct=1 present=0 missing=1 unknown-stage=0 missing-input=0"),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(dir);
}
