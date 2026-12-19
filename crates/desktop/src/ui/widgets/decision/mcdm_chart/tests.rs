use super::controls::McdmTopN;
use super::*;
use crate::state::mcdm::{McdmCacheKey, McdmComputeRequest};
use crate::state::results::{McdmMethod, WeightMode};
use tdashboard_analysis::mcdm::normalize_weights;

#[test]
fn mcdm_top_n_values() {
    assert_eq!(McdmTopN::Top5.value(), 5);
    assert_eq!(McdmTopN::Top10.value(), 10);
    assert_eq!(McdmTopN::Top20.value(), 20);
}

#[test]
fn controls_run_preserves_negative_weights_for_error_propagation() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
    let mut controls = McdmControls {
        weights: vec![2.0, -1.0],
        ..Default::default()
    };
    let names = vec!["cost".to_string(), "performance".to_string()];
    let run = |controls: &mut McdmControls, input: egui::RawInput| {
        ctx.run_ui(input, |ui| {
            controls.show_controls(ui, &names, "negative_weights");
        })
    };
    let output = run(
        &mut controls,
        egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
    );
    let button = output
        .platform_output
        .accesskit_update
        .unwrap()
        .nodes
        .into_iter()
        .find(|(_, node)| {
            node.role() == egui::accesskit::Role::Button && node.label() == Some("Run")
        })
        .expect("Run button must be available")
        .0;
    let _ = run(
        &mut controls,
        egui::RawInput {
            screen_rect: Some(screen),
            events: vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    action: egui::accesskit::Action::Click,
                    target_tree: egui::accesskit::TreeId::ROOT,
                    target_node: button,
                    data: None,
                },
            )],
            ..Default::default()
        },
    );
    assert!(controls.computing);
    let request = controls
        .pending_compute
        .take()
        .expect("Run must queue a request");
    assert_eq!(request.weights, vec![2.0, -1.0]);
    assert!(McdmCacheKey::from_request(&request, controls.weight_mode).is_err());
}

#[test]
fn negative_weights_cannot_produce_a_cache_key() {
    for &method in McdmMethod::all() {
        for weights in [
            [2.0, -1.0],
            [-1.0, -1.0],
            [f64::NAN, -1.0],
            [f64::NAN, f64::NEG_INFINITY],
            [1.0, -1e-12],
        ] {
            let expected = normalize_weights(&weights).unwrap_err();
            let controls = McdmControls {
                method,
                weights: weights.to_vec(),
                ..Default::default()
            };
            assert_eq!(controls.cache_key().unwrap_err(), expected);
            let request = McdmComputeRequest {
                method,
                weights: weights.to_vec(),
                v: 0.5,
            };
            assert_eq!(
                McdmCacheKey::from_request(&request, WeightMode::Manual).unwrap_err(),
                expected
            );
        }
    }
}

#[test]
fn request_and_settings_cache_keys_use_the_same_normalization() {
    for &method in McdmMethod::all() {
        for weights in [
            [0.0, 0.0],
            [2.0, 6.0],
            [0.0, 2.0],
            [f64::NAN, 1.0],
            [f64::INFINITY, 1.0],
            [f64::MAX, f64::MAX],
        ] {
            let controls = McdmControls {
                method,
                weights: weights.to_vec(),
                ..Default::default()
            };
            let request = McdmComputeRequest {
                method,
                weights: weights.to_vec(),
                v: 0.5,
            };
            let normalized_request = McdmComputeRequest {
                method,
                weights: normalize_weights(&weights).unwrap(),
                v: 0.5,
            };
            assert_eq!(
                controls.cache_key().unwrap(),
                McdmCacheKey::from_request(&request, WeightMode::Manual).unwrap()
            );
            assert_eq!(
                controls.cache_key().unwrap(),
                McdmCacheKey::from_request(&normalized_request, WeightMode::Manual).unwrap()
            );
        }
    }
}

#[test]
fn mcdm_controls_default() {
    let c = McdmControls::default();
    assert_eq!(c.method, McdmMethod::Topsis);
    assert_eq!(c.weight_mode, WeightMode::Manual);
    assert!(!c.computing);
    assert!(c.pending_compute.is_none());
    assert!(!c.pending_entropy);
    assert!(c.entropy_result.is_none());
    assert_eq!(c.top_n, McdmTopN::Top10);
    assert!(c.weights.is_empty());
    assert!((c.v_param - 0.5).abs() < f64::EPSILON);
}
