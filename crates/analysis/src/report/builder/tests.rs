use std::collections::HashMap;

use crate::data::dataframe::{DataFrame, TrialRow};
use crate::data::extras::{StudyExtras, TrialExtra, TrialState};
use crate::projection::{OptimizationDirection, StudyMeta};
use crate::report::model::*;
use crate::report::{build_study_report, render_markdown, ReportLang, ReportOptions, ReportSource};

fn source() -> ReportSource {
    ReportSource {
        storage_display: "sqlite:///demo.db".to_string(),
        generated_at_unix: Some(1_700_000_000),
    }
}

#[test]
fn reports_keep_nominal_parameters_unsupported_not_ranked() {
    for mixed in [false, true] {
        let mut meta = meta_single();
        meta.param_names = if mixed {
            vec!["cat".into(), "x".into()]
        } else {
            vec!["cat".into()]
        };
        let rows: Vec<_> = (0..12)
            .map(|i| {
                let mut r = row(i, &[("cat", (i % 3) as f64), ("x", i as f64)], &[i as f64]);
                r.param_category_label.insert(
                    "cat".into(),
                    ["steel", "wood", "glass"][i as usize % 3].into(),
                );
                r
            })
            .collect();
        let df =
            DataFrame::from_trials(&rows, &meta.param_names, &meta.objective_names, &[], &[], 0);
        let report = build_study_report(&meta, &df, None, &source(), &opts());
        let importance = report.importance.as_ref().unwrap();
        assert_eq!(importance.unsupported_categorical, vec!["cat"]);
        assert_eq!(importance.scores.len(), usize::from(mixed));
        assert!(importance.scores.iter().all(|(name, _)| name == "x"));
        let json = serde_json::to_value(&report).unwrap();
        assert!(json.get("schema_version").is_some());
        assert_eq!(
            json["importance"]["unsupported_categorical"],
            serde_json::json!(["cat"])
        );
        let md = render_markdown(&report, ReportLang::En);
        assert!(md.contains("cat | Unsupported (categorical)"));
        let html = crate::report::render_html(&report, ReportLang::En);
        assert!(html.contains("Unsupported (categorical)"));
    }
}

fn opts() -> ReportOptions {
    ReportOptions::default()
}

fn row(id: u32, params: &[(&str, f64)], objs: &[f64]) -> TrialRow {
    TrialRow {
        trial_id: id,
        trial_number: id,
        param_display: params.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
        distribution_metadata: Default::default(),
        param_category_label: HashMap::new(),
        objective_values: objs.to_vec(),
        user_attrs_numeric: HashMap::new(),
        user_attrs_string: HashMap::new(),
        user_attrs_json: HashMap::new(),
        constraint_values: vec![],
    }
}

fn meta_single() -> StudyMeta {
    StudyMeta {
        study_id: 7,
        name: "single_study".to_string(),
        directions: vec![OptimizationDirection::Minimize],
        completed_trials: 12,
        total_trials: 12,
        param_names: vec!["a".to_string(), "b".to_string()],
        objective_names: vec!["obj0".to_string()],
        user_attr_names: vec![],
        has_constraints: false,
        param_bounds: HashMap::new(),
    }
}

fn df_single() -> DataFrame {
    // obj0 = a (monotonically increasing) -> best is settled at trial0 (no
    // update in the latter half = Converged).
    // a is perfectly correlated with obj0 (|ρ|=1), giving it the highest
    // importance. b is weakly correlated.
    let b = [5.0, 3.0, 8.0, 1.0, 9.0, 2.0, 7.0, 0.0, 6.0, 4.0, 10.0, 11.0];
    let rows: Vec<TrialRow> = (0..12)
        .map(|i| row(i, &[("a", i as f64), ("b", b[i as usize])], &[i as f64]))
        .collect();
    DataFrame::from_trials(
        &rows,
        &["a".to_string(), "b".to_string()],
        &["obj0".to_string()],
        &[],
        &[],
        0,
    )
}

