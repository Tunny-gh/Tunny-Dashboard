use super::*;

#[test]
fn user_attribute_format_preserves_json_kind_and_missing() {
    use serde_json::json;

    assert_eq!(format_user_attribute(None), "—");
    assert_eq!(format_user_attribute(Some(&json!(null))), "null");
    assert_eq!(format_user_attribute(Some(&json!(true))), "true");
    assert_eq!(format_user_attribute(Some(&json!(1.23456))), "1.2346");
    assert_eq!(
        format_user_attribute(Some(&json!("{\"a\":1}"))),
        "{\"a\":1}"
    );
    assert_eq!(format_user_attribute(Some(&json!([1, false]))), "[1,false]");
    assert_eq!(
        format_user_attribute(Some(&json!({"b": 2, "a": 1}))),
        "{\"a\":1,\"b\":2}"
    );
}

#[test]
fn expanded_attribute_columns_follow_their_key_and_keep_scalar_rows() {
    use serde_json::json;
    use std::sync::Arc;
    use tdashboard_analysis::dataframe::{DataFrame, TrialRow};

    let row = |id, value: serde_json::Value| TrialRow {
        trial_id: id,
        trial_number: id,
        param_display: HashMap::new(),
        distribution_metadata: Default::default(),
        param_category_label: HashMap::new(),
        objective_values: vec![],
        user_attrs_numeric: HashMap::new(),
        user_attrs_string: HashMap::new(),
        user_attrs_json: HashMap::from([("items".to_string(), value.into())]),
        constraint_values: vec![],
    };
    let df = DataFrame::from_trials(
        &[row(0, json!([1, {"ok": true}])), row(1, json!("scalar"))],
        &[],
        &[],
        &[],
        &[],
        0,
    );
    let view = StudyView::new(Arc::new(df), vec![]);
    assert!(view.has_array_user_attributes());
    let collapsed = view.user_attribute_columns(false);
    assert_eq!(
        collapsed.iter().map(|col| col.label()).collect::<Vec<_>>(),
        ["items"]
    );
    let expanded = view.user_attribute_columns(true);
    assert_eq!(
        expanded.iter().map(|col| col.label()).collect::<Vec<_>>(),
        ["items", "items[0]", "items[1]"]
    );
    assert_eq!(expanded[0].value(&view.df, 1), Some(&json!("scalar")));
    assert_eq!(expanded[1].value(&view.df, 0), Some(&json!(1)));
    assert_eq!(expanded[2].value(&view.df, 0), Some(&json!({"ok": true})));
    assert_eq!(expanded[1].value(&view.df, 1), None);
}
use std::collections::HashMap;
use std::path::PathBuf;

// ── Default derivation for GhOptDialogState::new ──────────────────
fn make_gh_problem(n_objectives: usize) -> tdashboard_optimization_runner::gh::GhProblem {
    tdashboard_optimization_runner::gh::GhProblem {
        variables: vec![],
        objectives: (0..n_objectives)
            .map(|i| tdashboard_optimization_runner::gh::GhObjective {
                source_guid: format!("guid-{i}"),
                name: format!("f{i}"),
            })
            .collect(),
        constraints: vec![],
        attributes: vec![],
        tunny_component: "Tunny".to_string(),
        tunny_instance_guid: "tunny-guid".to_string(),
        warnings: vec![],
    }
}

/// The reopened dialog keeps its connection and sampler preferences and
/// derives its study name and journal path from the new definition.
#[test]
fn gh_compute_prefs_carry_over_when_opening_another_definition() {
    let path = PathBuf::from("/tmp/a/model.ghx");
    let mut first = GhOptDialogState::new(
        path,
        "<xml/>".to_string(),
        make_gh_problem(1),
        GhComputePrefs::default(),
    );
    first.prefs.compute_use_exe = false;
    first.prefs.compute_url = "http://build-server:9900".to_string();
    first.prefs.compute_exe_path = r"C:\compute\rhino.compute.exe".to_string();
    first.prefs.compute_port = 9900;
    first.prefs.api_key = "secret".to_string();
    first.prefs.max_parallel = 8;
    first.prefs.sampler = GhSamplerChoice::BoGpVfe;
    first.prefs.adaptive_initial = 20;
    first.prefs.adaptive_batch = 6;
    first.prefs.adaptive_iterations = 3;
    first.prefs.n_trials = 123;
    first.prefs.population_size = 32;
    first.prefs.generations = 5;
    first.prefs.cma_generations = 17;
    first.prefs.seed = 7;

    let other = PathBuf::from("/tmp/b/other.ghx");
    let second =
        GhOptDialogState::new(other, "<xml/>".to_string(), make_gh_problem(1), first.prefs);

    let prefs = &second.prefs;
    assert!(!prefs.compute_use_exe);
    assert_eq!(prefs.compute_url, "http://build-server:9900");
    assert_eq!(prefs.compute_exe_path, r"C:\compute\rhino.compute.exe");
    assert_eq!(prefs.compute_port, 9900);
    assert_eq!(prefs.api_key, "secret");
    assert_eq!(prefs.max_parallel, 8);
    assert_eq!(prefs.sampler, GhSamplerChoice::BoGpVfe);
    assert_eq!(prefs.adaptive_initial, 20);
    assert_eq!(prefs.adaptive_batch, 6);
    assert_eq!(prefs.adaptive_iterations, 3);
    assert_eq!(prefs.n_trials, 123);
    assert_eq!(prefs.population_size, 32);
    assert_eq!(prefs.generations, 5);
    assert_eq!(prefs.cma_generations, 17);
    assert_eq!(prefs.seed, 7);
    // Per-file values stay derived from the new path.
    assert!(second.study_name.starts_with("other-"));
    assert!(second.journal_path.contains("other_optuna"));
}

