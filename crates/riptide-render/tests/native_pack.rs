use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::{Mutex, MutexGuard},
};

fn temp_dir(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("native-pack-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn run(args: &[&std::ffi::OsStr]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_native_pack"))
        .args(args)
        .output()
        .expect("run native_pack")
}

/// The translator's host wave is process-wide. Tests that set it must not run
/// beside each other.
static HOST: Mutex<()> = Mutex::new(());

/// Holds the host lock and puts the process-wide wave cap back even when an
/// assertion fails.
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

#[test]
fn single_input_output_alias_is_refused_before_reading() {
    let dir = temp_dir("single");
    let input = dir.join("input.xsc");
    fs::write(&input, b"original-container").unwrap();
    let output = run(&[input.as_os_str(), input.as_os_str()]);
    assert_eq!(output.status.code(), Some(2), "{:?}", output.stderr);
    assert_eq!(fs::read(&input).unwrap(), b"original-container");
    let _ = fs::remove_dir_all(dir);
}

fn field<'a>(text: &'a str, name: &str) -> &'a str {
    text.split_whitespace()
        .find_map(|token| token.strip_prefix(name))
        .unwrap_or_else(|| panic!("{name} missing from {text}"))
}

fn prefix(hash: &[u8; 32]) -> String {
    hash.iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Mirrors the binary's `key_node_mask`: a requested mask of 0 selects the
/// stage's console default, which is node 1 for compute and node 0 for
/// graphics.
fn key_node_mask(stage: riptide_pack::Stage, requested: u32) -> u32 {
    match (stage, requested) {
        (riptide_pack::Stage::Cs, 0) => 1,
        (_, 0) => 0,
        (_, requested) => requested,
    }
}

#[test]
fn a_synthetic_one_entry_pack_reports_match_and_mismatch() {
    let _host = HostGuard::new();
    // The binary applies the default adapter's wave cap before it derives the
    // profile. Learn that cap from the binary itself, then give this process the
    // same cap so the synthetic pack is keyed at the same profile.
    let profile = run(&["--fingerprint".as_ref()]);
    assert_eq!(profile.status.code(), Some(0), "{:?}", profile.stderr);
    let profile_text = String::from_utf8_lossy(&profile.stdout);
    assert!(profile_text.starts_with("NATIVE-PACK fingerprint "));
    assert_eq!(field(&profile_text, "source=").len(), 16);
    for switch in field(&profile_text, "switches=").split(',') {
        assert!(switch.starts_with("VICTORY_"), "{switch}");
        assert!(switch.contains('='), "{switch}");
    }
    assert_eq!(field(&profile_text, "hex=").len(), 32);
    assert!(field(&profile_text, "fp_len=").parse::<usize>().unwrap() > 32);
    let wave: u32 = field(&profile_text, "wave=").parse().unwrap();
    riptide_shader::emit::set_host_max_wave(wave);

    let dir = temp_dir("fingerprint");
    let source = b"synthetic one-entry container";
    let source_path = dir.join("source.xsc");
    fs::write(&source_path, source).unwrap();
    // A compute entry is stored under the console node mask, not the raw
    // requested 0. `--fingerprint` derives the key from the pack entry's stage
    // and must apply the same default, otherwise this pack reports match=false.
    let key_mask = key_node_mask(riptide_pack::Stage::Cs, 0);
    assert_eq!(key_mask, 1);
    let flags = riptide_render::roots::native_pack_flags(key_mask, 0);
    let mut builder = riptide_pack::PackBuilder::default();
    let key = builder
        .add(riptide_pack::Stage::Cs, source, &flags, vec![0xa5])
        .unwrap();
    let (bytes, _) = builder.build().unwrap();
    let pack_path = dir.join("pack.hsh");
    fs::write(&pack_path, bytes).unwrap();

    let output = run(&[
        "--fingerprint".as_ref(),
        pack_path.as_os_str(),
        source_path.as_os_str(),
    ]);
    assert_eq!(output.status.code(), Some(0), "{:?}", output.stderr);
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(field(&text, "first="), prefix(&key.hash));
    assert_eq!(field(&text, "key="), prefix(&key.hash));
    assert_eq!(field(&text, "match="), "true");

    // A switch that joins the translation fingerprint changes the flags, so the
    // pack's first key no longer matches the current profile.
    let changed = if riptide_shader::emit::group_sync() == 0 {
        "1"
    } else {
        "0"
    };
    let output = Command::new(env!("CARGO_BIN_EXE_native_pack"))
        .args([
            "--fingerprint".as_ref(),
            pack_path.as_os_str(),
            source_path.as_os_str(),
        ])
        .env("VICTORY_GROUP_SYNC", changed)
        .output()
        .expect("run native_pack");
    assert_eq!(output.status.code(), Some(0), "{:?}", output.stderr);
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(field(&text, "first="), prefix(&key.hash));
    assert_eq!(field(&text, "match="), "false");

    // Without the source container the key cannot be re-derived, so the command
    // still reports the pack's first key and a false match.
    let output = run(&["--fingerprint".as_ref(), pack_path.as_os_str()]);
    assert_eq!(output.status.code(), Some(0), "{:?}", output.stderr);
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(field(&text, "first="), prefix(&key.hash));
    assert_eq!(field(&text, "key="), "-");
    assert_eq!(field(&text, "match="), "false");
    let _ = fs::remove_dir_all(dir);
}

/// A row is keyed with the host wave profile the merge was told to use. The
/// runtime configures its adapter's profile before it derives the lookup key,
/// so a synthetic row must be found under its own profile and under neither of
/// the other two. Wave 0 is the unknown-host profile the old `--merge-manifest`
/// path silently used; it must match neither NVIDIA's 32 nor AMD's 64.
#[test]
fn a_synthetic_row_is_found_only_under_the_profile_it_was_keyed_for() {
    let _host = HostGuard::new();
    let profiles = [
        (
            "nvidia",
            riptide_render::host::waves_for_vendor(riptide_render::host::VENDOR_NVIDIA),
        ),
        (
            "amd",
            riptide_render::host::waves_for_vendor(riptide_render::host::VENDOR_AMD),
        ),
        (
            "wave-0",
            riptide_render::host::HostWaves { vendor: 0, max: 0 },
        ),
    ];
    let source = b"synthetic wave-profile row";
    let stage = riptide_pack::Stage::Cs;
    let node_mask = key_node_mask(stage, 0);

    for (built_name, built) in profiles {
        let mut builder = riptide_pack::PackBuilder::default();
        let key = riptide_render::roots::native_pack_add_for_profile(
            &mut builder,
            built,
            stage,
            source,
            node_mask,
            0,
            vec![0xa5],
        )
        .unwrap();
        assert_eq!(key.stage, stage);
        let (bytes, _) = builder.build().unwrap();
        let mut pack = riptide_pack::PackReader::open(bytes).unwrap();
        assert!(
            pack.lookup(&key).is_ok(),
            "the stored {built_name} row is missing"
        );

        for (lookup_name, lookup) in profiles {
            let lookup_key = riptide_render::roots::native_pack_key_for_profile(
                lookup,
                riptide_shader::HwStage::Cs,
                source,
                node_mask,
                0,
            )
            .unwrap();
            let found = pack.lookup(&lookup_key).is_ok();
            assert_eq!(
                found,
                built_name == lookup_name,
                "a {built_name} row (wave {}) must be found only under its own \
                 profile; lookup {lookup_name} (wave {}) returned found={found}",
                built.max,
                lookup.max
            );
        }
    }
}

#[test]
fn merge_output_aliasing_existing_or_container_is_refused() {
    let dir = temp_dir("merge");
    let existing = dir.join("existing.hsh");
    let container = dir.join("input.xsc");
    fs::write(&existing, b"existing-pack").unwrap();
    fs::write(&container, b"container").unwrap();

    let output = run(&[
        "--merge".as_ref(),
        existing.as_os_str(),
        existing.as_os_str(),
    ]);
    assert_eq!(output.status.code(), Some(2), "{:?}", output.stderr);
    assert_eq!(fs::read(&existing).unwrap(), b"existing-pack");

    let output = run(&[
        "--merge".as_ref(),
        container.as_os_str(),
        existing.as_os_str(),
        container.as_os_str(),
    ]);
    assert_eq!(output.status.code(), Some(2), "{:?}", output.stderr);
    assert_eq!(fs::read(&container).unwrap(), b"container");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn merge_manifest_output_aliasing_a_row_container_is_refused() {
    let dir = temp_dir("merge-manifest-alias");
    let existing = dir.join("existing.hsh");
    let container = dir.join("input.xsc");
    let manifest = dir.join("manifest.tsv");
    fs::write(&existing, b"existing-pack").unwrap();
    fs::write(&container, b"container").unwrap();
    let rows = format!("{}\t0\t0\n", container.display());
    fs::write(&manifest, &rows).unwrap();

    for allow_partial in [false, true] {
        let mut args: Vec<&std::ffi::OsStr> = vec!["--merge-manifest".as_ref()];
        if allow_partial {
            args.push("--allow-partial".as_ref());
        }
        args.extend([
            container.as_os_str(),
            existing.as_os_str(),
            manifest.as_os_str(),
        ]);
        let output = run(&args);
        assert_eq!(
            output.status.code(),
            Some(2),
            "allow_partial={allow_partial}: {:?}",
            output.stderr
        );
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("resolves to input"),
            "allow_partial={allow_partial}: {:?}",
            output.stderr
        );
        assert_eq!(fs::read(&container).unwrap(), b"container");
        assert_eq!(fs::read(&manifest).unwrap(), rows.as_bytes());
        assert_eq!(fs::read(&existing).unwrap(), b"existing-pack");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn merge_manifest_rejects_a_malformed_row_with_its_line_before_writing() {
    let dir = temp_dir("merge-manifest-malformed");
    let existing = dir.join("existing.hsh");
    let output = dir.join("merged.hsh");
    let sidecar = dir.join("merged.hsh.fingerprint");
    fs::write(&existing, b"existing-pack").unwrap();

    for (name, row) in [
        ("bad-node-mask", "container\tnotanumber\t0\n"),
        ("two-columns", "container\t0\n"),
        ("five-columns", "container\t0\t0\tabc\textra\n"),
    ] {
        let manifest = dir.join(format!("{name}.tsv"));
        fs::write(
            &manifest,
            format!("container\tnode_mask\tpso_flags\texpected-key\n{row}"),
        )
        .unwrap();
        let result = run(&[
            "--merge-manifest".as_ref(),
            output.as_os_str(),
            existing.as_os_str(),
            manifest.as_os_str(),
        ]);
        assert_ne!(result.status.code(), Some(0), "{name}: {:?}", result.stderr);
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            stderr.contains("NATIVE-PACK manifest line 2:"),
            "{name}: {stderr}"
        );
        assert!(!output.exists(), "{name}: output pack was written");
        assert!(!sidecar.exists(), "{name}: output sidecar was written");
    }
    let _ = fs::remove_dir_all(dir);
}