fn meta_multi() -> StudyMeta {
    StudyMeta {
        study_id: 9,
        name: "multi_study".to_string(),
        directions: vec![
            OptimizationDirection::Minimize,
            OptimizationDirection::Minimize,
        ],
        completed_trials: 6,
        total_trials: 6,
        param_names: vec!["p".to_string()],
        objective_names: vec!["obj0".to_string(), "obj1".to_string()],
        user_attr_names: vec![],
        has_constraints: false,
        param_bounds: HashMap::new(),
    }
}

fn df_multi() -> DataFrame {
    // front = {trial0(1,4), trial1(2,2), trial2(4,1)}, the rest are
    // dominated.
    let pts = [
        (1.0, 4.0),
        (2.0, 2.0),
        (4.0, 1.0),
        (3.0, 3.0),
        (5.0, 5.0),
        (2.0, 3.0),
    ];
    let rows: Vec<TrialRow> = pts
        .iter()
        .enumerate()
        .map(|(i, &(o0, o1))| row(i as u32, &[("p", i as f64)], &[o0, o1]))
        .collect();
    DataFrame::from_trials(
        &rows,
        &["p".to_string()],
        &["obj0".to_string(), "obj1".to_string()],
        &[],
        &[],
        0,
    )
}

#[test]
fn trial_summary_keeps_json_attributes_and_omits_missing_keys() {
    use serde_json::json;

    let mut first = row(0, &[], &[1.0]);
    first.user_attrs_json = HashMap::from([
        ("flag".to_string(), json!(true).into()),
        ("nothing".to_string(), json!(null).into()),
        ("list".to_string(), json!([1, false]).into()),
        ("details".to_string(), json!({"b": 2, "a": 1}).into()),
        ("literal".to_string(), json!("{\"a\":1}").into()),
        ("mixed".to_string(), json!(1.25).into()),
    ]);
    let mut second = row(1, &[], &[2.0]);
    second
        .user_attrs_json
        .insert("mixed".to_string(), json!("text").into());
    let df = DataFrame::from_trials(&[first, second], &[], &["obj0".to_string()], &[], &[], 0);
    let mut meta = meta_single();
    meta.param_names.clear();
    let first = super::trial_summary::build_trial_summary(&df, &meta, 0);
    let second = super::trial_summary::build_trial_summary(&df, &meta, 1);
    assert_eq!(
        first.user_attrs,
        vec![
            ("details".to_string(), "{\"a\":1,\"b\":2}".to_string()),
            ("flag".to_string(), "true".to_string()),
            ("list".to_string(), "[1,false]".to_string()),
            ("literal".to_string(), "{\"a\":1}".to_string()),
            ("mixed".to_string(), "1.25".to_string()),
            ("nothing".to_string(), "null".to_string()),
        ]
    );
    assert_eq!(
        second.user_attrs,
        vec![("mixed".to_string(), "text".to_string())]
    );
}

// =============================================================================
// Single-objective
// =============================================================================

#[test]
fn single_objective_ranking_and_history_require_feasible_trials() {
    use OptimizationDirection::{Maximize, Minimize};
    for (direction, sign) in [(Minimize, 1.0), (Maximize, -1.0)] {
        let mut meta = meta_single();
        meta.directions = vec![direction];
        meta.has_constraints = true;
        meta.param_names.clear();
        let mut rows: Vec<_> = [(0.0, 1.0), (3.0, 0.0), (1.0, 1.0), (2.0, -1.0)]
            .into_iter()
            .enumerate()
            .map(|(id, (value, constraint))| {
                let mut trial = row(id as u32, &[], &[value * sign]);
                trial.constraint_values = vec![constraint];
                trial
            })
            .collect();
        let report = |rows: &[TrialRow]| {
            let df = DataFrame::from_trials(rows, &[], &meta.objective_names, &[], &[], 0);
            build_study_report(&meta, &df, None, &source(), &opts())
        };
        let mixed = report(&rows);
        let Outcome::SingleObj { best_trial, top_n } = mixed.outcome else {
            panic!("expected single-objective outcome")
        };
        assert_eq!(best_trial.unwrap().trial_number, 3);
        assert_eq!(
            top_n.iter().map(|t| t.trial_number).collect::<Vec<_>>(),
            [3, 1]
        );
        assert_eq!(mixed.convergence.found_at_trial_number, Some(3));
        assert_eq!(
            mixed
                .convergence
                .series
                .iter()
                .map(|p| (p.trial_number, p.value))
                .collect::<Vec<_>>(),
            [(1, 3.0 * sign), (3, 2.0 * sign)]
        );
        let best = mixed
            .key_findings
            .iter()
            .find(|f| f.kind == FindingKind::BestSingle)
            .unwrap();
        assert_eq!(best.metrics["trial"], 3.0);
        rows.retain(|t| t.constraint_values[0] > 0.0);
        let none = report(&rows);
        let Outcome::SingleObj { best_trial, top_n } = none.outcome else {
            panic!("expected single-objective outcome")
        };
        assert!(best_trial.is_none());
        assert!(top_n.is_empty());
        assert!(none.convergence.series.is_empty());
        assert!(none
            .key_findings
            .iter()
            .all(|f| f.kind != FindingKind::BestSingle));
    }
}

