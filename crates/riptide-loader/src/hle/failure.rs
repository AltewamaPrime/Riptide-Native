//! `RIPTIDE_FAILURE_CENSUS=1`: aggregate HLE calls that return a failing
//! HRESULT by export + HRESULT + caller, with the first and last frame. The
//! steady-state question is which refused call repeats; successes are not
//! recorded.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::time::Duration;

pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("RIPTIDE_FAILURE_CENSUS").is_some())
}

#[derive(Clone)]
struct Record {
    export: String,
    hr: i32,
    caller: usize,
    count: u64,
    first_frame: u64,
    last_frame: u64,
}

type FailureKey = (String, i32, usize);
type FailureMap = HashMap<FailureKey, Record>;

fn records() -> &'static Mutex<FailureMap> {
    static RECORDS: OnceLock<Mutex<FailureMap>> = OnceLock::new();
    RECORDS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The top `n` records: count descending, then export and HRESULT so equal
/// counts are deterministic.
fn ranked(mut entries: Vec<Record>, n: usize) -> Vec<Record> {
    entries.sort_by(|left, right| {
        right
            .count
            .cmp(&left.count)
            .then(left.export.cmp(&right.export))
            .then(left.hr.cmp(&right.hr))
            .then(left.caller.cmp(&right.caller))
    });
    entries.truncate(n);
    entries
}

/// Count one failing call. `hr >= 0` is a success and is ignored.
pub(crate) fn note(export: &str, hr: i32, caller: usize) {
    if !enabled() || hr >= 0 {
        return;
    }
    ensure_timer();
    let frame = super::d3d12_xs::frame_count();
    let mut map = records().lock().unwrap_or_else(|error| error.into_inner());
    if let Some(record) = map.get_mut(&(export.to_owned(), hr, caller)) {
        record.count += 1;
        record.last_frame = frame;
        return;
    }
    map.insert(
        (export.to_owned(), hr, caller),
        Record {
            export: export.to_owned(),
            hr,
            caller,
            count: 1,
            first_frame: frame,
            last_frame: frame,
        },
    );
}

fn caller_text(caller: usize) -> String {
    let described = crate::boot::describe(caller);
    if described.starts_with("0x") {
        format!("{caller:#x}")
    } else {
        described
    }
}

pub(crate) fn log_top(tag: &str) {
    if !enabled() {
        return;
    }
    let map = records().lock().unwrap_or_else(|error| error.into_inner());
    let total: u64 = map.values().map(|record| record.count).sum();
    eprintln!(
        "FAILURE-CENSUS tag={tag} distinct={} total={total}",
        map.len()
    );
    let entries: Vec<Record> = map.values().cloned().collect();
    drop(map);
    for record in ranked(entries, 20) {
        eprintln!(
            "FAILURE-CENSUS-RANK tag={tag} count={} export={} hr={:#010x} caller={} first_frame={} last_frame={}",
            record.count,
            record.export,
            record.hr as u32,
            caller_text(record.caller),
            record.first_frame,
            record.last_frame
        );
    }
}

fn frame_marker(frame: u64) {
    if enabled() && matches!(frame, 100 | 500 | 900) {
        log_top(&format!("frame={frame}"));
    }
}

fn ensure_timer() {
    static STARTED: OnceLock<()> = OnceLock::new();
    STARTED.get_or_init(|| {
        let _ = std::thread::Builder::new()
            .name("failure-census".to_owned())
            .spawn(|| {
                std::thread::sleep(Duration::from_secs(280));
                log_top("t=280s");
            });
    });
}

/// Called at each frame marker; logs the census at frames 100/500/900.
pub(crate) fn tick(frame: u64) {
    frame_marker(frame);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(export: &str, hr: i32, count: u64) -> Record {
        Record {
            export: export.to_owned(),
            hr,
            caller: 0x1000,
            count,
            first_frame: 1,
            last_frame: 2,
        }
    }

    #[test]
    fn the_rank_orders_by_count_then_export_and_truncates() {
        let entries = vec![
            record("B", -1, 2),
            record("A", -1, 2),
            record("C", -1, 9),
            record("D", -1, 1),
        ];
        let ranked = ranked(entries, 3);
        assert_eq!(ranked.len(), 3);
        assert_eq!(ranked[0].export, "C");
        assert_eq!(ranked[1].export, "A");
        assert_eq!(ranked[2].export, "B");
    }
}
