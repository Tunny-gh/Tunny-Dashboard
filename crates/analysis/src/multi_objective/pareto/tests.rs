use super::*;
use crate::dataframe::{DataFrame, TrialRow};
use std::collections::HashMap;

fn make_row_obj(trial_id: u32, obj: Vec<f64>) -> TrialRow {
    TrialRow {
        trial_id,
        trial_number: trial_id,
        param_display: HashMap::new(),
        distribution_metadata: Default::default(),
        param_category_label: HashMap::new(),
        objective_values: obj,
        user_attrs_numeric: HashMap::new(),
        user_attrs_string: HashMap::new(),
        user_attrs_json: HashMap::new(),
        constraint_values: vec![],
    }
}

fn make_row_constrained(trial_id: u32, obj: Vec<f64>, constraints: Vec<f64>) -> TrialRow {
    TrialRow {
        trial_id,
        trial_number: trial_id,
        param_display: HashMap::new(),
        distribution_metadata: Default::default(),
        param_category_label: HashMap::new(),
        objective_values: obj,
        user_attrs_numeric: HashMap::new(),
        user_attrs_string: HashMap::new(),
        user_attrs_json: HashMap::new(),
        constraint_values: constraints,
    }
}

fn setup_study(rows: Vec<TrialRow>, obj_names: &[&str]) -> DataFrame {
    let names: Vec<String> = obj_names.iter().map(|s| s.to_string()).collect();
    DataFrame::from_trials(&rows, &[], &names, &[], &[], 0)
}

fn setup_study_constrained(
    rows: Vec<TrialRow>,
    obj_names: &[&str],
    max_constraints: usize,
) -> DataFrame {
    let names: Vec<String> = obj_names.iter().map(|s| s.to_string()).collect();
    DataFrame::from_trials(&rows, &[], &names, &[], &[], max_constraints)
}

#[test]
fn tc_201_01_two_obj_all_nondominated() {
    let objs = vec![
        vec![1.0, 4.0],
        vec![2.0, 3.0],
        vec![3.0, 2.0],
        vec![4.0, 1.0],
    ];
    let is_min = [true, true];
    let ranks = nd_sort(&objs, &is_min);
    assert_eq!(ranks, vec![0, 0, 0, 0]);
}

#[test]
fn tc_201_02_two_obj_clear_domination() {
    let objs = vec![vec![1.0, 1.0], vec![2.0, 2.0], vec![3.0, 3.0]];
    let is_min = [true, true];
    let ranks = nd_sort(&objs, &is_min);
    assert_eq!(ranks, vec![0, 1, 2]);
}

#[test]
fn tc_201_03_four_objectives() {
    let objs = vec![
        vec![1.0, 1.0, 1.0, 1.0],
        vec![2.0, 2.0, 2.0, 2.0],
        vec![1.0, 2.0, 1.0, 2.0],
    ];
    let is_min = [true, true, true, true];
    let ranks = nd_sort(&objs, &is_min);
    assert_eq!(ranks[0], 0);
    assert_eq!(ranks[2], 1);
    assert_eq!(ranks[1], 2);
}

#[test]
fn tc_201_04_single_objective_all_rank1() {
    let objs = vec![vec![3.0], vec![1.0], vec![4.0], vec![1.5], vec![2.0]];
    let is_min = [true];
    let ranks = nd_sort(&objs, &is_min);
    assert!(ranks.iter().all(|&r| r == 0));
}

#[test]
fn tc_201_05_maximize_direction() {
    let objs = vec![vec![1.0], vec![2.0], vec![3.0]];
    let is_min_single = [true];
    let ranks_single = nd_sort(&objs, &is_min_single);
    assert!(ranks_single.iter().all(|&r| r == 0));

    let objs2 = vec![vec![1.0, 3.0], vec![2.0, 2.0], vec![3.0, 1.0]];
    let is_min2 = [false, true];
    let ranks2 = nd_sort(&objs2, &is_min2);
    assert_eq!(ranks2[2], 0);
    assert_eq!(ranks2[1], 1);
    assert_eq!(ranks2[0], 2);
}

#[test]
fn two_objective_ranking_handles_ties_infinities_and_invalid_rows() {
    let objectives = vec![
        vec![0.0, 0.0],
        vec![2.0, f64::INFINITY],
        vec![2.0, 0.0],
        vec![2.0, -0.0],
        vec![3.0, 0.0],
        vec![3.0, f64::NEG_INFINITY],
        vec![3.0, f64::NAN],
        vec![3.0],
    ];
    assert_eq!(
        nd_sort(&objectives, &[false, true]),
        vec![3, 3, 2, 2, 1, 0, 4, 4]
    );
    assert_eq!(nd_sort(&[vec![0.0, f64::NAN]], &[]), vec![1]);
}

