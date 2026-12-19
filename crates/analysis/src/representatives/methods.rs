use super::{Method, Space};
use rayon::prelude::*;

pub(super) fn choose(
    space: &Space<'_>,
    fixed: usize,
    target: &[usize],
    count: usize,
    method: Method,
) -> Result<Vec<usize>, String> {
    if count == space.len {
        return Ok((0..count).collect());
    }
    let mut chosen: Vec<_> = (0..fixed).collect();
    let mut remaining: Vec<_> = (fixed..space.len).collect();
    match method {
        Method::MaxMin | Method::KMedoids => {
            let mut nearest = vec![1.0_f64; space.len];
            let mut processed = 0;
            while chosen.len() < count {
                for &j in &chosen[processed..] {
                    for &i in &remaining {
                        nearest[i] = nearest[i].min(space.distance(i, j));
                    }
                }
                processed = chosen.len();
                let i = best(&remaining, |i| {
                    if chosen.is_empty() {
                        space.distance(i, 0)
                    } else {
                        nearest[i]
                    }
                });
                chosen.push(remaining.remove(i));
            }
            if method == Method::KMedoids {
                refine_medoids(space, fixed, &mut chosen);
            }
        }
        Method::FacilityLocation => {
            let mut nearest = vec![1.0_f64; space.len];
            let mut processed = 0;
            while chosen.len() < count {
                for &j in &chosen[processed..] {
                    for &i in target {
                        nearest[i] = nearest[i].min(space.distance(i, j));
                    }
                }
                processed = chosen.len();
                let gains: Vec<f64> = remaining
                    .par_iter()
                    .map(|&j| {
                        target
                            .iter()
                            .map(|&i| (nearest[i] - space.distance(i, j)).max(0.0))
                            .sum()
                    })
                    .collect();
                let i = (0..gains.len())
                    .min_by(|&a, &b| gains[b].total_cmp(&gains[a]))
                    .unwrap();
                chosen.push(remaining.remove(i));
            }
        }
        Method::Dpp => dpp(space, count, &mut chosen, remaining)?,
        Method::ProtoDash => proto_dash(space, target, count, &mut chosen, remaining),
    }
    Ok(chosen)
}

fn best(indices: &[usize], score: impl Fn(usize) -> f64) -> usize {
    indices
        .iter()
        .map(|&i| score(i))
        .enumerate()
        .min_by(|a, b| b.1.total_cmp(&a.1))
        .unwrap()
        .0
}

fn refine_medoids(space: &Space<'_>, fixed: usize, chosen: &mut [usize]) {
    for _ in 0..100 {
        let mut groups: Vec<_> = chosen.iter().map(|&i| vec![i]).collect();
        for i in fixed..space.len {
            if !chosen.contains(&i) {
                let group = best(chosen, |j| -space.distance(i, j));
                groups[group].push(i);
            }
        }
        let mut changed = false;
        for (center, group) in chosen.iter_mut().zip(groups).skip(fixed) {
            let index = best(&group, |j| {
                -group.iter().map(|&i| space.distance(i, j)).sum::<f64>()
            });
            changed |= *center != group[index];
            *center = group[index];
        }
        if !changed {
            break;
        }
    }
}

// Greedy fixed-size MAP via incremental Cholesky (Chen et al., 2018).
// A diagonal nugget keeps identical designs, including duplicate pins, admissible.
fn dpp(
    space: &Space<'_>,
    count: usize,
    chosen: &mut Vec<usize>,
    mut remaining: Vec<usize>,
) -> Result<(), String> {
    let mut residual = vec![1.0_f64 + 1e-10; space.len];
    let mut basis: Vec<Vec<f64>> = Vec::new();
    for step in 0..count {
        if step == chosen.len() {
            let i = best(&remaining, |i| residual[i]);
            chosen.push(remaining.remove(i));
        }
        if step + 1 == count {
            break;
        }
        let pivot = chosen[step];
        let root = residual[pivot].sqrt();
        let mut column = Vec::new();
        column
            .try_reserve_exact(space.len)
            .map_err(|_| "Insufficient memory for DPP. Reduce the requested count.")?;
        for (i, value) in residual.iter_mut().enumerate() {
            let dot: f64 = basis.iter().map(|v| v[pivot] * v[i]).sum();
            let x = (space.kernel(pivot, i) - dot) / root;
            *value = (*value - x * x).max(1e-10);
            column.push(x);
        }
        basis.push(column);
    }
    Ok(())
}

fn proto_dash(
    space: &Space<'_>,
    target: &[usize],
    count: usize,
    chosen: &mut Vec<usize>,
    mut remaining: Vec<usize>,
) {
    let mean: Vec<_> = (0..space.len)
        .into_par_iter()
        .map(|i| target.iter().map(|&j| space.kernel(i, j)).sum::<f64>() / target.len() as f64)
        .collect();
    let mut weights = vec![0.0; chosen.len()];
    while chosen.len() < count {
        let gram: Vec<Vec<_>> = chosen
            .iter()
            .map(|&i| chosen.iter().map(|&j| space.kernel(i, j)).collect())
            .collect();
        // Unit kernel diagonal makes each nonnegative coordinate update exact.
        for _ in 0..1000 {
            let mut delta = 0.0_f64;
            for (i, &row) in chosen.iter().enumerate() {
                let gradient = mean[row]
                    - gram[i]
                        .iter()
                        .zip(&weights)
                        .map(|(k, w)| k * w)
                        .sum::<f64>();
                let next = (weights[i] + gradient).max(0.0);
                delta = delta.max((next - weights[i]).abs());
                weights[i] = next;
            }
            if delta < 1e-9 {
                break;
            }
        }
        let index = best(&remaining, |i| {
            mean[i]
                - chosen
                    .iter()
                    .zip(&weights)
                    .map(|(&j, w)| space.kernel(i, j) * w)
                    .sum::<f64>()
        });
        chosen.push(remaining.remove(index));
        weights.push(0.0);
    }
}
