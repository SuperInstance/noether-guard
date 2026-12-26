use crate::symmetry::Symmetry;

/// Most components a single law may have.
pub const MAX_COMPONENTS: usize = 4096;

/// A conservation law derived from a symmetry via Noether's theorem.
#[derive(Debug, Clone)]
pub struct ConservationLaw {
    pub symmetry: Symmetry,
    pub name: String,
    /// Reference for every component. NaN means "take it from the first tick".
    pub initial_value: f64,
    /// Per-component references; used instead of `initial_value` when not empty.
    pub components: Vec<f64>,
    pub tolerance: f64,
}

impl ConservationLaw {
    /// Create a new conservation law.
    pub fn new(symmetry: Symmetry, initial_value: f64, tolerance: f64) -> Self {
        Self {
            name: symmetry.conserved_quantity().to_string(),
            symmetry,
            initial_value,
            components: Vec::new(),
            tolerance,
        }
    }

    /// Check whether `value` is conserved within tolerance.
    pub fn is_conserved(&self, value: f64) -> bool {
        (value - self.initial_value).abs() <= self.tolerance
    }

    /// Compute the absolute drift from the initial value.
    pub fn drift(&self, value: f64) -> f64 {
        (value - self.initial_value).abs()
    }

    /// How fast `previous_value` had moved from `initial_value`, over `dt`.
    /// NaN when `dt` is not positive.
    pub fn drift_rate(&self, previous_value: f64, dt: f64) -> f64 {
        if dt > 0.0 {
            (self.initial_value - previous_value).abs() / dt
        } else {
            f64::NAN
        }
    }
}

/// Tracks a single conserved quantity over time.
#[derive(Debug, Clone)]
pub struct ConservedQuantity {
    pub name: String,
    pub values: Vec<(f64, f64)>,
    pub drift_rate: f64,
}

impl ConservedQuantity {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            values: Vec::new(),
            drift_rate: 0.0,
        }
    }

    /// Record a (time, value) pair.
    pub fn record(&mut self, time: f64, value: f64) {
        self.values.push((time, value));
        if self.values.len() >= 2 {
            let (t0, v0) = self.values[self.values.len() - 2];
            let (t1, v1) = self.values[self.values.len() - 1];
            let dt = t1 - t0;
            if dt > 0.0 {
                self.drift_rate = (v1 - v0) / dt;
            }
        }
    }

    /// Current drift rate.
    pub fn current_drift_rate(&self) -> f64 {
        self.drift_rate
    }

    /// Total accumulated drift from first recorded value.
    pub fn total_drift(&self) -> f64 {
        if self.values.len() < 2 {
            return 0.0;
        }
        let first = self.values.first().unwrap().1;
        let last = self.values.last().unwrap().1;
        (last - first).abs()
    }

    /// Number of recorded data points.
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Whether any data has been recorded.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}