#[test]
fn single_objective_outcome_and_convergence() {
    let report = build_study_report(&meta_single(), &df_single(), None, &source(), &opts());

    match &report.outcome {
        Outcome::SingleObj { best_trial, top_n } => {
            let bt = best_trial.as_ref().expect("best trial present");
            assert_eq!(bt.trial_number, 0, "obj0=a 最小は trial0");
            assert_eq!(bt.objectives, vec![0.0]);
            assert!(!top_n.is_empty());
            // Top entries are ordered best (smallest) first.
            let first = top_n[0].objectives[0];
            let last = top_n[top_n.len() - 1].objectives[0];
            assert!(first <= last, "top_n は最良順で並ぶ");
        }
        _ => panic!("single-objective study must yield SingleObj"),
    }

    // best-so-far is non-increasing (monotonic) for minimization.
    let vals: Vec<f64> = report.convergence.series.iter().map(|p| p.value).collect();
    for w in vals.windows(2) {
        assert!(w[1] <= w[0], "best-so-far は非増加であるべき: {w:?}");
    }
    assert_eq!(report.convergence.metric, ConvergenceMetric::BestSoFar);
    assert_eq!(report.convergence.status, ConvergenceStatus::Converged);
    assert_eq!(report.convergence.found_at_trial_number, Some(0));
    assert!(!report.convergence.improved_in_last_20pct);
    let imp = report.importance.as_ref().expect("importance computed");
    assert_eq!(imp.method, "spearman_abs");
    assert_eq!(imp.objective_name, "obj0");
    assert_eq!(imp.scores[0].0, "a", "a は obj0 と完全相関で最重要");
    // Descending order.
    for w in imp.scores.windows(2) {
        assert!(w[0].1 >= w[1].1, "importance は降順");
    }
    let kinds: Vec<FindingKind> = report.key_findings.iter().map(|f| f.kind).collect();
    assert!(kinds.contains(&FindingKind::BestSingle));
    assert!(kinds.contains(&FindingKind::ConvergenceStatus));
    assert!(kinds.contains(&FindingKind::TopImportance));
    assert!(!kinds.contains(&FindingKind::ParetoSummary));
}

// =============================================================================
// Multi-objective
// =============================================================================

#[test]
fn finite_front_excludes_nonfinite_rows_before_nondominance() {
    use OptimizationDirection::{Maximize, Minimize};
    for directions in [
        [Minimize, Minimize],
        [Maximize, Maximize],
        [Minimize, Maximize],
    ] {
        let mut meta = meta_multi();
        meta.directions = directions.to_vec();
        let orient = |values: [f64; 2]| -> Vec<f64> {
            values
                .iter()
                .zip(&directions)
                .map(|(&v, d)| if matches!(d, Maximize) { -v } else { v })
                .collect()
        };
        let rows = vec![
            row(91, &[], &orient([f64::NEG_INFINITY, f64::NEG_INFINITY])),
            row(37, &[], &orient([1.0, 4.0])),
            row(82, &[], &[f64::NAN, 0.0]),
            row(12, &[], &orient([4.0, 1.0])),
            row(63, &[], &orient([5.0, 5.0])),
            row(24, &[], &orient([f64::INFINITY, f64::INFINITY])),
        ];
        let df = DataFrame::from_trials(&rows, &[], &meta.objective_names, &[], &[], 0);
        let report = build_study_report(&meta, &df, None, &source(), &opts());
        let Outcome::MultiObj {
            pareto_size,
            pareto_table,
            scatter,
            ..
        } = &report.outcome
        else {
            panic!("multi-objective expected")
        };
        assert_eq!(*pareto_size, 2, "directions: {directions:?}");
        let mut numbers: Vec<_> = pareto_table.iter().map(|t| t.trial_number).collect();
        numbers.sort_unstable();
        assert_eq!(numbers, vec![12, 37]);
        for trial in pareto_table {
            let original = rows
                .iter()
                .find(|r| r.trial_number == trial.trial_number)
                .unwrap();
            assert_eq!(trial.objectives, original.objective_values);
        }
        assert_eq!(scatter.iter().filter(|p| p.on_front).count(), 2);
        for (j, name) in meta.objective_names.iter().enumerate() {
            let values = df.get_numeric_column(name).unwrap();
            for (r, original) in rows.iter().enumerate() {
                assert_eq!(values[r].to_bits(), original.objective_values[j].to_bits());
            }
        }
    }
}