/// Out-of-range persisted values (hand-edited or from an older version)
/// are clamped when opening the dialog.
#[test]
fn gh_compute_dialog_clamps_invalid_preferences() {
    let prefs = GhComputePrefs {
        max_parallel: 0,
        n_trials: 0,
        population_size: 0,
        generations: 0,
        cma_generations: 0,
        ..GhComputePrefs::default()
    };
    let dialog = GhOptDialogState::new(
        PathBuf::from("/tmp/m.ghx"),
        "<xml/>".to_string(),
        make_gh_problem(1),
        prefs,
    );
    assert_eq!(dialog.prefs.max_parallel, 1);
    assert_eq!(dialog.prefs.n_trials, 1);
    assert_eq!(dialog.prefs.population_size, 1);
    assert_eq!(dialog.prefs.generations, 1);
    assert_eq!(dialog.prefs.cma_generations, 1);
}

#[test]
fn gh_methods_labels_restrictions_and_persisted_settings() {
    assert_eq!(
        GhSamplerChoice::ALL.map(|method| method.label()),
        ["NSGA-II", "CMA-ES", "BO-GP-FITC", "BO-GP-VFE", "Random"]
    );
    use tdashboard_optimization_runner::gh::GhSampler;
    assert_eq!(
        GhSamplerChoice::ALL.map(|method| method.to_core()),
        [
            GhSampler::Nsga2,
            GhSampler::CmaEs,
            GhSampler::BoGpFitc,
            GhSampler::BoGpVfe,
            GhSampler::Random
        ]
    );
    for method in GhSamplerChoice::ALL {
        assert!(method.supports_objectives(1));
        assert_eq!(
            method.supports_objectives(2),
            method != GhSamplerChoice::CmaEs
        );
        let mut dialog = GhOptDialogState::new(
            PathBuf::from("model.ghx"),
            String::new(),
            make_gh_problem(1),
            GhComputePrefs::default(),
        );
        dialog.prefs.sampler = method;
        dialog.prefs.cma_generations = 17;
        dialog.prefs.adaptive_initial = 23;
        dialog.prefs.adaptive_batch = 7;
        dialog.prefs.adaptive_iterations = 9;
        dialog.prefs.adaptive_early_stop = true;
        dialog.prefs.adaptive_patience = 5;
        dialog.prefs.adaptive_min_improvement_pct = 2.5;
        let json = serde_json::to_string(&dialog.prefs).unwrap();
        let prefs: GhComputePrefs = serde_json::from_str(&json).unwrap();
        let dialog = GhOptDialogState::new(
            PathBuf::from("other.ghx"),
            String::new(),
            make_gh_problem(1),
            prefs,
        );
        let prefs = &dialog.prefs;
        assert_eq!(prefs.sampler, method);
        assert_eq!(prefs.cma_generations, 17);
        assert_eq!(
            (
                prefs.adaptive_initial,
                prefs.adaptive_batch,
                prefs.adaptive_iterations
            ),
            (23, 7, 9)
        );
        assert!(prefs.adaptive_early_stop);
        assert_eq!(prefs.adaptive_patience, 5);
        assert_eq!(prefs.adaptive_min_improvement_pct, 2.5);
    }
}

