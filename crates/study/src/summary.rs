use crate::Direction;

/// A read-only summary from a storage scan or an acquired projection.
/// Scans may omit names and counts until trials have been loaded. The Study
/// snapshot remains the authority for objective identity and trial membership.
#[derive(Debug, Clone, PartialEq)]
pub struct StudySummary {
    pub study_id: u32,
    pub name: String,
    pub directions: Vec<Direction>,
    pub completed_trials: u32,
    pub total_trials: u32,
    pub param_names: Vec<String>,
    pub objective_names: Vec<String>,
    pub user_attr_names: Vec<String>,
    pub has_constraints: bool,
    /// Declared range (low, high) per parameter (display units, numeric parameters only).
    pub param_bounds: std::collections::HashMap<String, (f64, f64)>,
}
