//! Bounded per-name call census for the late-window question.
//!
//! `RIPTIDE_CENSUS=1` (off by default): counts calls per name, snapshots the
//! counts at t=60/70/110/120 s, and logs the first call at least 500 ms after
//! the last content read (DStorage enqueue or plain `ReadFile`).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("RIPTIDE_CENSUS").is_some())
}

fn start() -> Instant {
    static START: OnceLock<Instant> = OnceLock::new();
    *START.get_or_init(Instant::now)
}

fn now_ms() -> u64 {
    start().elapsed().as_millis() as u64
}

#[derive(Clone, Copy, Default)]
struct Stat {
    count: u64,
    first_frame: u64,
    last_frame: u64,
}

impl Stat {
    fn record(&mut self, frame: u64) {
        if self.count == 0 {
            self.first_frame = frame;
        }
        self.count += 1;
        self.last_frame = frame;
    }
}

fn counts() -> &'static Mutex<HashMap<&'static str, Stat>> {
    static COUNTS: OnceLock<Mutex<HashMap<&'static str, Stat>>> = OnceLock::new();
    COUNTS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The target frames for a poll-like value sample.
const SAMPLE_TARGETS: [u64; 4] = [100, 300, 600, 900];

fn samples() -> &'static Mutex<HashMap<&'static str, usize>> {
    static SAMPLES: OnceLock<Mutex<HashMap<&'static str, usize>>> = OnceLock::new();
    SAMPLES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The next target this call satisfies, if any; advances the per-name cursor.
fn next_sample(next: &mut usize, frame: u64) -> Option<(usize, u64)> {
    if *next >= SAMPLE_TARGETS.len() || frame < SAMPLE_TARGETS[*next] {
        return None;
    }
    let index = *next;
    *next += 1;
    Some((index, frame))
}

static LAST_READ_MS: AtomicU64 = AtomicU64::new(0);
static POST_LOGGED: AtomicBool = AtomicBool::new(false);

fn snapshot(t: u64) {
    let counters = counts().lock().unwrap_or_else(|error| error.into_inner());
    let mut entries: Vec<(&'static str, Stat)> =
        counters.iter().map(|(name, stat)| (*name, *stat)).collect();
    entries.sort_by_key(|(name, _)| *name);
    drop(counters);
    let text: Vec<String> = entries
        .iter()
        .map(|(name, stat)| format!("{name}={}", stat.count))
        .collect();
    eprintln!("CENSUS t={t} {}", text.join(" "));
    for (name, stat) in &entries {
        let span = stat.last_frame.saturating_sub(stat.first_frame) + 1;
        let rate = stat.count as f64 / span as f64;
        eprintln!(
            "CENSUS-FRAME t={t} name={name} count={} first={} last={} rate={rate:.3}",
            stat.count, stat.first_frame, stat.last_frame
        );
    }
    super::d3d12_xs::pipe_census::tick(&format!("t={t}"));
}

fn tick() {
    static START: OnceLock<()> = OnceLock::new();
    START.get_or_init(|| {
        if !enabled() {
            return;
        }
        std::thread::spawn(|| {
            for target in [30u64, 60, 90, 118, 280] {
                loop {
                    if now_ms() >= target.saturating_mul(1000) {
                        snapshot(target);
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
            snapshot(now_ms() / 1000);
        });
    });
}

pub fn note(name: &'static str) {
    if !enabled() {
        return;
    }
    tick();
    let frame = super::d3d12_xs::frame_count();
    counts()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .entry(name)
        .or_default()
        .record(frame);
}

/// Sample a poll-like return value at frames 100/300/600/900, once per target.
pub fn sample(name: &'static str, value: u64) {
    if !enabled() {
        return;
    }
    let frame = super::d3d12_xs::frame_count();
    let mut cursors = samples().lock().unwrap_or_else(|error| error.into_inner());
    let next = cursors.entry(name).or_insert(0);
    while let Some((index, at)) = next_sample(next, frame) {
        eprintln!(
            "CENSUS-SAMPLE name={name} target={} frame={at} value={value:#x} ({value})",
            SAMPLE_TARGETS[index]
        );
    }
}

pub fn note_last_read() {
    if !enabled() {
        return;
    }
    tick();
    LAST_READ_MS.store(now_ms(), Ordering::Relaxed);
}

/// Log the first call at least 500 ms after the last content read, once.
pub fn first_after_read(name: &'static str, args: &str, ret: &str) {
    if !enabled() {
        return;
    }
    tick();
    let last = LAST_READ_MS.load(Ordering::Relaxed);
    if last == 0 {
        return;
    }
    let now = now_ms();
    if now >= last.saturating_add(500) && !POST_LOGGED.swap(true, Ordering::Relaxed) {
        eprintln!(
            "POST-READ first={name} args={args} ret={ret} after_ms={} last_read_ms={last}",
            now - last
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stat_records_count_and_frame_span() {
        let mut stat = Stat::default();
        stat.record(5);
        stat.record(6);
        stat.record(7);
        assert_eq!(stat.count, 3);
        assert_eq!(stat.first_frame, 5);
        assert_eq!(stat.last_frame, 7);
    }

    #[test]
    fn the_sampler_advances_through_the_target_frames_once() {
        let mut next = 0usize;
        assert_eq!(next_sample(&mut next, 99), None);
        assert_eq!(next_sample(&mut next, 100), Some((0, 100)));
        assert_eq!(next_sample(&mut next, 299), None);
        assert_eq!(next_sample(&mut next, 300), Some((1, 300)));
        assert_eq!(next_sample(&mut next, 600), Some((2, 600)));
        assert_eq!(next_sample(&mut next, 950), Some((3, 950)));
        assert_eq!(next_sample(&mut next, 1000), None);
    }
}