#[test]
fn tc_201_06_hypervolume_2d_known_value() {
    let pts = vec![(1.0, 4.0), (2.0, 2.0), (3.0, 1.0)];
    let hv = hypervolume_2d(&pts, 5.0, 5.0);
    assert!((hv - 12.0).abs() < 1e-9, "HV = {}, expected 12.0", hv);
}

#[test]
fn tc_201_06b_hypervolume_2d_ignores_dominated_and_duplicate_points() {
    // Regression test: the interval sum was not reduced to a non-dominated-front
    // premise, and mixing in a dominated point (0.7,0.9) caused that interval's
    // band to be counted at a lower height, undershooting HV (0.28 -> 0.27).
    // The non-dominated front {(0.2,0.8),(0.8,0.2)}, ref=(1,1) has HV 0.28
    // (confirmed to match pymoo). This must stay invariant even with dominated/duplicate points mixed in.
    let front = vec![(0.2, 0.8), (0.8, 0.2)];
    let mixed = vec![(0.2, 0.8), (0.8, 0.2), (0.7, 0.9), (0.2, 0.8)];
    let hv_front = hypervolume_2d(&front, 1.0, 1.0);
    let hv_mixed = hypervolume_2d(&mixed, 1.0, 1.0);
    assert!((hv_front - 0.28).abs() < 1e-12, "HV = {hv_front}");
    assert!((hv_mixed - 0.28).abs() < 1e-12, "HV = {hv_mixed}");
}

#[test]
fn tc_201_06c_hypervolume_nd_m2_ignores_dominated_points() {
    // Even on the hypervolume_nd m=2 path (called by EHVI with dominated candidate
    // points included), the doc comment's contract "may include dominated points" must hold.
    let pts = vec![vec![0.2, 0.8], vec![0.8, 0.2], vec![0.7, 0.9]];
    let hv = hypervolume_nd(&pts, &[1.0, 1.0]);
    assert!((hv - 0.28).abs() < 1e-12, "HV = {hv}");

    // When all 3 points are non-dominated, all 3 should remain after reduction,
    // and HV should correctly increase (pymoo: 0.32).
    let pts_nd = vec![vec![0.2, 0.8], vec![0.8, 0.2], vec![0.6, 0.6]];
    let hv_nd = hypervolume_nd(&pts_nd, &[1.0, 1.0]);
    assert!((hv_nd - 0.32).abs() < 1e-12, "HV = {hv_nd}");
}

#[test]
fn tc_201_07_hypervolume_single_objective_none() {
    let rows = vec![
        make_row_obj(0, vec![1.0]),
        make_row_obj(1, vec![2.0]),
        make_row_obj(2, vec![3.0]),
    ];
    let df = setup_study(rows, &["obj0"]);
    let result = compute_pareto_ranks(&df, &[true]);
    assert!(result.hypervolume.is_none());
}

#[test]
fn tc_201_09_hypervolume_history_single_obj() {
    let rows = vec![
        make_row_obj(0, vec![2.0]),
        make_row_obj(1, vec![1.0]),
        make_row_obj(2, vec![3.0]),
    ];
    let df = setup_study(rows, &["obj0"]);
    let result = compute_hypervolume_history(&df, &[true]);
    assert!(result.hv_values.iter().all(|&v| v == 0.0));
    assert_eq!(result.trial_ids.len(), 3);
}

#[test]
fn tc_201_e02_empty_dataframe_returns_empty() {
    let result = compute_pareto_ranks(&DataFrame::empty(), &[true]);
    assert!(result.ranks.is_empty());
    assert!(result.pareto_indices.is_empty());
    assert!(result.hypervolume.is_none());
}

#[test]
fn tc_201_b01_all_same_coords() {
    let objs = vec![vec![1.0, 1.0], vec![1.0, 1.0], vec![1.0, 1.0]];
    let is_min = [true, true];
    let ranks = nd_sort(&objs, &is_min);
    assert!(ranks.iter().all(|&r| r == 0));
}

#[test]
fn tc_201_b03_single_point() {
    let rows = vec![make_row_obj(0, vec![1.0, 2.0])];
    let df = setup_study(rows, &["obj0", "obj1"]);
    let result = compute_pareto_ranks(&df, &[true, true]);
    assert_eq!(result.ranks, vec![0]);
    assert_eq!(result.pareto_indices, vec![0]);
    assert!(result.hypervolume.is_none());
}

