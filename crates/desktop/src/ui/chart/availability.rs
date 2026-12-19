use crate::state::app_state::AppState;
use crate::state::layout_state::{ChartId, PanelItem};
use crate::state::types::StudyContext;
use tdashboard_analysis::extras::{StudyExtras, TrialState};
use tdashboard_analysis::surrogate_opt::MIN_TRIALS_FOR_SURROGATE_OPT;

/// Checks Study prerequisites without running analyses or depending on canvas filters.
pub(crate) fn unavailable_reason(
    ctx: &egui::Context,
    state: &AppState,
    item: &PanelItem,
) -> Option<&'static str> {
    let Some(study) = &state.current_study else {
        return Some("Open a study to use this widget.");
    };
    let PanelItem::Chart(chart) = item else {
        return None;
    };
    let objectives = study.meta.objective_names.len();
    let params = &study.meta.param_names;
    let trials = study.trial_count();
    let numeric_params = || {
        params
            .iter()
            .filter(|name| study.view.numeric_column(name).is_some())
            .count()
    };
    let numeric_columns = || numeric_params() + objectives;

    use ChartId::*;
    match chart {
        ConstraintHistory | BrokenConstraints => (!study.view.feasibility().has_constraints())
            .then_some("Requires recorded constraints."),
        IntermediateValues => {
            (!has_trial_metadata(ctx, study, "intermediate", StudyExtras::has_intermediate))
                .then_some("Requires recorded intermediate values.")
        }
        Timeline => (!has_trial_metadata(ctx, study, "timeline", |extras| {
            extras.trials.iter().any(|trial| {
                trial.datetime_start.is_some()
                    && (trial.datetime_complete.is_some() || trial.state == TrialState::Running)
            })
        }))
        .then_some("Requires recorded trial times."),
        ArtifactGallery | ArtifactAnimation if state.artifact_map.is_empty() => {
            Some("Requires loaded artifacts.")
        }
        ArtifactAnimation
            if !state
                .artifact_map
                .values()
                .flatten()
                .any(crate::ui::widgets::artifact_animation::png_jpeg) =>
        {
            Some("Requires PNG or JPEG artifacts.")
        }
        ArtifactGallery | ArtifactAnimation => None,
        ParetoScatter3D | ClusterScatter3D | McdmScatterChart3D | RepresentativeSelection3D
            if objectives < 3 =>
        {
            Some("Requires at least 3 objectives.")
        }
        ParetoScatter2D | ConvergenceIndicators if objectives < 2 => {
            Some("Requires at least 2 objectives.")
        }
        ClusterScatter | ClusterScatter3D
            if trials < 2 || (study.view.front.is_some() && study.pareto_indices().len() < 2) =>
        {
            Some("Requires at least 2 Pareto-front trials.")
        }
        OptimizationHistory
        | EdfPlot
        | ImportanceChart
        | SensitivityHeatmap
        | SliceChart
        | PdpChart
        | PdpChart2D
        | ResponseSurface3D
        | SurrogateCompare
        | SurrogateOpt
        | Robustness
        | RepresentativeSelection2D
        | McdmScatterChart
        | RankPlot2D
        | RankPlot3D
            if objectives == 0 =>
        {
            Some("Requires at least 1 objective.")
        }
        RankPlot3D if numeric_params() < 3 => Some("Requires at least 3 numeric parameters."),
        RankPlot2D | PdpChart2D | ResponseSurface3D if numeric_params() < 2 => {
            Some("Requires at least 2 numeric parameters.")
        }
        ImportanceChart | SensitivityHeatmap | SliceChart | PdpChart | SurrogateCompare
        | SurrogateOpt | Robustness
            if numeric_params() == 0 =>
        {
            Some("Requires at least 1 numeric parameter.")
        }
        ParallelCoordinates if params.len() + objectives < 2 => {
            Some("Requires at least 2 parameters or objectives in total.")
        }
        RadarComparison if numeric_columns() < 3 => {
            Some("Requires at least 3 numeric parameters or objectives in total.")
        }
        PcaBiplot | ObservedContour if numeric_columns() < 2 => {
            Some("Requires at least 2 numeric parameters or objectives in total.")
        }
        ScatterMatrix | CorrelationMatrix | Histogram | BoxPlot | ViolinPlot | Dendrogram
        | SomMap
            if numeric_columns() == 0 =>
        {
            Some("Requires a numeric parameter or objective.")
        }
        SurrogateOpt | SurrogateCompare | ResponseSurface3D | Robustness
            if trials < MIN_TRIALS_FOR_SURROGATE_OPT =>
        {
            Some("Requires more completed trials to fit a surrogate.")
        }
        PcaBiplot | Dendrogram | ViolinPlot if trials < 2 => {
            Some("Requires at least 2 completed trials.")
        }
        SomMap | ObservedContour if trials < 3 => Some("Requires at least 3 completed trials."),
        _ if trials == 0 => Some("Requires completed trials."),
        _ => None,
    }
}

fn has_trial_metadata(
    ctx: &egui::Context,
    study: &StudyContext,
    field: &str,
    check: impl FnOnce(&StudyExtras) -> bool,
) -> bool {
    let Some(extras) = study.view.extras() else {
        return false;
    };
    let Some(stamp) = study.view.df.provenance() else {
        return check(extras);
    };
    // This can scan the full trial history, so reuse the answer within a Study revision.
    let id = egui::Id::new(("widget_availability", field));
    if let Some((cached_stamp, available)) =
        ctx.data(|data| data.get_temp::<(tdashboard_study::AcquiredStamp, bool)>(id))
    {
        if cached_stamp == stamp {
            return available;
        }
    }
    let available = check(extras);
    ctx.data_mut(|data| data.insert_temp(id, (stamp, available)));
    available
}
