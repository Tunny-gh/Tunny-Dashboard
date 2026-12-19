use crate::preparation::ObjectiveData;
use crate::results::{
    expand_rows, McdmMethod, McdmResult, PrometheeResult, TopsisResult, VikorResult,
};

/// Rank prepared alternatives. Ranked and compromise indices refer to projection
/// rows. Unselected rows have zero scores and do not appear in the ranking.
pub fn rank_trials(
    data: &ObjectiveData,
    method: McdmMethod,
    weights: &[f64],
    v: f64,
) -> Result<McdmResult, String> {
    let start = std::time::Instant::now();
    let n = data.rows.len();
    let m = data.names.len();
    let expand =
        |scores: Vec<f64>| expand_rows(&data.rows, data.total_rows, scores.into_iter(), 0.0);
    let ranking = |indices: Vec<u32>| {
        indices
            .into_iter()
            .map(|i| data.rows[i as usize] as u32)
            .collect()
    };

    match method {
        McdmMethod::Topsis => {
            let r = super::topsis::compute_topsis(&data.values, n, m, weights, &data.minimize)
                .map_err(|e| format!("TOPSIS computation failed: {e}"))?;
            Ok(McdmResult::Topsis(TopsisResult {
                scores: expand(r.scores)?,
                ranked_indices: ranking(r.ranked_indices),
                duration_ms: start.elapsed().as_secs_f64() * 1000.0,
            }))
        }
        McdmMethod::Vikor => {
            let r = super::vikor::compute_vikor(&data.values, n, m, weights, &data.minimize, v)
                .map_err(|e| format!("VIKOR computation failed: {e}"))?;
            Ok(McdmResult::Vikor(VikorResult {
                s_values: expand(r.s_values)?,
                r_values: expand(r.r_values)?,
                q_values: expand(r.q_values)?,
                display_scores: expand(r.display_scores)?,
                ranked_indices: ranking(r.ranked_indices),
                compromise_indices: r
                    .compromise_indices
                    .into_iter()
                    .map(|i| data.rows[i])
                    .collect(),
                duration_ms: start.elapsed().as_secs_f64() * 1000.0,
            }))
        }
        McdmMethod::PrometheeI | McdmMethod::PrometheeII => {
            let r =
                super::promethee::compute_promethee(&data.values, n, m, weights, &data.minimize)
                    .map_err(|e| format!("PROMETHEE computation failed: {e}"))?;
            let result = PrometheeResult {
                phi_plus: expand(r.phi_plus)?,
                phi_minus: expand(r.phi_minus)?,
                phi_net: expand(r.phi_net)?,
                ranked_indices_i: ranking(r.ranked_indices_i),
                ranked_indices_ii: ranking(r.ranked_indices_ii),
                incomparable_counts: expand_rows(
                    &data.rows,
                    data.total_rows,
                    r.incomparable_counts.into_iter(),
                    0,
                )?,
                duration_ms: r.duration_ms,
            };
            Ok(if method == McdmMethod::PrometheeI {
                McdmResult::PrometheeI(result)
            } else {
                McdmResult::PrometheeII(result)
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rankings_and_scores_refer_to_original_rows_across_gaps() {
        let data = ObjectiveData {
            values: vec![5.0, 1.0, 3.0],
            names: vec!["cost".into()],
            minimize: vec![true],
            rows: vec![1, 3, 6],
            total_rows: 8,
        };
        for &method in McdmMethod::all() {
            let result = rank_trials(&data, method, &[1.0], 0.5).unwrap();
            assert_eq!(result.ranked_indices(), [3, 6, 1], "{method:?}");
            let scores = result.primary_scores();
            assert_eq!(scores.len(), 8);
            assert!(scores[3] > scores[6] && scores[6] > scores[1]);
            for row in [0, 2, 4, 5, 7] {
                assert_eq!(scores[row], 0.0);
            }
            if let McdmResult::Vikor(r) = result {
                assert_eq!(r.compromise_indices[0], 3);
            }
        }
    }
}