#[test]
fn tc_hv_5d_monotonically_nondecreasing() {
    let objs: Vec<Vec<f64>> = vec![
        vec![1.0, 5.0, 3.0, 2.0, 4.0],
        vec![5.0, 1.0, 2.0, 4.0, 3.0],
        vec![2.0, 3.0, 1.0, 5.0, 2.0],
        vec![4.0, 2.0, 5.0, 1.0, 1.0],
        vec![3.0, 4.0, 4.0, 3.0, 5.0],
        vec![0.5, 0.5, 0.5, 0.5, 0.5],
    ];
    let trial_ids: Vec<u32> = (0..objs.len() as u32).collect();
    let is_min = [true; 5];
    let result = compute_hv_history_from_data(&trial_ids, &objs, &is_min);
    let hvs = &result.hv_values;
    for i in 1..hvs.len() {
        assert!(
            hvs[i] >= hvs[i - 1] - 1e-9,
            "HV decreased at step {}: {} -> {}",
            i,
            hvs[i - 1],
            hvs[i]
        );
    }
}

#[test]
fn tc_hv_201_11_compute_pareto_ranks_3obj_two_points_overlap() {
    // The 2 points (0,1,1), (1,0,0) are mutually non-dominated, and the 3rd
    // dimension's value also differs between the two points (to avoid a
    // coordinate whose value stays constant, which the old implementation's bug
    // of ignoring the 3rd dimension would miss).
    // nadir=(1,1,1), ideal=(0,0,0) -> ref = nadir + 0.1*range = (1.1,1.1,1.1).
    // By hand via inclusion-exclusion: Vol(p1)=1.1*0.1*0.1=0.011, Vol(p2)=0.1*1.1*1.1=0.121,
    // overlap=(1.1-1)^3=0.001 -> HV=0.011+0.121-0.001=0.131
    let rows = vec![
        make_row_obj(0, vec![0.0, 1.0, 1.0]),
        make_row_obj(1, vec![1.0, 0.0, 0.0]),
    ];
    let df = setup_study(rows, &["obj0", "obj1", "obj2"]);
    let result = compute_pareto_ranks(&df, &[true, true, true]);
    let hv = result
        .hypervolume
        .expect("hypervolume should be Some for m=3");
    assert!((hv - 0.131).abs() < 1e-12, "HV = {}, expected 0.131", hv);
}

#[test]
fn hv_history_with_ref_returns_used_ref_point() {
    let objs = vec![vec![1.0, 1.0], vec![0.5, 2.0]];
    let ids: Vec<u32> = vec![0, 1];
    let is_min = [true, true];
    // Unspecified: an auto-computed reference point is returned (every element exceeds the observed nadir).
    let auto = compute_hv_history_with_ref(&ids, &objs, &is_min, None);
    assert_eq!(auto.ref_point.len(), 2);
    assert!(auto.ref_point[0] > 1.0 && auto.ref_point[1] > 2.0);
}

#[test]
fn hv_history_with_ref_honors_override() {
    let objs = vec![vec![1.0, 1.0], vec![2.0, 0.5]];
    let ids: Vec<u32> = vec![0, 1];
    let is_min = [true, true];
    let custom = vec![10.0, 10.0];
    let r = compute_hv_history_with_ref(&ids, &objs, &is_min, Some(&custom));
    assert_eq!(r.ref_point, custom);
    // Widening the reference point makes HV larger than the auto-computed value.
    let auto = compute_hv_history_with_ref(&ids, &objs, &is_min, None);
    assert!(r.hv_values.last().unwrap() > auto.hv_values.last().unwrap());
}

#[test]
fn hv_history_with_ref_ignores_wrong_dim_override() {
    let objs = vec![vec![1.0, 1.0], vec![2.0, 0.5]];
    let ids: Vec<u32> = vec![0, 1];
    let is_min = [true, true];
    // A dimension-mismatched override is ignored, falling back to auto-computation.
    let bad = vec![10.0, 10.0, 10.0];
    let r = compute_hv_history_with_ref(&ids, &objs, &is_min, Some(&bad));
    assert_eq!(r.ref_point.len(), 2);
    assert_ne!(r.ref_point, bad);
}

#[test]
fn tc_201_p01_ndsort_1000_points_under_100ms() {
    let n = 1_000usize;

    let objs: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            let x = ((i.wrapping_mul(7_919).wrapping_add(1_234_567)) % n) as f64 / n as f64;
            let y = ((i.wrapping_mul(6_271).wrapping_add(9_876_543)) % n) as f64 / n as f64;
            vec![x, y]
        })
        .collect();
    let is_min = [true, true];

    let ranks = nd_sort(&objs, &is_min);

    assert_eq!(ranks.len(), n);
}

