use crate::state::app_state::{AppState, McdmResult};
use tdashboard_io::csv::{CsvField, CsvWriter};

pub(super) fn build_pareto_csv(app_state: &AppState) -> Option<String> {
    let study = app_state.current_study.as_ref()?;
    if study.pareto_indices().is_empty() {
        return None;
    }
    // Export every individual with its Pareto rank (rank 0 = Pareto front).
    // This matches the chart, which plots all trials and colors the front.
    // `StudyView::new` guarantees `pareto_rank` is row-aligned (length == row
    // count), so rank lookups never go out of bounds.
    let row_indices: Vec<usize> = (0..study.view.trial_ids.len()).collect();
    Some(crate::io::export::build_trial_csv_from_view(
        &study.view,
        &row_indices,
        &study.meta.param_names,
        &study.meta.objective_names,
        crate::io::export::TrialCsvColumns {
            pareto_rank: true,
            cluster_id: false,
        },
    ))
}

pub(super) fn build_mcdm_scatter_csv(result: &McdmResult, app_state: &AppState) -> Option<String> {
    let trial_ids = &app_state.current_study.as_ref()?.view.trial_ids;
    let scores = result.primary_scores();
    let ranked = result.ranked_indices();
    let mut w = CsvWriter::new();
    w.header(["trial_id", "rank", "primary_score"]);
    for (rank, &idx) in ranked.iter().enumerate() {
        let i = idx as usize;
        let trial_id = trial_ids.get(i).copied().unwrap_or(i as u32);
        let score = scores.get(i).copied().unwrap_or(f64::NAN);
        w.row([
            CsvField::UInt(trial_id as u64),
            CsvField::UInt((rank + 1) as u64),
            CsvField::Num(score),
        ]);
    }
    Some(w.finish())
}
