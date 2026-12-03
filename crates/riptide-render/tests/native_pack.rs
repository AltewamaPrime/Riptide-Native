use std::{fs, path::PathBuf, process::Command};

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