#[test]
fn constrained_finite_front_preserves_feasibility_and_fallback_counts() {
    use crate::dataframe::FeasibilityState::{Feasible, Infeasible, Unverified};

    for (nonfinite_feasible, finite_feasible) in [(false, false), (true, false), (true, true)] {
        let mut meta = meta_multi();
        meta.has_constraints = true;
        let mut rows = vec![
            row(91, &[], &[f64::NEG_INFINITY, f64::NEG_INFINITY]),
            row(37, &[], &[1.0, 4.0]),
            row(12, &[], &[4.0, 1.0]),
            row(63, &[], &[5.0, 5.0]),
        ];
        rows[0].constraint_values = vec![if nonfinite_feasible { -1.0 } else { 1.0 }];
        rows[1].constraint_values = vec![1.0];
        rows[2].constraint_values = vec![f64::NAN];
        rows[3].constraint_values = vec![1.0];
        if finite_feasible {
            let mut feasible = row(76, &[], &[9.0, 9.0]);
            feasible.constraint_values = vec![-1.0];
            rows.push(feasible);
        }
        let df = DataFrame::from_trials(&rows, &[], &meta.objective_names, &[], &[], 0);
        let report = build_study_report(&meta, &df, None, &source(), &opts());
        let Outcome::MultiObj {
            pareto_size,
            pareto_table,
            pareto_infeasible_count,
            scatter,
            ..
        } = &report.outcome
        else {
            panic!("multi-objective expected")
        };
        assert_eq!(*pareto_size, usize::from(finite_feasible));
        let mut numbers: Vec<_> = pareto_table.iter().map(|t| t.trial_number).collect();
        numbers.sort_unstable();
        assert_eq!(
            numbers,
            if finite_feasible {
                vec![76]
            } else {
                vec![12, 37]
            }
        );
        assert_eq!(*pareto_infeasible_count, usize::from(!finite_feasible));
        assert_eq!(
            scatter.iter().filter(|p| p.on_front).count(),
            usize::from(finite_feasible)
        );
        assert_eq!(
            df.feasibility().state(0),
            if nonfinite_feasible {
                Feasible
            } else {
                Infeasible
            }
        );
        assert_eq!(df.feasibility().state(2), Unverified);
        assert_eq!(df.get_numeric_column("obj0").unwrap()[0], f64::NEG_INFINITY);
        let feasible_finding = report
            .key_findings
            .iter()
            .find(|f| f.kind == FindingKind::Feasibility)
            .unwrap();
        assert_eq!(
            feasible_finding.metrics["feasible"],
            (usize::from(nonfinite_feasible) + usize::from(finite_feasible)) as f64
        );
        let front_finding = report
            .key_findings
            .iter()
            .find(|f| f.kind == FindingKind::ParetoSummary)
            .unwrap();
        assert_eq!(
            front_finding.metrics["front_size"],
            usize::from(finite_feasible) as f64
        );
        for text in [
            crate::report::render_html(&report, ReportLang::En),
            render_markdown(&report, ReportLang::En),
        ] {
            assert_eq!(
                text.contains("Objective-only candidates (not a verified feasible Pareto front)"),
                !finite_feasible
            );
            if !finite_feasible {
                assert!(text.contains("no trial with all objectives finite is verified Feasible"));
                assert!(!text.contains("no trial is verified Feasible"));
                assert!(text.contains("1 of these trials have confirmed constraint violations"));
                assert!(text.contains("Feasibility unverified"));
                assert!(report.mcdm.is_none());
                assert_eq!(
                    pareto_table
                        .iter()
                        .find(|t| t.trial_number == 12)
                        .unwrap()
                        .feasibility,
                    Unverified
                );
                assert_eq!(
                    pareto_table
                        .iter()
                        .find(|t| t.trial_number == 37)
                        .unwrap()
                        .feasibility,
                    Infeasible
                );
            }
        }
    }
}

