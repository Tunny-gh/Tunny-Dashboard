use rayon::prelude::*;

use super::helpers::{compute_ref_point, normalize_objectives};
use super::hypervolume::hypervolume_nd;
use super::types::ParetoResult;

/// Non-dominated Sorting (FNDS: Fast Non-dominated Sort).
///
/// Assigns a Pareto rank to each trial (0 = non-dominated front, 1 = the
/// front after removing rank 0, and so on). Maximize objectives are
/// sign-flipped to unify everything as minimization; rows containing NaN or
/// with a mismatched number of objectives are excluded from domination
/// checks and given the worst rank (max rank + 1). For single-objective
/// input (m <= 1), every row gets rank 0. Two objectives use a sorted sweep.
/// With more objectives, pairwise domination checks are parallelized with rayon.
pub fn nd_sort(objectives: &[Vec<f64>], is_minimize: &[bool]) -> Vec<u32> {
    let n = objectives.len();
    if n == 0 {
        return vec![];
    }
    let m = objectives[0].len();
    if m == 0 {
        return vec![0u32; n];
    }
    if m == 1 {
        return vec![0u32; n];
    }

    // Rows with fewer than m objectives (ragged input) are treated as NaN
    // rows and excluded from domination checks. Without this, indexing
    // norm_flat[i*m..(i+1)*m] downstream would go out of bounds and panic.
    let nan_mask: Vec<bool> = objectives
        .iter()
        .map(|obj| obj.len() < m || obj.iter().any(|v| v.is_nan()))
        .collect();

    let signs: Vec<f64> = (0..m)
        .map(|j| {
            if is_minimize.get(j).copied().unwrap_or(true) {
                1.0
            } else {
                -1.0
            }
        })
        .collect();
    if m == 2 {
        return nd_sort_2d(objectives, &signs, &nan_mask);
    }

    // Flatten each row to exactly m elements (padding any shortfall with NaN).
    let mut norm_flat: Vec<f64> = Vec::with_capacity(n * m);
    for obj in objectives {
        for (j, &sign) in signs.iter().enumerate() {
            let v = obj.get(j).copied().unwrap_or(f64::NAN);
            norm_flat.push(sign * v);
        }
    }

    let mut ranks = vec![0u32; n];
    let init_cap = (n / 4).clamp(4, 128);

    // Parallel phase: for each i, compute domination relations against j > i in parallel.
    // pair_results[i] = (list of j dominated by i, list of j that dominate i)
    let pair_results: Vec<(Vec<usize>, Vec<usize>)> = (0..n)
        .into_par_iter()
        .map(|i| {
            if nan_mask[i] {
                return (vec![], vec![]);
            }
            let oi = &norm_flat[i * m..(i + 1) * m];
            let mut i_dom_j = Vec::new();
            let mut j_dom_i = Vec::new();
            for j in (i + 1)..n {
                if nan_mask[j] {
                    continue;
                }
                let oj = &norm_flat[j * m..(j + 1) * m];
                // NOTE: This domination check intentionally duplicates
                // helpers::dominates_minimized. This is a hot loop, and a
                // single pass can determine both directions at once
                // ("i dominates j" / "j dominates i") — calling the shared
                // helper twice would double the number of scans — so an
                // inline implementation is kept here for performance.
                let mut i_better = false;
                let mut j_better = false;
                for k in 0..m {
                    if oi[k] < oj[k] {
                        i_better = true;
                    } else if oi[k] > oj[k] {
                        j_better = true;
                    }
                }
                if i_better && !j_better {
                    i_dom_j.push(j);
                } else if j_better && !i_better {
                    j_dom_i.push(j);
                }
            }
            (i_dom_j, j_dom_i)
        })
        .collect();

    // Aggregation phase: build dominates_list and domination_count in O(n + edges)
    let mut domination_count = vec![0u32; n];
    let mut dominates_list: Vec<Vec<usize>> =
        (0..n).map(|_| Vec::with_capacity(init_cap)).collect();

    for (i, (i_dom_j, j_dom_i)) in pair_results.into_iter().enumerate() {
        for j in i_dom_j {
            dominates_list[i].push(j);
            domination_count[j] += 1;
        }
        // j_dom_i: j > i and j dominates i -> add i to dominates_list[j]
        for dom in j_dom_i {
            dominates_list[dom].push(i);
            domination_count[i] += 1;
        }
    }

    let mut current_front: Vec<usize> = (0..n)
        .filter(|&i| !nan_mask[i] && domination_count[i] == 0)
        .collect();
    let mut rank = 0u32;

    while !current_front.is_empty() {
        let mut next_front = Vec::new();
        for &i in &current_front {
            ranks[i] = rank;
            for &j in &dominates_list[i] {
                domination_count[j] -= 1;
                if domination_count[j] == 0 {
                    next_front.push(j);
                }
            }
        }
        current_front = next_front;
        rank += 1;
    }

    let max_rank = ranks.iter().max().copied().unwrap_or(0);
    for i in 0..n {
        if nan_mask[i] {
            ranks[i] = max_rank + 1;
        }
    }

    ranks
}

