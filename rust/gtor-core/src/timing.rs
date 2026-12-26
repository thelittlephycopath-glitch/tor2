//! Pure timing instrumentation.

use std::time::Instant;

/// Aggregate stats over a set of nanosecond samples.
#[derive(Clone, Debug, PartialEq)]
pub struct TimingSample {
    pub count: u64,
    pub total_ns: u64,
    pub min_ns: u64,
    pub max_ns: u64,
    pub mean_ns: f64,
    pub p50_ns: u64,
    pub p95_ns: u64,
    pub p99_ns: u64,
}

impl TimingSample {
    /// Builds aggregate stats from raw nanosecond samples.
    /// Percentiles use nearest-rank: for p in {50, 95, 99}, rank = ceil(p/100 * count)
    /// (1-based), and the value is the rank-th smallest.
    pub fn new(samples: &[u64]) -> Self {
        if samples.is_empty() {
            return Self {
                count: 0,
                total_ns: 0,
                min_ns: 0,
                max_ns: 0,
                mean_ns: 0.0,
                p50_ns: 0,
                p95_ns: 0,
                p99_ns: 0,
            };
        }
        let count = samples.len() as u64;
        let total: u64 = samples.iter().sum();
        let min = samples.iter().copied().min().unwrap();
        let max = samples.iter().copied().max().unwrap();
        let mut sorted = samples.to_vec();
        sorted.sort_unstable();
        let percentile = |p: f64| -> u64 {
            let rank = (p / 100.0 * count as f64).ceil() as u64; // 1-based
            sorted[(rank - 1) as usize]
        };
        Self {
            count,
            total_ns: total,
            min_ns: min,
            max_ns: max,
            mean_ns: total as f64 / count as f64,
            p50_ns: percentile(50.0),
            p95_ns: percentile(95.0),
            p99_ns: percentile(99.0),
        }
    }
}

/// One named timing with its aggregate sample stats.
#[derive(Clone, Debug, PartialEq)]
pub struct TimingEntry {
    pub name: String,
    pub sample: TimingSample,
}

/// A recorded set of named timings.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct TimingReport {
    pub entries: Vec<TimingEntry>,
}

impl TimingReport {
    /// Returns the entry with the given name, if present.
    pub fn get(&self, name: &str) -> Option<&TimingEntry> {
        self.entries.iter().find(|e| e.name == name)
    }

    /// Returns true if no timings were recorded.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Number of recorded timings.
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

/// A recorder that accumulates named timings.
#[derive(Clone, Debug, Default)]
pub struct TimingRecorder {
    samples: Vec<(String, Vec<u64>)>,
}

impl TimingRecorder {
    /// Creates an empty recorder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records one nanosecond sample under the given name (deterministic,
    /// for tests).
    pub fn record(&mut self, name: impl Into<String>, ns: u64) {
        let name = name.into();
        if let Some((_, v)) = self.samples.iter_mut().find(|(n, _)| *n == name) {
            v.push(ns);
        } else {
            self.samples.push((name, vec![ns]));
        }
    }

    /// Measures the closure `f` once, records the elapsed nanoseconds
    /// under the given name, and returns the closure's result.
    pub fn measure<T>(&mut self, name: impl Into<String>, f: impl FnOnce() -> T) -> T {
        let name = name.into();
        let start = Instant::now();
        let result = f();
        let elapsed = start.elapsed();
        let ns = elapsed.as_nanos().min(u64::MAX as u128) as u64;
        self.record(name, ns);
        result
    }

    /// Returns the recorded report.
    pub fn report(&self) -> TimingReport {
        let mut entries = Vec::new();
        for (name, samples) in &self.samples {
            entries.push(TimingEntry {
                name: name.clone(),
                sample: TimingSample::new(samples),
            });
        }
        TimingReport { entries }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_samples_have_zero_stats() {
        let s = TimingSample::new(&[]);
        assert_eq!(s.count, 0);
        assert_eq!(s.total_ns, 0);
        assert_eq!(s.min_ns, 0);
        assert_eq!(s.max_ns, 0);
        assert_eq!(s.mean_ns, 0.0);
        assert_eq!(s.p50_ns, 0);
        assert_eq!(s.p95_ns, 0);
        assert_eq!(s.p99_ns, 0);
    }

    #[test]
    fn ten_samples_percentiles_and_aggregates() {
        let samples = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100];
        let s = TimingSample::new(&samples);
        assert_eq!(s.count, 10);
        assert_eq!(s.total_ns, 550);
        assert_eq!(s.min_ns, 10);
        assert_eq!(s.max_ns, 100);
        assert_eq!(s.mean_ns, 55.0);
        assert_eq!(s.p50_ns, 50);
        assert_eq!(s.p95_ns, 100);
        assert_eq!(s.p99_ns, 100);
    }

    #[test]
    fn four_samples_use_nearest_rank() {
        let samples = [1, 2, 3, 4];
        let s = TimingSample::new(&samples);
        assert_eq!(s.p50_ns, 2);
        assert_eq!(s.p95_ns, 4);
        assert_eq!(s.p99_ns, 4);
    }

    #[test]
    fn recorder_accumulates_samples_per_name() {
        let mut rec = TimingRecorder::new();
        rec.record("op", 1);
        rec.record("op", 2);
        rec.record("op", 3);
        let report = rec.report();
        let entry = report.get("op").expect("op entry");
        assert_eq!(entry.sample.count, 3);
        assert_eq!(entry.sample.total_ns, 6);
        assert_eq!(entry.sample.mean_ns, 2.0);
        assert_eq!(entry.sample.p50_ns, 2);
        assert_eq!(entry.sample.p95_ns, 3);
        assert_eq!(entry.sample.p99_ns, 3);
        assert!(report.get("other").is_none());
    }

    #[test]
    fn measure_returns_value_and_records_timing() {
        let mut rec = TimingRecorder::new();
        let value = rec.measure("op", || 7);
        assert_eq!(value, 7);
        let report = rec.report();
        let entry = report.get("op").expect("op entry");
        assert_eq!(entry.sample.count, 1);
    }
}
