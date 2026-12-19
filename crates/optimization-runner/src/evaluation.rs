//! Trial outputs shared by process and Grasshopper evaluations.
use tdashboard_study::Direction;

// Infinity breaks crowding-distance normalization. Even the largest capped
// constraint violation must remain preferable to a failed evaluation.
pub(crate) const FAIL_PENALTY: f64 = 1e15;
const CONSTRAINT_PENALTY_BASE: f64 = 1e12;
const MAX_COUNTED_VIOLATION: f64 = 1e14;

/// A per-trial attribute value recorded as an Optuna trial user attribute.
#[derive(Debug, Clone, PartialEq)]
pub enum AttrValue {
    Number(f64),
    Text(String),
}

/// Evaluator for the real objective function. `values` are real-unit parameter
/// values in the problem's variable order.
pub trait Evaluator: Sync {
    fn evaluate(&self, values: &[f64]) -> Result<Evaluation, String>;
}

/// Result of evaluating one trial.
#[derive(Debug, Clone, PartialEq)]
pub struct Evaluation {
    pub objectives: Vec<f64>,
    /// Constraint values (feasible when every value `<= 0`; empty = unconstrained).
    pub constraints: Vec<f64>,
    /// Per-trial attribute values, `None` for an empty output.
    pub attributes: Vec<Option<AttrValue>>,
}

impl Evaluation {
    pub(crate) fn validate(
        &self,
        objectives: usize,
        constraints: usize,
        attributes: usize,
    ) -> Result<(), String> {
        for (name, expected, actual) in [
            ("objective", objectives, self.objectives.len()),
            ("constraint", constraints, self.constraints.len()),
            ("attribute", attributes, self.attributes.len()),
        ] {
            if actual != expected {
                return Err(format!(
                    "{name} count mismatch (expected {expected}, got {actual})"
                ));
            }
        }
        if self.objectives.iter().any(|v| !v.is_finite()) {
            return Err("objective value is not finite".into());
        }
        if self.constraints.iter().any(|c| !c.is_finite()) {
            return Err("constraint value is not finite".into());
        }
        Ok(())
    }

    /// Only the minimizer sees penalties and sign changes. The Journal retains
    /// the measured objectives, including those of infeasible trials.
    pub(crate) fn fitness(&self, directions: &[Direction]) -> Vec<f64> {
        if let Some(penalized) = constrained_penalty_fitness(directions.len(), &self.constraints) {
            return penalized;
        }
        to_minimized(&self.objectives, directions)
    }
}

pub(crate) fn to_minimized(objectives: &[f64], directions: &[Direction]) -> Vec<f64> {
    objectives
        .iter()
        .zip(directions)
        .map(|(&value, direction)| match direction {
            Direction::Minimize => value,
            Direction::Maximize => -value,
        })
        .collect()
}

fn constrained_penalty_fitness(n_obj: usize, constraints: &[f64]) -> Option<Vec<f64>> {
    let violation: f64 = constraints.iter().map(|c| c.max(0.0)).sum();
    (violation > 0.0)
        .then(|| vec![CONSTRAINT_PENALTY_BASE + violation.min(MAX_COUNTED_VIOLATION); n_obj])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_directions_only_change_sampler_fitness() {
        let trial = Evaluation {
            objectives: vec![4.0, 3.0],
            constraints: vec![-1.0],
            attributes: vec![],
        };
        assert_eq!(
            trial.fitness(&[Direction::Maximize, Direction::Minimize]),
            [-4.0, 3.0]
        );
        assert_eq!(trial.objectives, [4.0, 3.0]);
    }

    #[test]
    fn constrained_penalty_fitness_orders_by_violation_below_failure() {
        // Feasible: no penalty
        assert_eq!(constrained_penalty_fitness(2, &[-1.0, 0.0]), None);
        assert_eq!(constrained_penalty_fitness(2, &[]), None);
        // Infeasible: identical penalized value on every objective,
        // ordered by total violation (constrained-domination emulation)
        let a = constrained_penalty_fitness(2, &[0.5, -1.0]).unwrap();
        let b = constrained_penalty_fitness(2, &[2.0, 1.0]).unwrap();
        assert_eq!(a.len(), 2);
        assert_eq!(a[0], a[1]);
        assert!(a[0] < b[0], "less violation must rank better");
        assert!(a[0] > 1e11, "penalty must dominate any real objective");

        let worst_infeasible = constrained_penalty_fitness(1, &[f64::MAX]).unwrap();
        assert!(b[0] <= worst_infeasible[0]);
        assert!(
            worst_infeasible[0] < FAIL_PENALTY,
            "infeasible fitness {} must stay below FAIL_PENALTY {}",
            worst_infeasible[0],
            FAIL_PENALTY
        );
        let mild_infeasible = constrained_penalty_fitness(1, &[1e-3]).unwrap();
        assert!(mild_infeasible[0] < FAIL_PENALTY);
    }
}