fn nd_sort_2d(objectives: &[Vec<f64>], signs: &[f64], nan_mask: &[bool]) -> Vec<u32> {
    let mut points: Vec<_> = objectives
        .iter()
        .enumerate()
        .filter(|(i, _)| !nan_mask[*i])
        .map(|(i, row)| ([signs[0] * row[0], signs[1] * row[1]], i))
        .collect();
    // All coordinates are non-NaN. Use numerical ordering so signed zeros tie.
    points.sort_unstable_by(|a, b| a.0.partial_cmp(&b.0).unwrap());

    let mut ranks = vec![0; objectives.len()];
    let mut tails = Vec::new();
    // Removing fronts assigns each point the length of its longest strict
    // dominance chain minus one. In sorted order, a chain only needs a
    // nondecreasing second coordinate. Identical points share a single step.
    for duplicates in points.chunk_by(|a, b| a.0 == b.0) {
        let y = duplicates[0].0[1];
        let rank = tails.partition_point(|&tail| tail <= y);
        if rank == tails.len() {
            tails.push(y);
        } else {
            tails[rank] = y;
        }
        for &(_, row) in duplicates {
            ranks[row] = rank as u32;
        }
    }
    for (rank, &invalid) in ranks.iter_mut().zip(nan_mask) {
        if invalid {
            *rank = tails.len().max(1) as u32;
        }
    }
    ranks
}

fn compute_hypervolume(
    pareto_indices: &[u32],
    objectives: &[Vec<f64>],
    is_minimize: &[bool],
    m: usize,
) -> Option<f64> {
    if m >= 2 && pareto_indices.len() >= 2 {
        let pareto_objs: Vec<Vec<f64>> = pareto_indices
            .iter()
            .map(|&i| objectives[i as usize].clone())
            .collect();
        let norm_pareto = normalize_objectives(&pareto_objs, is_minimize);
        let ref_pt = compute_ref_point(&norm_pareto, m);
        Some(hypervolume_nd(&norm_pareto, &ref_pt))
    } else {
        None
    }
}

#[derive(Default)]
struct ConstraintOrder {
    feasible: Vec<usize>,
    violations: Vec<(usize, f64)>,
    unverified: Vec<usize>,
}

fn constraint_order(
    df: &crate::dataframe::DataFrame,
    rows: impl IntoIterator<Item = usize>,
) -> ConstraintOrder {
    use crate::dataframe::FeasibilityState;
    let feasibility = df.feasibility();
    let mut order = ConstraintOrder::default();
    for row in rows {
        match feasibility.state(row) {
            FeasibilityState::Feasible => order.feasible.push(row),
            FeasibilityState::Infeasible => order.violations.push((row, df.total_violation(row))),
            FeasibilityState::Unverified => order.unverified.push(row),
        }
    }
    order.violations.sort_by(|a, b| a.1.total_cmp(&b.1));
    order
}

