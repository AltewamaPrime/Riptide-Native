//! Frame-interval window behind the optional `RIPTIDE_FPS` report.
//!
//! The report is on only when `RIPTIDE_FPS` is set, and every value comes from
//! present-to-present intervals, so no GPU query is involved.

use std::collections::VecDeque;
use std::fmt;
use std::time::Instant;

/// Intervals kept for the report. At least 1000, so the p99.9 nearest rank is
/// not simply the window maximum.
pub(crate) const FPS_WINDOW_FRAMES: usize = 1000;

/// A rolling window of present-to-present intervals in nanoseconds.
#[derive(Debug)]
pub(crate) struct IntervalWindow {
    capacity: usize,
    intervals_ns: VecDeque<u64>,
}

/// Nearest-rank statistics over one window, in milliseconds except for rates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FrameStats {
    pub(crate) count: usize,
    pub(crate) p50_ms: f64,
    pub(crate) p99_ms: f64,
    /// Frame rate of the p99 interval.
    pub(crate) low1_fps: f64,
    /// Frame rate of the p99.9 interval.
    pub(crate) low01_fps: f64,
    /// Frame rate of the slowest interval in the window.
    pub(crate) min_fps: f64,
}

/// One `FPS frame=...` line: the running average and the window statistics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FrameReport {
    pub(crate) frame: u64,
    pub(crate) avg_fps: f64,
    pub(crate) stats: FrameStats,
}

impl fmt::Display for FrameReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let stats = &self.stats;
        write!(
            f,
            "FPS frame={} avg={:.2} p50_ms={:.2} p99_ms={:.2} low1={:.2} low01={:.2} \
             min_fps={:.2} window={}",
            self.frame,
            self.avg_fps,
            stats.p50_ms,
            stats.p99_ms,
            stats.low1_fps,
            stats.low01_fps,
            stats.min_fps,
            stats.count,
        )
    }
}

impl IntervalWindow {
    pub(crate) fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "the window needs at least one interval");
        Self {
            capacity,
            intervals_ns: VecDeque::with_capacity(capacity),
        }
    }

    /// Records one interval, dropping the oldest once the window is full.
    pub(crate) fn push(&mut self, interval_ns: u64) {
        if self.intervals_ns.len() == self.capacity {
            self.intervals_ns.pop_front();
        }
        self.intervals_ns.push_back(interval_ns);
    }

    /// Returns `None` until one interval exists. Percentiles use the
    /// nearest-rank rule over the window sorted shortest first.
    pub(crate) fn stats(&self) -> Option<FrameStats> {
        if self.intervals_ns.is_empty() {
            return None;
        }
        let mut sorted: Vec<u64> = self.intervals_ns.iter().copied().collect();
        sorted.sort_unstable();
        let count = sorted.len();
        let p50_ns = nearest_rank_ns(&sorted, 50, 100);
        let p99_ns = nearest_rank_ns(&sorted, 99, 100);
        let p999_ns = nearest_rank_ns(&sorted, 999, 1000);
        Some(FrameStats {
            count,
            p50_ms: p50_ns as f64 / 1_000_000.0,
            p99_ms: p99_ns as f64 / 1_000_000.0,
            low1_fps: fps_from_ns(p99_ns),
            low01_fps: fps_from_ns(p999_ns),
            min_fps: fps_from_ns(sorted[count - 1]),
        })
    }
}

/// One-based rank `ceil(numerator * n / denominator)` of the sorted window.
fn nearest_rank_ns(sorted: &[u64], numerator: u64, denominator: u64) -> u64 {
    let rank = (numerator * sorted.len() as u64).div_ceil(denominator);
    sorted[rank as usize - 1]
}

/// Frame rate of one interval. A zero-length interval clamps to 1 ns so the
/// report never prints an infinity.
fn fps_from_ns(interval_ns: u64) -> f64 {
    1_000_000_000.0 / interval_ns.max(1) as f64
}

/// Present-to-present intervals plus the previous present's instant.
#[derive(Debug)]
pub(crate) struct FpsWindow {
    last: Option<Instant>,
    intervals: IntervalWindow,
}

