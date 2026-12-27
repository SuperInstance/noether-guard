use crate::conservation::{ConservationLaw, MAX_COMPONENTS};
use crate::drift::DriftDetector;
use crate::error::{Error, Result};
use crate::report::Report;
use crate::symmetry::Symmetry;

/// Snapshot of all conserved quantities at a point in time.
#[derive(Debug, Clone)]
pub struct MonitorSnapshot {
    pub time: f64,
    pub values: Vec<f64>,
    pub violations: Vec<usize>,
}

/// Monitors multiple conservation laws simultaneously.
#[derive(Debug, Clone)]
pub struct ConservationMonitor {
    pub laws: Vec<ConservationLaw>,
    pub history: Vec<MonitorSnapshot>,
    pub drift_detectors: Vec<DriftDetector>,
    /// References taken from the first finite values seen, one list per law.
    captured: Vec<Vec<f64>>,
}

impl ConservationMonitor {
    /// Create an empty monitor.
    pub fn new() -> Self {
        Self {
            laws: Vec::new(),
            history: Vec::new(),
            drift_detectors: Vec::new(),
            captured: Vec::new(),
        }
    }

    /// Pre-built Newtonian monitor: energy + momentum (3) + angular momentum (3) = 7 values.
    pub fn newtonian(tolerance: f64) -> Self {
        let mut m = Self::new();
        m.laws.push(ConservationLaw::new(
            Symmetry::TimeTranslation,
            f64::NAN,
            tolerance,
        ));
        m.laws.push(ConservationLaw::new(
            Symmetry::SpatialTranslation,
            f64::NAN,
            tolerance,
        ));
        m.laws.push(ConservationLaw::new(
            Symmetry::Rotation,
            f64::NAN,
            tolerance,
        ));
        m.drift_detectors = m
            .laws
            .iter()
            .enumerate()
            .map(|(i, law)| DriftDetector::new(i, law.tolerance * 10.0))
            .collect();
        m
    }

    /// Pre-built Hamiltonian monitor: energy only.
    pub fn hamiltonian(tolerance: f64) -> Self {
        let mut m = Self::new();
        m.laws.push(ConservationLaw::new(
            Symmetry::TimeTranslation,
            f64::NAN,
            tolerance,
        ));
        m.drift_detectors = m
            .laws
            .iter()
            .enumerate()
            .map(|(i, law)| DriftDetector::new(i, law.tolerance * 10.0))
            .collect();
        m
    }

    /// Custom monitor with user-supplied laws.
    pub fn custom(laws: Vec<ConservationLaw>) -> Self {
        let drift_detectors = laws
            .iter()
            .enumerate()
            .map(|(i, law)| DriftDetector::new(i, law.tolerance * 10.0))
            .collect();
        Self {
            laws,
            history: Vec::new(),
            drift_detectors,
            captured: Vec::new(),
        }
    }

    pub fn expected_value_count(&self) -> usize {
        self.laws
            .iter()
            .fold(0, |n, l| n.saturating_add(l.symmetry.component_count()))
    }

    /// Add a conservation law.
    pub fn add_law(&mut self, law: ConservationLaw) {
        let idx = self.laws.len();
        self.laws.push(law);
        self.drift_detectors.push(DriftDetector::new(
            idx,
            self.laws.last().unwrap().tolerance * 10.0,
        ));
    }

    /// Check one set of values, `component_count` of them for each law in order.
    ///
    /// A value that is not finite is a violation. Errors (nothing recorded):
    /// no laws, a bad time, tolerance or component count, the wrong number of
    /// values, or a law whose reference list does not match it.
    pub fn tick(&mut self, time: f64, values: &[f64]) -> Result<()> {
        if self.laws.is_empty() {
            return Err(Error::NoLaws);
        }
        if !time.is_finite() {
            return Err(Error::InvalidTime(time));
        }
        for law in &self.laws {
            let count = law.symmetry.component_count();
            if count == 0 || count > MAX_COMPONENTS {
                return Err(Error::InvalidComponentCount(count));
            }
            if !(law.tolerance.is_finite() && law.tolerance >= 0.0) {
                return Err(Error::InvalidTolerance(law.tolerance));
            }
            if !law.components.is_empty() && law.components.len() != count {
                return Err(Error::ValueCountMismatch {
                    expected: count,
                    got: law.components.len(),
                });
            }
        }
        let expected = self.expected_value_count();
        if values.len() != expected {
            return Err(Error::ValueCountMismatch {
                expected,
                got: values.len(),
            });
        }

        self.captured.resize(self.laws.len(), Vec::new());
        let mut violations = Vec::new();
        let mut offset = 0;
        for (i, law) in self.laws.iter().enumerate() {
            let count = law.symmetry.component_count();
            let now = &values[offset..offset + count];
            offset += count;
            let set = !law.components.is_empty() || !law.initial_value.is_nan();
            if !set && self.captured[i].len() != count && now.iter().all(|v| v.is_finite()) {
                self.captured[i] = now.to_vec();
            }
            let captured = &self.captured[i];
            let drift = now.iter().enumerate().fold(0.0_f64, |worst, (k, v)| {
                let reference = if !law.components.is_empty() {
                    law.components[k]
                } else if set {
                    law.initial_value
                } else {
                    captured.get(k).copied().unwrap_or(f64::NAN)
                };
                let d = (v - reference).abs();
                // `max` would drop a NaN.
                if d.is_nan() {
                    f64::INFINITY
                } else {
                    worst.max(d)
                }
            });
            if drift > law.tolerance {
                violations.push(i);
            }
            if let Some(detector) = self.drift_detectors.get_mut(i) {
                detector.record_drift(time, drift);
            }
        }

        self.history.push(MonitorSnapshot {
            time,
            values: values.to_vec(),
            violations,
        });
        Ok(())
    }

    /// Fraction of ticks without a violation; `None` before the first tick.
    pub fn health(&self) -> Option<f64> {
        if self.history.is_empty() {
            return None;
        }
        let clean = self
            .history
            .iter()
            .filter(|s| s.violations.is_empty())
            .count();
        Some(clean as f64 / self.history.len() as f64)
    }

    /// Total number of violations across all snapshots.
    pub fn total_violations(&self) -> usize {
        self.history.iter().map(|s| s.violations.len()).sum()
    }

    /// Generate a report of the monitoring session.
    pub fn report(&self) -> Report {
        let violated_law_indices: Vec<usize> = self
            .history
            .iter()
            .flat_map(|s| s.violations.iter().copied())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();

        let mut violations = Vec::new();
        for &idx in &violated_law_indices {
            if let Some(law) = self.laws.get(idx) {
                let times: Vec<f64> = self
                    .history
                    .iter()
                    .filter(|s| s.violations.contains(&idx))
                    .map(|s| s.time)
                    .collect();
                let breaking_scale = self
                    .drift_detectors
                    .get(idx)
                    .and_then(DriftDetector::breaking_scale);
                violations.push(crate::report::Violation {
                    law_name: law.name.clone(),
                    law_index: idx,
                    first_violation: times.first().copied(),
                    last_violation: times.last().copied(),
                    violation_count: times.len(),
                    breaking_scale,
                });
            }
        }

        Report {
            total_ticks: self.history.len(),
            health: self.health(),
            total_violations: self.total_violations(),
            violations,
        }
    }
}

impl Default for ConservationMonitor {
    fn default() -> Self {
        Self::new()
    }
}
