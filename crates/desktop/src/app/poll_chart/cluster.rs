use crate::app::analysis_job;
use crate::state::app_state::AppState;
use crate::state::cluster::{ClusterCacheKey, ClusterComputeRequest, ClusterSpace, KSelectionMode};
use crate::state::messages::{cluster_ui_error, AppMessage, ClusterChartSource, DeliverySlot};
use std::sync::mpsc;
use tdashboard_analysis::clustering::cluster_trials;
use tdashboard_analysis::preparation::{FeatureSpace, Preparation};

pub(super) fn dispatch_cluster(
    app_state: &AppState,
    req: ClusterComputeRequest,
    source: ClusterChartSource,
    tx: &mpsc::SyncSender<AppMessage>,
) {
    let key = ClusterCacheKey::from_request(&req);
    let space = match key.target_space {
        ClusterSpace::Variable => FeatureSpace::Parameters,
        ClusterSpace::Objective => FeatureSpace::Objectives,
        ClusterSpace::Combined => FeatureSpace::Both,
    };
    let manual_k = (key.k_mode == KSelectionMode::Manual).then_some(key.k);
    analysis_job::spawn(
        app_state,
        tx.clone(),
        DeliverySlot::Cluster(source),
        (
            format!("{:?}", key.target_space),
            format!("{:?}", key.k_mode),
            key.k,
            format!("{:?}", key.init_strategy),
            key.elbow_max_k,
        ),
        Preparation::Cluster { space, manual_k },
        move |p| match cluster_trials(
            p.data().features(),
            manual_k,
            key.elbow_max_k,
            key.init_strategy.into(),
        ) {
            Ok(result) => AppMessage::ClusteringDone {
                source,
                key,
                result,
            },
            Err(detail) => AppMessage::ClusterFailed {
                source,
                err: cluster_ui_error(
                    "Cluster result is inconsistent. Please run again.",
                    Some(detail),
                    true,
                ),
            },
        },
    );
}