impl FpsWindow {
    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            last: None,
            intervals: IntervalWindow::new(capacity),
        }
    }

    /// Records a present. The first present only supplies the origin; every
    /// later one adds the interval since the previous present.
    pub(crate) fn record(&mut self, now: Instant) {
        if let Some(last) = self.last {
            let interval_ns = now.saturating_duration_since(last).as_nanos();
            self.intervals
                .push(u64::try_from(interval_ns).unwrap_or(u64::MAX));
        }
        self.last = Some(now);
    }

    pub(crate) fn stats(&self) -> Option<FrameStats> {
        self.intervals.stats()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn nearest_rank_percents_read_the_sorted_intervals() {
        let mut window = IntervalWindow::new(100);
        for ms in 1..=100 {
            window.push(ms * 1_000_000);
        }

        let stats = window.stats().expect("100 intervals");

        assert_eq!(stats.count, 100);
        assert_eq!(stats.p50_ms, 50.0);
        assert_eq!(stats.p99_ms, 99.0);
        assert_eq!(stats.low1_fps, 1_000_000_000.0 / 99_000_000.0);
        // Rank ceil(0.999 * 100) is the 100 ms maximum at this size.
        assert_eq!(stats.low01_fps, 10.0);
        assert_eq!(stats.min_fps, 10.0);
    }

    #[test]
    fn one_percent_low_is_the_p99_interval_in_fps() {
        let mut window = IntervalWindow::new(100);
        for _ in 0..99 {
            window.push(10_000_000);
        }
        window.push(50_000_000);

        let stats = window.stats().expect("100 intervals");

        assert_eq!(stats.p99_ms, 10.0);
        assert_eq!(stats.low1_fps, 100.0);
        assert_eq!(stats.low01_fps, 20.0);
        assert_eq!(stats.min_fps, 20.0);
    }

    #[test]
    fn point_one_percent_low_needs_a_thousand_samples_to_differ_from_min_fps() {
        let mut window = IntervalWindow::new(1000);
        for _ in 0..999 {
            window.push(10_000_000);
        }
        window.push(50_000_000);

        let stats = window.stats().expect("1000 intervals");

        assert_eq!(stats.low1_fps, 100.0);
        assert_eq!(stats.low01_fps, 100.0);
        assert_eq!(stats.min_fps, 20.0);
    }

    #[test]
    fn window_keeps_only_the_newest_intervals() {
        let mut window = IntervalWindow::new(3);
        for ns in [4_000_000, 1_000_000, 3_000_000, 2_000_000] {
            window.push(ns);
        }

        let stats = window.stats().expect("three intervals");

        assert_eq!(stats.count, 3);
        assert_eq!(stats.p50_ms, 2.0);
        assert_eq!(stats.min_fps, 1_000_000_000.0 / 3_000_000.0);
    }

    #[test]
    fn empty_window_has_no_stats() {
        let window = IntervalWindow::new(4);

        assert_eq!(window.stats(), None);
    }

    #[test]
    fn record_needs_two_presents_before_stats() {
        let start = Instant::now();
        let mut window = FpsWindow::new(4);

        window.record(start);
        assert_eq!(window.stats(), None);

        window.record(start + Duration::from_millis(16));
        let stats = window.stats().expect("one interval");

        assert_eq!(stats.count, 1);
        assert_eq!(stats.p99_ms, 16.0);
        assert_eq!(stats.min_fps, 62.5);
    }

    #[test]
    fn report_line_carries_frame_average_percentiles_and_window() {
        let report = FrameReport {
            frame: 600,
            avg_fps: 59.94,
            stats: FrameStats {
                count: 600,
                p50_ms: 16.67,
                p99_ms: 25.0,
                low1_fps: 40.0,
                low01_fps: 20.0,
                min_fps: 12.5,
            },
        };

        assert_eq!(
            report.to_string(),
            "FPS frame=600 avg=59.94 p50_ms=16.67 p99_ms=25.00 low1=40.00 low01=20.00 \
             min_fps=12.50 window=600"
        );
    }
}