/// Pareto layers for the requested population, including animation prefixes.
/// Reserve rank zero for feasible trials even when the feasible set is empty.
pub fn pareto_ranks_for_rows(
    df: &crate::dataframe::DataFrame,
    objectives: &[Vec<f64>],
    is_minimize: &[bool],
    rows: impl IntoIterator<Item = usize>,
) -> impl Iterator<Item = (usize, u32)> {
    let ConstraintOrder {
        feasible,
        violations,
        unverified,
    } = constraint_order(df, rows);
    let values: Vec<_> = feasible
        .iter()
        .map(|&row| objectives[row].clone())
        .collect();
    let ranks = nd_sort(&values, is_minimize);
    let next = ranks.iter().max().copied().unwrap_or(0) + 1;
    let remaining = violations.into_iter().map(|(row, _)| row).chain(unverified);
    feasible.into_iter().zip(ranks).chain(remaining.zip(next..))
}

/// Rank Plot and CSV share the constraint order with Pareto layers. Only the
/// selected objective orders feasible rows. Equal scores share a percentile.
pub fn trial_rank_percentiles(
    df: &crate::dataframe::DataFrame,
    values: &[f64],
    minimize: bool,
) -> Vec<f64> {
    let rows = (0..values.len()).filter(|&row| values[row].is_finite());
    let order = constraint_order(df, rows);
    let mut feasible: Vec<_> = order
        .feasible
        .into_iter()
        .map(|row| (row, if minimize { values[row] } else { -values[row] }))
        .collect();
    feasible.sort_by(|a, b| a.1.total_cmp(&b.1));
    let count = feasible.len() + order.violations.len();
    let denominator = count.saturating_sub(1).max(1) as f64;
    let mut ranks = vec![1.0; values.len()];
    let mut start = 0;
    for group in [feasible, order.violations] {
        for ties in group.chunk_by(|a, b| a.1 == b.1) {
            let avg = start as f64 + (ties.len() - 1) as f64 / 2.0;
            for &(row, _) in ties {
                ranks[row] = avg / denominator;
            }
            start += ties.len();
        }
    }
    ranks
}

/// Computes the feasible Pareto front, ranks and hypervolume for the table.
pub fn compute_pareto_ranks(
    df: &crate::dataframe::DataFrame,
    is_minimize: &[bool],
) -> ParetoResult {
    compute_pareto_ranks_from_df(df, is_minimize)
}

/// Explicit table computation, also used by caller-owned analysis sessions.
pub fn compute_pareto_ranks_from_df(
    df: &crate::dataframe::DataFrame,
    is_minimize: &[bool],
) -> ParetoResult {
    let obj_names = df.objective_col_names();
    let m = obj_names.len();
    let n = df.row_count();
    if n == 0 || m == 0 {
        return ParetoResult {
            ranks: vec![],
            pareto_indices: vec![],
            hypervolume: None,
        };
    }

    let obj_cols: Vec<Option<&[f64]>> = obj_names
        .iter()
        .map(|name| df.get_numeric_column(name))
        .collect();

    let objectives: Vec<Vec<f64>> = (0..n)
        .map(|row| {
            obj_cols
                .iter()
                .map(|col| col.and_then(|c| c.get(row)).copied().unwrap_or(f64::NAN))
                .collect()
        })
        .collect();

    let ranks = if df.feasibility().has_constraints() {
        let mut ranks = vec![0; n];
        for (row, rank) in pareto_ranks_for_rows(df, &objectives, is_minimize, 0..n) {
            ranks[row] = rank;
        }
        ranks
    } else {
        nd_sort(&objectives, is_minimize)
    };
    let pareto_indices: Vec<_> = ranks
        .iter()
        .enumerate()
        .filter(|(_, rank)| **rank == 0)
        .map(|(row, _)| row as u32)
        .collect();

    let hypervolume = compute_hypervolume(&pareto_indices, &objectives, is_minimize, m);

    ParetoResult {
        ranks,
        pareto_indices,
        hypervolume,
    }
}