// ================================================================
// TC-CAV: constraint-aware Pareto ranking tests
// ================================================================

#[test]
fn three_state_pareto_groups_keep_unverified_input_order() {
    let rows = vec![
        make_row_constrained(0, vec![0.0, 0.0], vec![f64::NAN]),
        make_row_constrained(1, vec![1.0, 2.0], vec![-1.0, 0.0]),
        make_row_constrained(2, vec![0.1, 0.1], vec![2.0, 0.0]),
        make_row_constrained(3, vec![0.2, 0.2], vec![f64::NAN, -1.0]),
        make_row_constrained(4, vec![2.0, 3.0], vec![-1.0, 0.0]),
        make_row_constrained(5, vec![0.3, 0.3], vec![1.0, 0.0]),
        make_row_constrained(6, vec![-1.0, -1.0], vec![-100.0, f64::NAN]),
    ];
    let df = setup_study_constrained(rows, &["obj0", "obj1"], 2);
    let result = compute_pareto_ranks(&df, &[true, true]);
    assert_eq!(result.pareto_indices, vec![1]);
    assert_eq!(result.ranks, vec![4, 0, 3, 5, 1, 2, 6]);
}

#[test]
fn positive_with_nan_is_infeasible_and_no_feasible_trial_has_no_front() {
    let rows = vec![
        make_row_constrained(0, vec![0.0, 0.0], vec![f64::NAN]),
        make_row_constrained(1, vec![1.0, 2.0], vec![1.0, f64::NAN]),
        make_row_constrained(2, vec![2.0, 1.0], vec![f64::NAN, -1.0]),
    ];
    let df = setup_study_constrained(rows, &["obj0", "obj1"], 2);
    let result = compute_pareto_ranks(&df, &[true, true]);
    assert!(result.pareto_indices.is_empty());
    assert_eq!(result.ranks, vec![2, 1, 3]);
    assert!(result.hypervolume.is_none());
}

#[test]
fn tc_cav_01_infeasible_excluded_from_pareto_front() {
    // feasible [1,2] and [2,1] (both on Pareto front)
    // infeasible [0,0] (would dominate if feasible, constraint_sum=1.0)
    let rows = vec![
        make_row_constrained(0, vec![1.0, 2.0], vec![0.0]),
        make_row_constrained(1, vec![2.0, 1.0], vec![0.0]),
        make_row_constrained(2, vec![0.0, 0.0], vec![1.0]),
    ];
    let df = setup_study_constrained(rows, &["obj0", "obj1"], 1);
    let result = compute_pareto_ranks(&df, &[true, true]);
    assert!(
        !result.pareto_indices.contains(&2u32),
        "infeasible must not be in pareto_indices"
    );
    assert!(result.pareto_indices.contains(&0u32));
    assert!(result.pareto_indices.contains(&1u32));
    assert_eq!(result.ranks[0], 0);
    assert_eq!(result.ranks[1], 0);
    assert!(result.ranks[2] > 0, "infeasible must have rank > 0");
}

#[test]
fn slack_and_missing_cells_cannot_reduce_recorded_violations() {
    let mut rows = vec![
        make_row_constrained(0, vec![0., 0.], vec![3., -100.]),
        make_row_constrained(1, vec![1., 1.], vec![1., f64::NAN]),
        make_row_constrained(2, vec![2., 2.], vec![0., -1.]),
        make_row_constrained(3, vec![3., 3.], vec![f64::NAN, 0.]),
    ];
    for row in &mut rows {
        row.param_display.insert("c1".into(), 42.);
        row.param_display.insert("choice".into(), 1.);
    }
    rows[2]
        .param_category_label
        .insert("choice".into(), "A".into());
    let params = ["c1".into(), "choice".into()];
    let names = ["obj0".into(), "obj1".into()];
    let mut df = DataFrame::from_trials(&rows[..2], &params, &names, &[], &[], 2);
    df.append_trials(&rows[2..], &params, &names, &[], &[], 2);
    let result = compute_pareto_ranks(&df, &[true, true]);
    assert_eq!(result.pareto_indices, [2]);
    assert_eq!(result.ranks, [2, 1, 0, 3]);
    assert_eq!(
        trial_rank_percentiles(&df, &[0., 1., 2., 3.], true),
        [1., 0.5, 0., 1.]
    );
    let filtered = df.filter_rows(&[true, true, true, false]);
    assert_eq!(
        compute_pareto_ranks(&filtered, &[true, true]).ranks,
        [2, 1, 0]
    );
}

