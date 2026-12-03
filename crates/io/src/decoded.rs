//! Acquisition-only decoded observations, consumed when building domain updates.
//! No analysis implementation, installed state, table cache or GUI resource.
use std::collections::HashMap;
use tdashboard_study::*;

/// Format-decoded COMPLETE observations used during flat CSV acquisition.
#[derive(Default)]
pub struct TrialRow {
    /// Global trial_id across storages (in order of op_code=4 occurrence).
    pub trial_id: u32,
    /// 0-based trial.number within the study (Optuna's `trial.number`, creation order).
    pub trial_number: u32,
    /// Map from param name to display value (numeric).
    pub param_display: HashMap<String, f64>,
    /// Map from categorical param name to choice label string.
    pub param_category_label: HashMap<String, String>,
    /// objective value list (obj0, obj1, ...)
    pub objective_values: Vec<f64>,
    /// user_attr numeric type (REQ-012)
    pub user_attrs_numeric: HashMap<String, f64>,
    /// user_attr string type (REQ-012)
    pub user_attrs_string: HashMap<String, String>,
}
pub(crate) fn metadata(meta: &crate::journal::parser::StudyMeta) -> StudyMetadata {
    StudyMetadata {
        name: meta.name.clone(),
        objectives: meta
            .directions
            .iter()
            .enumerate()
            .map(|(i, d)| ObjectiveDescriptor {
                index: ObjectiveIndex(i as u32),
                name: meta.objective_names.get(i).cloned(),
                direction: *d,
            })
            .collect(),
        declared_bounds: meta
            .param_bounds
            .iter()
            .map(|(k, (l, h))| (k.clone(), (Number(*l), Number(*h))))
            .collect(),
        constrained: meta.has_constraints,
        ..Default::default()
    }
}