#[test]
fn nonfinite_only_reports_have_no_front_candidates() {
    for constrained in [false, true] {
        let mut meta = meta_multi();
        meta.has_constraints = constrained;
        let mut rows = vec![
            row(91, &[], &[f64::NEG_INFINITY, 0.0]),
            row(37, &[], &[0.0, f64::INFINITY]),
            row(12, &[], &[f64::NAN, 1.0]),
        ];
        if constrained {
            for r in &mut rows {
                r.constraint_values = vec![-1.0];
            }
        }
        let df = DataFrame::from_trials(&rows, &[], &meta.objective_names, &[], &[], 0);
        let report = build_study_report(&meta, &df, None, &source(), &opts());
        let Outcome::MultiObj {
            pareto_size,
            pareto_table,
            scatter,
            ..
        } = &report.outcome
        else {
            panic!("multi-objective expected")
        };
        assert_eq!(*pareto_size, 0);
        assert!(pareto_table.is_empty());
        assert!(scatter.is_empty());
        assert!(report.mcdm.is_none());
    }
}

#[test]
fn multi_objective_pareto_and_mcdm_consensus() {
    let report = build_study_report(&meta_multi(), &df_multi(), None, &source(), &opts());

    match &report.outcome {
        Outcome::MultiObj {
            pareto_size,
            complete_count,
            objective_count,
            per_objective_extremes,
            scatter,
            ..
        } => {
            assert_eq!(*pareto_size, 3, "front = trial0,1,2");
            assert_eq!(*complete_count, 6);
            assert_eq!(*objective_count, 2);
            // obj0's best is trial0 (=1), obj1's best is trial2 (=1).
            let e0 = &per_objective_extremes[0];
            assert_eq!(e0.best_trial_number, 0);
            assert_eq!(e0.best_value, 1.0);
            let e1 = &per_objective_extremes[1];
            assert_eq!(e1.best_trial_number, 2);
            assert_eq!(e1.best_value, 1.0);
            // The scatter plot covers all COMPLETE trials, with 3 front points.
            assert_eq!(scatter.len(), 6);
            assert_eq!(scatter.iter().filter(|p| p.on_front).count(), 3);
        }
        _ => panic!("multi-objective study must yield MultiObj"),
    }

    assert_eq!(
        render_markdown(&report, ReportLang::En),
        render_markdown(&report, ReportLang::En)
    );
    let mcdm = report.mcdm.expect("mcdm present for multi-objective");
    assert_eq!(mcdm.weight_scheme, "equal");
    assert_eq!(mcdm.weights, vec![0.5, 0.5]);
    // The front has 3 entries, so the top10 of all three methods is the
    // entire front -> consensus is {0,1,2}.
    assert_eq!(mcdm.consensus_trials, vec![0, 1, 2]);

    // HV is non-decreasing.
    let vals: Vec<f64> = report.convergence.series.iter().map(|p| p.value).collect();
    assert_eq!(report.convergence.metric, ConvergenceMetric::Hypervolume);
    for w in vals.windows(2) {
        assert!(w[1] >= w[0], "HV は非減少: {w:?}");
    }
}

