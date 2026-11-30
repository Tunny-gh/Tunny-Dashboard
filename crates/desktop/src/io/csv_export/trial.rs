use super::require_study;
use crate::state::app_state::AppState;
use crate::state::filter::{includes_trial, TrialFilter};

pub(super) fn build_trial_based_csv(
    app_state: &AppState,
    filter: TrialFilter<'_>,
) -> Option<String> {
    let study = require_study(app_state)?;
    let row_indices: Vec<_> = study
        .view
        .trial_ids
        .iter()
        .enumerate()
        .filter_map(|(row, &id)| includes_trial(filter, id).then_some(row))
        .collect();
    Some(crate::io::export::build_csv_string_from_view(
        &study.view,
        &row_indices,
        &study.meta.param_names,
        &study.meta.objective_names,
    ))
}

pub(super) fn build_all_trials_csv(
    app_state: &AppState,
    show_user_attrs: bool,
    expand_user_attr_lists: bool,
    filter: TrialFilter<'_>,
) -> Option<String> {
    let study = require_study(app_state)?;
    let row_indices: Vec<_> = study
        .view
        .trial_ids
        .iter()
        .enumerate()
        .filter_map(|(row, &id)| {
            (includes_trial(filter, id) || app_state.pinned_trials.contains(&id)).then_some(row)
        })
        .collect();
    Some(crate::io::export::build_trial_table_csv_from_view(
        &study.view,
        &row_indices,
        &study.meta.param_names,
        &study.meta.objective_names,
        show_user_attrs,
        expand_user_attr_lists,
    ))
}