/// Serde round-trip with `#[serde(default)]`: an older stored blob with
/// missing fields deserializes with defaults instead of failing.
#[test]
fn gh_compute_prefs_serde_tolerates_missing_fields() {
    let prefs: GhComputePrefs =
        serde_json::from_str(r#"{"compute_exe_path": "C:/x/rhino.compute.exe"}"#).unwrap();
    assert_eq!(prefs.compute_exe_path, "C:/x/rhino.compute.exe");
    assert_eq!(prefs.compute_port, 6500);
    assert!(prefs.compute_use_exe);

    let json = serde_json::to_string(&GhComputePrefs::default()).unwrap();
    let back: GhComputePrefs = serde_json::from_str(&json).unwrap();
    assert_eq!(back.compute_url, "http://localhost:6500");
}

#[test]
fn gh_opt_dialog_state_derives_defaults_from_path() {
    let path = PathBuf::from("/tmp/some_dir/model.ghx");
    let state = GhOptDialogState::new(
        path.clone(),
        "<xml/>".to_string(),
        make_gh_problem(2),
        GhComputePrefs::default(),
    );

    assert_eq!(state.ghx_path, path);
    assert_eq!(state.ghx_text, "<xml/>");
    assert_eq!(state.maximize, vec![false, false]);
    // study_name: "<stem>-<last 6 digits of unix seconds>" (zero-padded to 6 digits)
    assert!(
        state.study_name.starts_with("model-"),
        "study_name: {}",
        state.study_name
    );
    assert_eq!(state.study_name.len(), "model-".len() + 6);
    // journal_path: "<stem>_optuna.log" in the same directory as the ghx
    // (built via PathBuf::join so the separator matches the platform)
    let expected_journal = PathBuf::from("/tmp/some_dir")
        .join("model_optuna.log")
        .display()
        .to_string();
    assert_eq!(state.journal_path, expected_journal);
    assert!(state.prefs.compute_use_exe);
    assert_eq!(state.prefs.compute_url, "http://localhost:6500");
    assert_eq!(state.prefs.compute_exe_path, "");
    assert_eq!(state.prefs.compute_port, 6500);
    assert_eq!(state.prefs.api_key, "");
    assert_eq!(state.prefs.max_parallel, 4);
    assert_eq!(state.prefs.sampler, GhSamplerChoice::Nsga2);
    assert_eq!(state.prefs.n_trials, 50);
    assert_eq!(state.prefs.population_size, 16);
    assert_eq!(state.prefs.generations, 10);
    assert_eq!(state.prefs.seed, 42);
    assert!(state.error.is_none());
}

// ── TASK-2331: StudyView tests ──────────────────────────────
fn make_study_view(n: usize) -> StudyView {
    use tdashboard_analysis::dataframe::{DataFrame, TrialRow as CoreRow};
    let core_rows: Vec<CoreRow> = (0..n)
        .map(|i| CoreRow {
            trial_id: i as u32,
            trial_number: i as u32,
            param_display: HashMap::from([("x".to_string(), i as f64 * 0.1)]),
            distribution_metadata: Default::default(),
            param_category_label: HashMap::new(),
            objective_values: vec![i as f64, i as f64 * 2.0],
            user_attrs_numeric: HashMap::new(),
            user_attrs_string: HashMap::new(),
            user_attrs_json: HashMap::new(),
            constraint_values: vec![],
        })
        .collect();
    let df = DataFrame::from_trials(
        &core_rows,
        &["x".to_string()],
        &["obj0".to_string(), "obj1".to_string()],
        &[],
        &[],
        0,
    );
    StudyView::new(std::sync::Arc::new(df), vec![0; n])
}

#[test]
fn study_view_row_count_and_columns() {
    let view = make_study_view(3);
    assert_eq!(view.row_count(), 3);
    assert_eq!(view.numeric_column("x").map(|c| c.len()), Some(3));
    assert!(view.numeric_column("missing").is_none());
    assert_eq!(view.param_names(), &["x".to_string()]);
}

#[test]
fn study_view_new_pads_mismatched_pareto_rank() {
    use tdashboard_analysis::dataframe::{DataFrame, TrialRow as CoreRow};
    let core_rows: Vec<CoreRow> = (0..2)
        .map(|i| CoreRow {
            trial_id: i,
            trial_number: i,
            param_display: HashMap::new(),
            distribution_metadata: Default::default(),
            param_category_label: HashMap::new(),
            objective_values: vec![i as f64],
            user_attrs_numeric: HashMap::new(),
            user_attrs_string: HashMap::new(),
            user_attrs_json: HashMap::new(),
            constraint_values: vec![],
        })
        .collect();
    let df = DataFrame::from_trials(&core_rows, &[], &["obj0".to_string()], &[], &[], 0);
    // pareto_rank length (1) != row_count (2) -> pad with 0
    let view = StudyView::new(std::sync::Arc::new(df), vec![5]);
    assert_eq!(view.pareto_rank, vec![0, 0]);
}

#[test]
fn screen_metadata_preserves_objective_directions_and_completed_count() {
    let core_meta = tdashboard_study::StudySummary {
        study_id: 0,
        name: "test".to_string(),
        directions: vec![Direction::Minimize, Direction::Maximize],
        completed_trials: 5,
        total_trials: 10,
        param_names: vec!["x".to_string()],
        objective_names: vec!["y".to_string()],
        user_attr_names: vec![],
        has_constraints: false,
        param_bounds: Default::default(),
    };
    let app_meta = StudyMeta::from(core_meta);
    assert_eq!(app_meta.directions[0], Direction::Minimize);
    assert_eq!(app_meta.directions[1], Direction::Maximize);
    assert_eq!(app_meta.completed_trials, 5usize);
}