#[test]
fn skip_decision_sections_omits_mcdm_and_correlations_but_keeps_ordering() {
    let mut skip_opts = opts();
    skip_opts.skip_decision_sections = true;
    let report = build_study_report(&meta_multi(), &df_multi(), None, &source(), &skip_opts);

    assert!(
        report.mcdm.is_none(),
        "skip_decision_sections なら mcdm は None"
    );
    assert!(
        report.correlations.is_none(),
        "skip_decision_sections なら correlations も None"
    );

    // pareto_table's TOPSIS ordering keeps working even when mcdm is skipped.
    let baseline = build_study_report(&meta_multi(), &df_multi(), None, &source(), &opts());
    match (&report.outcome, &baseline.outcome) {
        (
            Outcome::MultiObj {
                pareto_table: skipped_table,
                ..
            },
            Outcome::MultiObj {
                pareto_table: full_table,
                ..
            },
        ) => {
            let skipped_order: Vec<u32> = skipped_table.iter().map(|t| t.trial_number).collect();
            let full_order: Vec<u32> = full_table.iter().map(|t| t.trial_number).collect();
            assert_eq!(
                skipped_order, full_order,
                "TOPSIS 順は mcdm 省略の有無に関わらず一致するべき"
            );
        }
        _ => panic!("multi-objective study must yield MultiObj"),
    }

    // Key Findings should not change.
    let skipped_kinds: Vec<FindingKind> = report.key_findings.iter().map(|f| f.kind).collect();
    let baseline_kinds: Vec<FindingKind> = baseline.key_findings.iter().map(|f| f.kind).collect();
    assert_eq!(skipped_kinds, baseline_kinds);
}

#[test]
fn multi_objective_trade_off_finding() {
    // obj0 ascending, obj1 descending (Spearman ρ = -1 across all COMPLETE
    // points) -> TradeOff finding.
    let pts = [
        (1.0, 6.0),
        (2.0, 5.0),
        (3.0, 4.0),
        (4.0, 3.0),
        (5.0, 2.0),
        (6.0, 1.0),
    ];
    let rows: Vec<TrialRow> = pts
        .iter()
        .enumerate()
        .map(|(i, &(o0, o1))| row(i as u32, &[("p", i as f64)], &[o0, o1]))
        .collect();
    let df = DataFrame::from_trials(
        &rows,
        &["p".to_string()],
        &["obj0".to_string(), "obj1".to_string()],
        &[],
        &[],
        0,
    );
    let report = build_study_report(&meta_multi(), &df, None, &source(), &opts());
    let kinds: Vec<FindingKind> = report.key_findings.iter().map(|f| f.kind).collect();
    assert!(kinds.contains(&FindingKind::ParetoSummary));
    assert!(kinds.contains(&FindingKind::TradeOff));
    let to = report
        .key_findings
        .iter()
        .find(|f| f.kind == FindingKind::TradeOff)
        .unwrap();
    assert!(to.metrics.get("rho").copied().unwrap() < -0.3);
}

// =============================================================================
// Robustness (0 / 1 trial, NaN, constraints, extras)
// =============================================================================

#[test]
fn single_trial_robustness() {
    let meta = meta_single();
    let rows = vec![row(0, &[("a", 1.0), ("b", 2.0)], &[3.0])];
    let df = DataFrame::from_trials(
        &rows,
        &["a".to_string(), "b".to_string()],
        &["obj0".to_string()],
        &[],
        &[],
        0,
    );
    let report = build_study_report(&meta, &df, None, &source(), &opts());
    assert_eq!(report.overview.complete_trials, 1);
    assert_eq!(report.convergence.status, ConvergenceStatus::Insufficient);
    match &report.outcome {
        Outcome::SingleObj { best_trial, .. } => {
            assert_eq!(best_trial.as_ref().unwrap().trial_number, 0);
        }
        _ => panic!("expected SingleObj"),
    }
    // importance/correlations are not computed since n<2.
    assert!(report.importance.is_none());
    assert!(report.correlations.is_none());
}

#[test]
fn nan_objective_triggers_data_quality() {
    let meta = meta_single();
    let mut rows: Vec<TrialRow> = (0..11)
        .map(|i| row(i, &[("a", i as f64), ("b", 0.0)], &[i as f64]))
        .collect();
    // Just one NaN objective value.
    rows.push(row(11, &[("a", 11.0), ("b", 0.0)], &[f64::NAN]));
    let df = DataFrame::from_trials(
        &rows,
        &["a".to_string(), "b".to_string()],
        &["obj0".to_string()],
        &[],
        &[],
        0,
    );
    let report = build_study_report(&meta, &df, None, &source(), &opts());
    let dq = report
        .key_findings
        .iter()
        .find(|f| f.kind == FindingKind::DataQuality)
        .expect("DataQuality finding for NaN objective");
    assert_eq!(dq.metrics.get("nan_count").copied(), Some(1.0));
}