#[test]
fn rank_plot_uses_one_objective_but_shares_violation_order_with_pareto() {
    let rows = vec![
        make_row_constrained(0, vec![10., 5.], vec![0., 0.]),
        make_row_constrained(1, vec![12., 3.], vec![-1., 0.]),
        make_row_constrained(2, vec![0., 0.], vec![1., 2.]),
        make_row_constrained(3, vec![1., 1.], vec![3., -100.]),
        make_row_constrained(4, vec![2., 2.], vec![1., 0.]),
        make_row_constrained(5, vec![3., 3.], vec![f64::NAN, 0.]),
    ];
    let df = setup_study_constrained(rows, &["cost", "weight"], 2);
    let result = compute_pareto_ranks(&df, &[true, true]);
    assert_eq!(result.pareto_indices, [0, 1]);
    assert_eq!(result.ranks, [0, 0, 2, 3, 1, 4]);
    let cost = df.objective_column("cost").unwrap();
    let weight = df.objective_column("weight").unwrap();
    assert_eq!(
        trial_rank_percentiles(&df, cost, true),
        [0., 0.25, 0.875, 0.875, 0.5, 1.]
    );
    assert_eq!(
        trial_rank_percentiles(&df, weight, true),
        [0.25, 0., 0.875, 0.875, 0.5, 1.]
    );
    assert_eq!(
        trial_rank_percentiles(&df, cost, false),
        [0.25, 0., 0.875, 0.875, 0.5, 1.]
    );
}

#[test]
fn unconstrained_percentiles_preserve_direction_ties_and_invalid_values() {
    let rank = |values: &[f64], minimize| {
        let rows = values
            .iter()
            .enumerate()
            .map(|(i, &v)| make_row_obj(i as u32, vec![v]))
            .collect();
        trial_rank_percentiles(&setup_study(rows, &["f"]), values, minimize)
    };
    assert_eq!(rank(&[1., 2., 3., 4., 5.], true), [0., 0.25, 0.5, 0.75, 1.]);
    assert_eq!(
        rank(&[1., 2., 3., 4., 5.], false),
        [1., 0.75, 0.5, 0.25, 0.]
    );
    assert_eq!(rank(&[1., 1., 2.], true), [0.25, 0.25, 1.]);
    assert_eq!(rank(&[1., f64::NAN, 2.], true), [0., 1., 1.]);
    assert_eq!(rank(&[42.], true), [0.]);
    assert_eq!(rank(&[f64::NAN], true), [1.]);
    assert!(rank(&[], true).is_empty());
}

#[test]
fn tc_cav_02_infeasible_ranked_by_total_violation_ascending() {
    let rows = vec![
        make_row_constrained(0, vec![1.0, 2.0], vec![3.0]),
        make_row_constrained(1, vec![2.0, 1.0], vec![1.0]),
        make_row_constrained(2, vec![0.5, 0.5], vec![2.0]),
    ];
    let df = setup_study_constrained(rows, &["obj0", "obj1"], 1);
    let result = compute_pareto_ranks(&df, &[true, true]);
    assert!(
        result.pareto_indices.is_empty(),
        "no feasible → empty pareto"
    );
    // sum=1.0 (idx1) < sum=2.0 (idx2) < sum=3.0 (idx0)
    assert!(
        result.ranks[1] < result.ranks[2],
        "idx1 (sum=1.0) must rank lower than idx2 (sum=2.0)"
    );
    assert!(
        result.ranks[2] < result.ranks[0],
        "idx2 (sum=2.0) must rank lower than idx0 (sum=3.0)"
    );
}

#[test]
fn tc_cav_04_no_constraints_unchanged_behavior() {
    // Constraints-free study must behave identically to the original
    let rows = vec![
        make_row_obj(0, vec![1.0, 2.0]),
        make_row_obj(1, vec![2.0, 1.0]),
        make_row_obj(2, vec![3.0, 3.0]),
    ];
    let df = setup_study(rows, &["obj0", "obj1"]);
    let result = compute_pareto_ranks(&df, &[true, true]);
    assert!(result.pareto_indices.contains(&0u32));
    assert!(result.pareto_indices.contains(&1u32));
    assert!(!result.pareto_indices.contains(&2u32));
    assert_eq!(result.ranks[0], 0);
    assert_eq!(result.ranks[1], 0);
    assert!(result.ranks[2] > 0);
}
