use std::{
    env,
    error::Error,
    fmt::Write as FmtWrite,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

use riptide_pack::{Census, Manifest, report::build_pack};

const USAGE: &str = "Usage: pack-build --census <file> --blobs <dir> --out <pack.hsh> \
                     [--report <file>] [--manifest <file.json>]";

struct Args {
    census: PathBuf,
    blobs: PathBuf,
    out: PathBuf,
    report: Option<PathBuf>,
    manifest: Option<PathBuf>,
}

impl Args {
    fn parse() -> Result<Self, String> {
        let mut census = None;
        let mut blobs = None;
        let mut out = None;
        let mut report = None;
        let mut manifest = None;
        let mut args = env::args_os().skip(1);
        while let Some(option) = args.next() {
            let slot = match option.to_str() {
                Some("--census") => &mut census,
                Some("--blobs") => &mut blobs,
                Some("--out") => &mut out,
                Some("--report") => &mut report,
                Some("--manifest") => &mut manifest,
                _ => return Err(format!("unknown option {option:?}")),
            };
            if slot.is_some() {
                return Err(format!("duplicate option {option:?}"));
            }
            let value = args
                .next()
                .filter(|arg| !arg.is_empty() && !arg.as_encoded_bytes().starts_with(b"--"))
                .ok_or_else(|| format!("missing path for {option:?}"))?;
            *slot = Some(PathBuf::from(value));
        }
        let census = census.ok_or("missing --census")?;
        let blobs = blobs.ok_or("missing --blobs")?;
        let out = out.ok_or("missing --out")?;
        let conflicts = |path: &PathBuf, other: &PathBuf| path == other;
        if out == census
            || report
                .as_ref()
                .is_some_and(|path| conflicts(path, &out) || conflicts(path, &census))
            || manifest.as_ref().is_some_and(|path| {
                conflicts(path, &out)
                    || conflicts(path, &census)
                    || report
                        .as_ref()
                        .is_some_and(|report| conflicts(path, report))
            })
        {
            return Err("the census, pack, report, and manifest paths must be distinct".to_owned());
        }
        Ok(Self {
            census,
            blobs,
            out,
            report,
            manifest,
        })
    }
}

fn canonical(path: &Path, label: &str) -> Result<PathBuf, Box<dyn Error>> {
    fs::canonicalize(path)
        .map_err(|error| format!("cannot resolve {label} {path:?}: {error}").into())
}

fn canonical_output(path: &Path, label: &str) -> Result<PathBuf, Box<dyn Error>> {
    if path.exists() {
        return canonical(path, label);
    }
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let parent = canonical(parent, &format!("{label} parent"))?;
    let name = path
        .file_name()
        .ok_or_else(|| format!("{label} path has no file name: {path:?}"))?;
    Ok(parent.join(name))
}

fn run(args: Args) -> Result<(), Box<dyn Error>> {
    let census_path = canonical(&args.census, "census")?;
    let blobs = canonical(&args.blobs, "blobs")?;
    let out = canonical_output(&args.out, "output")?;
    let report_path = args
        .report
        .as_deref()
        .map(|path| canonical_output(path, "report"))
        .transpose()?;
    let manifest_path = args
        .manifest
        .as_deref()
        .map(|path| canonical_output(path, "manifest"))
        .transpose()?;
    let outputs = [
        ("pack", Some(&out)),
        ("report", report_path.as_ref()),
        ("manifest", manifest_path.as_ref()),
    ];
    for (label, path) in outputs {
        let Some(path) = path else { continue };
        if path == &census_path {
            return Err(format!(
                "{label} {} resolves to the census {}",
                path.display(),
                census_path.display()
            )
            .into());
        }
        if path.starts_with(&blobs) {
            return Err(format!(
                "{label} {} resolves inside the blobs directory {}",
                path.display(),
                blobs.display()
            )
            .into());
        }
    }
    if (report_path.as_ref().is_some_and(|path| path == &out))
        || (manifest_path.as_ref().is_some_and(|path| path == &out))
        || (report_path
            .as_ref()
            .zip(manifest_path.as_ref())
            .is_some_and(|(a, b)| a == b))
    {
        return Err("the pack, report, and manifest paths must be distinct".into());
    }

    let text = fs::read_to_string(&census_path)
        .map_err(|error| format!("cannot read census {:?}: {error}", census_path))?;
    let census = Census::parse(&text)?;
    let built = build_pack(&census, &blobs, &out)?;
    if let Some(path) = manifest_path {
        write_manifest(&path, &built.manifest)?;
    }
    let report = built.render();
    if let Some(path) = report_path {
        fs::write(&path, report)
            .map_err(|error| format!("cannot write report {path:?}: {error}"))?;
    } else {
        io::stdout().lock().write_all(report.as_bytes())?;
    }
    Ok(())
}

fn write_manifest(path: &std::path::Path, manifest: &Manifest) -> Result<(), Box<dyn Error>> {
    let mut text = format!(
        "{{\n  \"version\": 1,\n  \"root_hash\": \"{}\",\n  \"entries\": [",
        hex(&manifest.root_hash)
    );
    for (index, entry) in manifest.pipelines.iter().enumerate() {
        if index > 0 {
            text.push(',');
        }
        write!(
            text,
            "\n    {{\"key\": \"{}\", \"stage\": \"{}\", \"length\": {}, \"hash\": \"{}\"}}",
            hex(&entry.key.hash),
            entry.key.stage.name(),
            entry.blob_len,
            hex(&entry.blob_hash)
        )?;
    }
    text.push_str("\n  ]\n}\n");
    fs::write(path, text).map_err(|error| format!("cannot write manifest {path:?}: {error}"))?;
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut out, "{byte:02x}").expect("writing to a String is infallible");
    }
    out
}

fn main() -> ExitCode {
    if env::args_os().skip(1).eq(["--help"]) {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let args = match Args::parse() {
        Ok(args) => args,
        Err(error) => {
            eprintln!("pack-build: {error}\n{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    match run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pack-build: {error}");
            ExitCode::FAILURE
        }
    }
}