#[test]
fn extras_produce_execution_and_pruning() {
    let meta = meta_single();
    let df = df_single();
    let mut extras = StudyExtras::default();
    for i in 0..12u32 {
        extras.trials.push(TrialExtra {
            trial_id: i,
            trial_number: i,
            state: TrialState::Complete,
            datetime_start: Some(i as f64),
            datetime_complete: Some(i as f64 + 1.0),
            intermediate_values: vec![],
        });
    }
    // Add 2 PRUNED trials (with intermediate-value steps) and 1 FAIL trial.
    extras.trials.push(TrialExtra {
        trial_id: 12,
        trial_number: 12,
        state: TrialState::Pruned,
        datetime_start: Some(0.0),
        datetime_complete: Some(2.0),
        intermediate_values: vec![(0, 1.0), (5, 0.5)],
    });
    extras.trials.push(TrialExtra {
        trial_id: 13,
        trial_number: 13,
        state: TrialState::Pruned,
        datetime_start: Some(0.0),
        datetime_complete: Some(2.0),
        intermediate_values: vec![(0, 1.0), (3, 0.5)],
    });
    extras.trials.push(TrialExtra {
        trial_id: 14,
        trial_number: 14,
        state: TrialState::Fail,
        datetime_start: None,
        datetime_complete: None,
        intermediate_values: vec![],
    });

    let report = build_study_report(&meta, &df, Some(&extras), &source(), &opts());
    let exec = report.execution.expect("execution present with extras");
    assert_eq!(exec.state_counts.get("PRUNED").copied(), Some(2));
    assert_eq!(exec.state_counts.get("FAIL").copied(), Some(1));
    assert!(exec.pruned_rate > 0.0);
    assert!(exec.median_prune_step.is_some());
    assert!(exec.mean_trial_seconds.is_some());

    let kinds: Vec<FindingKind> = report.key_findings.iter().map(|f| f.kind).collect();
    assert!(kinds.contains(&FindingKind::PruningEfficiency));
    assert!(kinds.contains(&FindingKind::DataQuality)); // FAIL>0
}

// =============================================================================
// Markdown renderer
// =============================================================================

#[test]
fn markdown_renders_full_study_with_timestamp() {
    let report = build_study_report(&meta_single(), &df_single(), None, &source(), &opts());
    let md = render_markdown(&report, ReportLang::En);
    for heading in [
        // The `_` in the study name is escaped to `\_` so it isn't
        // misinterpreted as Markdown emphasis (it still renders as `_`).
        "# Optimization Report: single\\_study",
        "## Key Findings",
        "## Outcome",
        "## Convergence",
        "## Parameter Importance",
        "## Objective Statistics",
        "## Correlations",
        "## Reproduction",
    ] {
        assert!(
            md.contains(heading),
            "markdown must contain heading: {heading}"
        );
    }
    assert!(md.contains("Generated at: 2023-11-14T22:13:20Z (unix 1700000000)"));
    let ja = render_markdown(&report, ReportLang::Ja);
    assert!(ja.contains("## まとめ"));
    assert!(ja.contains("## 最適化結果"));
    assert!(ja.contains("## 再現情報"));
}

#[test]
fn markdown_escapes_backslash_before_pipe() {
    // Backslash escaping must happen before pipe escaping (otherwise the
    // `\` in `a\|b` could break the table structure). Verify with a name
    // that includes `\|` and a trailing `\`.
    let mut meta = meta_single();
    meta.name = r"a\|b\".to_string();
    let report = build_study_report(&meta, &df_single(), None, &source(), &opts());
    let md = render_markdown(&report, ReportLang::En);
    assert!(
        md.contains(r"a\\\|b\\"),
        "バックスラッシュは `|` エスケープより前に二重化されるべき: {md}"
    );
}
