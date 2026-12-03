//! Acquisition-only state, time and intermediate observations for all trials.
//! Decoders consume these when assembling authoritative domain updates; no
//! shared store or analysis projection is installed by I/O.

use tdashboard_study::TrialState;

/// Unknown state names are treated as Running.
pub(crate) fn parse_rdb_trial_state(value: &str) -> TrialState {
    match value {
        "COMPLETE" => TrialState::Complete,
        "PRUNED" => TrialState::Pruned,
        "FAIL" => TrialState::Fail,
        "WAITING" => TrialState::Waiting,
        _ => TrialState::Running,
    }
}

/// Auxiliary information for a single trial (state / datetimes / intermediate values).
#[derive(Debug, Clone)]
pub struct TrialExtra {
    /// Global trial_id across storages (order of op_code=4 occurrence).
    pub trial_id: u32,
    /// 0-based trial.number within the study (creation order).
    pub trial_number: u32,
    pub state: TrialState,
    /// Start datetime. Unix seconds (naive, no timezone conversion).
    pub datetime_start: Option<f64>,
    /// Complete datetime. Unix seconds (naive, no timezone conversion).
    pub datetime_complete: Option<f64>,
    /// Intermediate values `(step, value)`. Sorted by step ascending.
    pub intermediate_values: Vec<(u64, f64)>,
}

/// Auxiliary information for all trials (all states) within a study. Sorted by trial_id ascending.
#[derive(Debug, Clone, Default)]
pub struct StudyExtras {
    pub trials: Vec<TrialExtra>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trial_state_from_rdb_str_maps_known_and_unknown() {
        assert_eq!(parse_rdb_trial_state("RUNNING"), TrialState::Running);
        assert_eq!(parse_rdb_trial_state("COMPLETE"), TrialState::Complete);
        assert_eq!(parse_rdb_trial_state("PRUNED"), TrialState::Pruned);
        assert_eq!(parse_rdb_trial_state("FAIL"), TrialState::Fail);
        assert_eq!(parse_rdb_trial_state("WAITING"), TrialState::Waiting);
        assert_eq!(parse_rdb_trial_state("???"), TrialState::Running);
    }
}
