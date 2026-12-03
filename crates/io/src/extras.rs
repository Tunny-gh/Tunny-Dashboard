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
