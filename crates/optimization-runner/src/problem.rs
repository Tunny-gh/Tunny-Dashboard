/// An optimization variable (real-valued, with slider-style rounding).
#[derive(Debug, Clone, PartialEq)]
pub struct Variable {
    /// Journal parameter name.
    pub name: String,
    pub low: f64,
    pub high: f64,
    /// Starting value used to seed NSGA-II's initial individual (clamped into range).
    pub value: f64,
    /// Decimal digits for rounding (ignored when `is_integer`).
    pub digits: u32,
    /// Whether the value is rounded to an integer.
    pub is_integer: bool,
}

impl Variable {
    pub(crate) fn round(&self, raw: f64) -> f64 {
        if self.is_integer {
            raw.round()
        } else {
            let scale = 10f64.powi(self.digits.min(15) as i32);
            (raw * scale).round() / scale
        }
    }

    /// A continuous variable spanning `[low, high]` with `digits` decimals,
    /// seeded at the midpoint.
    pub fn float(name: impl Into<String>, low: f64, high: f64, digits: u32) -> Self {
        Self {
            name: name.into(),
            low,
            high,
            value: 0.5 * (low + high),
            digits,
            is_integer: false,
        }
    }

    /// An integer variable spanning `[low, high]`, seeded at the midpoint.
    pub fn integer(name: impl Into<String>, low: f64, high: f64) -> Self {
        Self {
            name: name.into(),
            low,
            high,
            value: ((low + high) * 0.5).round(),
            digits: 0,
            is_integer: true,
        }
    }
}

/// The optimization problem: variable ranges plus the names of objectives,
/// constraints, and per-trial attributes.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub variables: Vec<Variable>,
    pub objective_names: Vec<String>,
    /// Feasible when every constraint value is `<= 0` (empty = unconstrained).
    pub constraint_names: Vec<String>,
    pub attribute_names: Vec<String>,
}

impl Problem {
    /// Converts a normalized point `[0,1]^d` into real values, applying per-variable rounding.
    pub(crate) fn denormalize(&self, x_norm: &[f64]) -> Vec<f64> {
        self.variables
            .iter()
            .zip(x_norm)
            .map(|(var, x)| {
                let x = x.clamp(0.0, 1.0);
                var.round(var.low + x * (var.high - var.low))
            })
            .collect()
    }

    /// Maps the variables' starting values into normalized space (NSGA-II seed).
    pub(crate) fn normalize_current(&self) -> Vec<f64> {
        self.variables
            .iter()
            .map(|var| {
                if var.high > var.low {
                    ((var.value - var.low) / (var.high - var.low)).clamp(0.0, 1.0)
                } else {
                    0.0
                }
            })
            .collect()
    }
}
