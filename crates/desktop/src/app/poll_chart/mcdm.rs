use std::sync::mpsc;

use crate::state::app_state::AppState;
use crate::state::mcdm::McdmCacheKey;
use crate::state::messages::{AppMessage, McdmChartSource};
use crate::state::results::EntropyResult;
use crate::ui::widgets::mcdm_chart::McdmControls;
use tdashboard_analysis::mcdm::rank_trials;
use tdashboard_analysis::session::Condition;

pub(super) fn dispatch_mcdm(
    app_state: &AppState,
    controls: &mut McdmControls,
    source: McdmChartSource,
    tx: &mpsc::SyncSender<AppMessage>,
) {
    dispatch_mcdm_entropy(app_state, controls, source, tx);
    dispatch_mcdm_compute(app_state, controls, source, tx);
}

/// Launches the Entropy weight computation if needed (from each chart's controls).
fn dispatch_mcdm_entropy(
    app_state: &AppState,
    controls: &mut McdmControls,
    source: McdmChartSource,
    tx: &mpsc::SyncSender<AppMessage>,
) {
    if !controls.pending_entropy || controls.computing {
        return;
    }
    controls.computing = true;
    let tx = tx.clone();
    crate::app::analysis_job::spawn(
        app_state,
        tx,
        crate::state::messages::DeliverySlot::Entropy(source),
        Condition::Sequence(vec![]),
        tdashboard_analysis::preparation::Preparation::Entropy,
        move |prepared| match tdashboard_analysis::entropy::compute_entropy_weights(
            &prepared.data().objectives().values,
            prepared.data().objectives().rows.len(),
            prepared.data().objectives().names.len(),
        ) {
            Ok(r) => AppMessage::EntropyDone {
                source,
                result: EntropyResult {
                    weights: r.weights,
                    entropies: r.entropies,
                    diversities: r.diversities,
                    duration_ms: r.duration_ms,
                },
            },
            Err(e) => AppMessage::McdmFailed {
                source,
                message: format!("Entropy computation failed: {e}"),
            },
        },
    );
}

/// Launches the MCDM ranking computation if needed (from each chart's controls).
/// The result is returned with a config key and stored in `app_state.mcdm_cache`.
fn dispatch_mcdm_compute(
    app_state: &AppState,
    controls: &mut McdmControls,
    source: McdmChartSource,
    tx: &mpsc::SyncSender<AppMessage>,
) {
    if app_state.study_streaming {
        return;
    }
    let Some(req) = controls.pending_compute.take() else {
        return;
    };
    controls.computing = true;

    let key = match McdmCacheKey::from_request(&req, controls.weight_mode) {
        Ok(key) => key,
        Err(message) => {
            crate::app::analysis_job::reject_settings(
                app_state,
                tx.clone(),
                crate::state::messages::DeliverySlot::Mcdm(source),
                message,
            );
            return;
        }
    };
    let tx = tx.clone();
    crate::app::analysis_job::spawn(
        app_state,
        tx,
        crate::state::messages::DeliverySlot::Mcdm(source),
        Condition::from((
            format!("{:?}", key.method),
            format!("{:?}", key.weight_mode),
            key.weights_q.clone(),
            key.v_q,
        )),
        tdashboard_analysis::preparation::Preparation::Mcdm,
        move |prepared| match rank_trials(
            prepared.data().objectives(),
            req.method,
            &req.weights,
            req.v,
        ) {
            Ok(result) => AppMessage::McdmDone {
                source,
                key,
                result,
            },
            Err(message) => AppMessage::McdmFailed { source, message },
        },
    );
}
