//! Command-line interface for comparing two raw RGBA8 frame files.
//!
//! # Exit codes
//! - `0` – frames match (or PSNR ≥ threshold)
//! - `1` – frames differ (and PSNR < threshold, or no threshold given)
//! - `2` – usage or I/O error

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::{fmt, fs};

use super::{Comparison, Image, compare, diff_image, write_png};

const USAGE: &str = "usage: frame_compare <a.raw> <b.raw> --width W --height H --pitch P \
                     [--pitch-b P2] [--threshold-db T] [--diff OUT.png] \
                     [--json OUT.json] [--id ID]";

/// Run the `frame_compare` CLI with the supplied arguments, writing the
/// one-line summary to `out` and any error message to `err`.
///
/// Returns `0` on a match (or PSNR ≥ threshold), `1` on a difference, and
/// `2` on a usage or I/O error.  The output format is identical to what the
/// `frame_compare` example binary produces.
pub fn run_cli<I>(args: I, out: &mut impl Write, err: &mut impl Write) -> i32
where
    I: IntoIterator<Item = OsString>,
{
    match run_inner(args, out) {
        Ok(code) => code,
        Err(e) => {
            let _ = writeln!(err, "{e}");
            2
        }
    }
}

// ── internals ────────────────────────────────────────────────────────────────

#[derive(Debug)]
struct CliError(String);

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CliError {}

impl From<&str> for CliError {
    fn from(s: &str) -> Self {
        CliError(s.to_owned())
    }
}

impl From<String> for CliError {
    fn from(s: String) -> Self {
        CliError(s)
    }
}

fn run_inner<I>(args: I, out: &mut impl Write) -> Result<i32, CliError>
where
    I: IntoIterator<Item = OsString>,
{
    let mut iter = args.into_iter();
    let a = PathBuf::from(iter.next().ok_or(USAGE)?);
    let b = PathBuf::from(iter.next().ok_or(USAGE)?);
    let (mut width, mut height, mut pitch, mut pitch_b) = (None, None, None, None);
    let mut threshold_db: Option<f64> = None;
    let mut diff_path: Option<PathBuf> = None;
    let mut json_path: Option<PathBuf> = None;
    let mut id: Option<String> = None;
    while let Some(flag) = iter.next() {
        let value = iter.next().ok_or(USAGE)?;
        if flag == "--diff" && diff_path.is_none() {
            diff_path = Some(PathBuf::from(value));
            continue;
        }
        if flag == "--json" && json_path.is_none() {
            json_path = Some(PathBuf::from(value));
            continue;
        }
        if flag == "--id" && id.is_none() {
            id = Some(value.to_str().ok_or(USAGE)?.to_owned());
            continue;
        }
        let value = value.to_str().ok_or(USAGE)?;
        match flag.to_str() {
            Some("--width") if width.is_none() => width = Some(value.parse().map_err(|_| USAGE)?),
            Some("--height") if height.is_none() => {
                height = Some(value.parse().map_err(|_| USAGE)?)
            }
            Some("--pitch") if pitch.is_none() => pitch = Some(value.parse().map_err(|_| USAGE)?),
            Some("--pitch-b") if pitch_b.is_none() => {
                pitch_b = Some(value.parse().map_err(|_| USAGE)?);
            }
            Some("--threshold-db") if threshold_db.is_none() => {
                let threshold: f64 = value.parse().map_err(|_| USAGE)?;
                if !threshold.is_finite() {
                    return Err(USAGE.into());
                }
                threshold_db = Some(threshold);
            }
            _ => return Err(USAGE.into()),
        }
    }
    let (width, height, pitch) = (
        width.ok_or(USAGE)?,
        height.ok_or(USAGE)?,
        pitch.ok_or(USAGE)?,
    );
    let data_a = read_file(&a)?;
    let data_b = read_file(&b)?;
    let image = |data, pitch| Image {
        width,
        height,
        pitch,
        data,
    };
    let result = compare(
        image(&data_a, pitch),
        image(&data_b, pitch_b.unwrap_or(pitch)),
    )
    .map_err(|e| e.to_string())?;
    let bbox = match result.diff_bbox {
        Some((x0, y0, x1, y1)) => format!("{x0},{y0},{x1},{y1}"),
        None => "none".to_owned(),
    };
    writeln!(
        out,
        "exact={} hash_a={} hash_b={} psnr_db={:.6} differing_pixels={} diff_bbox={bbox}",
        result.exact, result.hash_a, result.hash_b, result.psnr_db, result.differing_pixels,
    )
    .map_err(|e| e.to_string())?;
    let code = if result.exact || threshold_db.is_some_and(|t| result.psnr_db >= t) {
        0
    } else {
        1
    };
    if let Some(path) = json_path {
        write_json(
            &path,
            width,
            height,
            &result,
            threshold_db,
            id.as_deref(),
            code == 0,
        )?;
    }
    if code == 1
        && let Some(path) = diff_path
    {
        let image = diff_image(
            image(&data_a, pitch),
            image(&data_b, pitch_b.unwrap_or(pitch)),
        )
        .map_err(|e| e.to_string())?;
        let file = fs::File::create(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        write_png(&image, file).map_err(|e| e.to_string())?;
    }
    Ok(code)
}

fn write_json(
    path: &Path,
    width: usize,
    height: usize,
    result: &Comparison,
    threshold_db: Option<f64>,
    id: Option<&str>,
    pass: bool,
) -> Result<(), CliError> {
    let bbox = match result.diff_bbox {
        Some((x0, y0, x1, y1)) => format!("[{x0},{y0},{x1},{y1}]"),
        None => "null".to_owned(),
    };
    let psnr = if result.psnr_db.is_finite() {
        format!("{:.6}", result.psnr_db)
    } else {
        "null".to_owned()
    };
    let threshold = threshold_db
        .map(|value| format!("{value:.6}"))
        .unwrap_or_else(|| "null".to_owned());
    let id_field = id
        .map(|value| format!("\"id\":{},", json_string(value)))
        .unwrap_or_default();
    let json = format!(
        "{{{id_field}\"width\":{width},\"height\":{height},\"exact\":{},\"psnr_db\":{psnr},\
         \"differing_pixels\":{},\"bbox\":{bbox},\"threshold_db\":{threshold},\"pass\":{pass}}}\n",
        result.exact, result.differing_pixels,
    );
    let file = fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut writer = std::io::BufWriter::new(file);
    writer
        .write_all(json.as_bytes())
        .map_err(|e| format!("{}: {e}", path.display()))?;
    writer
        .flush()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(())
}

fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch < ' ' => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn read_file(path: &Path) -> Result<Vec<u8>, CliError> {
    fs::read(path).map_err(|e| format!("{}: {e}", path.display()).into())
}
