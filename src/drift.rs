use crate::renormalize::RenormalizationGroup;

/// Detects when and where conservation breaks.
#[derive(Debug, Clone)]
pub struct DriftDetector {
    pub law_index: usize,
    pub threshold: f64,
    drift_history: Vec<(f64, f64)>, // (time, drift)
}

impl DriftDetector {
    /// Create a new drift detector for law at `law_index`.
    pub fn new(law_index: usize, threshold: f64) -> Self {
        Self {
            law_index,
            threshold,
            drift_history: Vec::new(),
        }
    }

    /// Record a drift measurement at a given time.
    pub fn record_drift(&mut self, time: f64, drift: f64) {
        self.drift_history.push((time, drift));
    }

    /// Whether drift has exceeded threshold.
    pub fn is_drifting(&self) -> bool {
        self.drift_history
            .last()
            .is_some_and(|(_, d)| *d > self.threshold)
    }

    /// Maximum drift recorded.
    pub fn max_drift(&self) -> f64 {
        self.drift_history
            .iter()
            .map(|(_, d)| *d)
            .fold(0.0_f64, f64::max)
    }

    /// Time of first threshold violation.
    pub fn first_violation_time(&self) -> Option<f64> {
        self.drift_history
            .iter()
            .find(|(_, d)| *d > self.threshold)
            .map(|(t, _)| *t)
    }

    /// The time scale at which the drift turns steadily upward, computed from
    /// the whole history; `None` if it never exceeded the threshold or no such
    /// scale exists.
    pub fn breaking_scale(&self) -> Option<f64> {
        self.first_violation_time()?;
        RenormalizationGroup::new(&self.drift_history).find_breaking_scale()
    }

    /// Number of drift samples recorded.
    pub fn sample_count(&self) -> usize {
        self.drift_history.len()
    }
}
