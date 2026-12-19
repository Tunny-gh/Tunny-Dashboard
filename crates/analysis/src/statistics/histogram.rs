use super::boxplot::quantile;

/// Number of bins in a histogram.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinRule {
    /// `ceil(log2(n)) + 1`
    Sturges,
    /// Bin width `h = 3.49 * sigma * n^(-1/3)` (sigma: sample std, n-1).
    Scott,
    /// Bin width `h = 2 * IQR * n^(-1/3)`.
    FreedmanDiaconis,
    /// Explicit bin count (0 is treated as 1).
    Manual(usize),
}

/// Histogram bin edges and counts.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Histogram {
    /// Bin boundaries, ascending, `len() == counts.len() + 1`.
    pub bin_edges: Vec<f64>,
    pub counts: Vec<usize>,
    /// Number of finite values that went into the histogram.
    pub n: usize,
}

const MIN_BINS: usize = 1;
const MAX_BINS: usize = 200;

/// Compute a histogram over `values` using the given bin rule.
///
/// Non-finite values (NaN/Inf) are excluded before computing. Returns `None`
/// if no finite values remain. Constant data (min == max) collapses to a
/// single bin. Bin counts derived from width-based rules ([`BinRule::Scott`],
/// [`BinRule::FreedmanDiaconis`]) fall back to [`BinRule::Sturges`] when the
/// computed width is non-positive or non-finite. The final bin includes its
/// right edge (matches `numpy.histogram`, which is half-open except for the
/// last bin). Bin count is always clamped to `1..=200`.
pub fn compute_histogram(values: &[f64], rule: BinRule) -> Option<Histogram> {
    let finite: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    let n = finite.len();
    let (min, max) = range(finite.iter().copied())?;

    if min == max {
        return Some(Histogram {
            bin_edges: vec![min, min],
            counts: vec![n],
            n,
        });
    }

    let bins = bin_count(&finite, min, max, rule).clamp(MIN_BINS, MAX_BINS);

    let bin_edges = edges(min, max, bins);
    let counts = count_bins(finite.into_iter(), &bin_edges);
    Some(Histogram {
        bin_edges,
        counts,
        n,
    })
}

/// Return exactly the requested number of bins, ignoring non-finite values.
/// Empty data leaves all bins empty. A span below machine epsilon puts
/// all observations in the center bin, keeping constant columns aligned.
pub fn fixed_bin_counts(values: &[f64], bins: usize) -> Vec<usize> {
    if bins == 0 {
        return Vec::new();
    }
    let finite = values.iter().copied().filter(|v| v.is_finite());
    let Some((min, max)) = range(finite.clone()) else {
        return vec![0; bins];
    };
    if (max - min).abs() < f64::EPSILON {
        let mut counts = vec![0; bins];
        counts[bins / 2] = finite.count();
        return counts;
    }
    count_bins(finite, &edges(min, max, bins))
}

fn range(mut values: impl Iterator<Item = f64>) -> Option<(f64, f64)> {
    let first = values.next()?;
    Some(values.fold((first, first), |(min, max), v| (min.min(v), max.max(v))))
}

fn edges(min: f64, max: f64, bins: usize) -> Vec<f64> {
    let mut edges = Vec::with_capacity(bins + 1);
    edges.push(min);
    for i in 1..bins {
        let offset = (max - min) * i as f64;
        edges.push(if offset.is_finite() {
            min + offset / bins as f64
        } else {
            // Finite endpoints can still overflow when subtracted or scaled.
            let centered = (2.0 * i as f64 - bins as f64) / bins as f64;
            let half_span = max * 0.5 - min * 0.5;
            min.midpoint(max) + half_span * centered
        });
    }
    edges.push(max);
    edges
}

fn count_bins(values: impl Iterator<Item = f64>, edges: &[f64]) -> Vec<usize> {
    let mut counts = vec![0; edges.len() - 1];
    let interior = &edges[1..edges.len() - 1];
    for value in values {
        // A rounded bin width can disagree with the reported edges.
        counts[interior.partition_point(|&edge| edge <= value)] += 1;
    }
    counts
}

fn bin_count(finite: &[f64], min: f64, max: f64, rule: BinRule) -> usize {
    let n = finite.len();
    match rule {
        BinRule::Sturges => sturges_bins(n),
        BinRule::Manual(k) => {
            if k == 0 {
                1
            } else {
                k
            }
        }
        BinRule::Scott => {
            let sigma = sample_std(finite);
            let h = 3.49 * sigma * (n as f64).powf(-1.0 / 3.0);
            width_based_bins(min, max, h).unwrap_or_else(|| sturges_bins(n))
        }
        BinRule::FreedmanDiaconis => {
            let mut sorted = finite.to_vec();
            sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let iqr = quantile(&sorted, 0.75) - quantile(&sorted, 0.25);
            let h = 2.0 * iqr * (n as f64).powf(-1.0 / 3.0);
            width_based_bins(min, max, h).unwrap_or_else(|| sturges_bins(n))
        }
    }
}

/// Bin count via Sturges' formula: `ceil(log2(n)) + 1` (minimum 1).
///
/// Exposed crate-internally so `report::builder` can reuse it when deciding its bin count
/// (with its own additional cap); previously the same implementation was duplicated there.
pub(crate) fn sturges_bins(n: usize) -> usize {
    (((n as f64).log2().ceil() as i64) + 1).max(1) as usize
}

fn width_based_bins(min: f64, max: f64, h: f64) -> Option<usize> {
    if !h.is_finite() || h <= 0.0 {
        return None;
    }
    let bins = ((max - min) / h).ceil();
    if !bins.is_finite() || bins < 1.0 {
        return None;
    }
    Some(bins as usize)
}

fn sample_std(values: &[f64]) -> f64 {
    let n = values.len();
    if n < 2 {
        return 0.0;
    }
    let nf = n as f64;
    let mean = values.iter().sum::<f64>() / nf;
    let var = values.iter().map(|&v| (v - mean).powi(2)).sum::<f64>() / (nf - 1.0);
    var.sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_bin_counts_preserve_requested_length() {
        let data = vec![0.0, 0.5, 1.0, 1.5, 2.0];
        let bins = fixed_bin_counts(&data, 5);
        assert_eq!(bins.len(), 5);
        let total: usize = bins.iter().sum();
        assert_eq!(total, data.len());
        assert_eq!(bins, vec![1, 1, 1, 1, 1]);
        let bins = fixed_bin_counts(&[], 5);
        assert_eq!(bins.len(), 5);
        assert!(bins.iter().all(|&b| b == 0));
        for data in [
            &[][..],
            &[0.0, 1.0][..],
            &[5.0, 5.0][..],
            &[0.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY][..],
            &[f64::NAN, f64::INFINITY, f64::NEG_INFINITY][..],
        ] {
            assert_eq!(fixed_bin_counts(data, 0), Vec::<usize>::new());
        }
    }

    #[test]
    fn fixed_bin_counts_extreme_asymmetric_intermediates() {
        assert_eq!(
            fixed_bin_counts(&[-f64::MAX, f64::MAX], 4),
            vec![1, 0, 0, 1]
        );
        let data = [-1.0, -0.5, -0.125, 0.0, 0.25, 0.5].map(|v| v * f64::MAX);
        assert_eq!(fixed_bin_counts(&data, 4), vec![1, 1, 2, 2]);
        let reflected = data.map(|v| -v);
        assert_eq!(fixed_bin_counts(&reflected, 4), vec![2, 2, 1, 1]);
    }

    #[test]
    fn fixed_bin_counts_extreme_mixed_counts() {
        let data = [
            -f64::MAX,
            -f64::MAX,
            -0.75 * f64::MAX,
            -0.25 * f64::MAX,
            0.0,
            0.25 * f64::MAX,
            0.75 * f64::MAX,
            f64::MAX,
            f64::MAX,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ];
        for expected in [
            vec![9],
            vec![4, 5],
            vec![3, 3, 3],
            vec![3, 1, 2, 3],
            vec![2, 1, 0, 1, 1, 1, 0, 3],
        ] {
            let bins = fixed_bin_counts(&data, expected.len());
            assert_eq!(bins.iter().sum::<usize>(), 9);
            assert_eq!(bins, expected);
        }
        assert!(fixed_bin_counts(&data, 0).is_empty());
    }

    #[test]
    fn fixed_bin_counts_near_constant_with_nonfinite() {
        let data = [0.0, f64::EPSILON / 2.0, f64::NAN, f64::INFINITY];
        assert_eq!(fixed_bin_counts(&data, 4), vec![0, 0, 2, 0]);
        let data = vec![5.0; 10];
        let bins = fixed_bin_counts(&data, 4);
        let total: usize = bins.iter().sum();
        assert_eq!(total, 10);
        assert_eq!(bins, vec![0, 0, 10, 0]);
        let data = [5.0, f64::NAN, 5.0, f64::INFINITY, f64::NEG_INFINITY];
        assert_eq!(fixed_bin_counts(&data, 4), vec![0, 0, 2, 0]);
        assert_eq!(fixed_bin_counts(&[5.0, f64::NAN], 5), vec![0, 0, 1, 0, 0]);
    }

    #[test]
    fn fixed_bin_counts_mixed_finite_and_nonfinite() {
        let data = [f64::NAN, -2.0, 0.0, f64::INFINITY, 2.0, f64::NEG_INFINITY];
        assert_eq!(fixed_bin_counts(&data, 4), vec![1, 0, 1, 1]);
        assert_eq!(fixed_bin_counts(&[0.0, 1.0, f64::NAN], 4), vec![1, 0, 0, 1]);
    }

    #[test]
    fn fixed_bin_counts_all_nonfinite() {
        let data = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
        assert_eq!(fixed_bin_counts(&data, 4), vec![0; 4]);
        assert_eq!(fixed_bin_counts(&[f64::NAN, f64::NAN], 4), vec![0; 4]);
    }

    #[test]
    fn extreme_ranges_have_finite_edges_and_consistent_counts() {
        for values in [[-f64::MAX, 0.0, f64::MAX], [0.0, f64::MAX / 2.0, f64::MAX]] {
            let hist = compute_histogram(&values, BinRule::Manual(4)).unwrap();
            assert!(hist.bin_edges.iter().all(|edge| edge.is_finite()));
            assert!(hist.bin_edges.windows(2).all(|pair| pair[0] < pair[1]));
            assert_eq!(hist.counts, [1, 0, 1, 1]);
            assert_eq!(fixed_bin_counts(&values, 4), hist.counts);
        }
    }

    #[test]
    fn values_at_interior_edges_start_the_next_bin() {
        let hist = compute_histogram(&[0.0, 0.3, 1.0], BinRule::Manual(10)).unwrap();
        assert_eq!(hist.bin_edges[3], 0.3);
        assert_eq!(hist.counts[3], 1);
    }

    #[test]
    fn sturges_bin_count() {
        // n = 8 -> ceil(log2(8)) + 1 = 3 + 1 = 4
        let values: Vec<f64> = (0..8).map(|v| v as f64).collect();
        let hist = compute_histogram(&values, BinRule::Sturges).unwrap();
        assert_eq!(hist.counts.len(), 4);
        assert_eq!(hist.n, 8);
        assert_eq!(hist.counts.iter().sum::<usize>(), 8);
    }

    #[test]
    fn constant_data_single_bin() {
        let values = vec![5.0, 5.0, 5.0];
        let hist = compute_histogram(&values, BinRule::Sturges).unwrap();
        assert_eq!(hist.bin_edges, vec![5.0, 5.0]);
        assert_eq!(hist.counts, vec![3]);
        assert_eq!(hist.n, 3);
    }

    #[test]
    fn excludes_non_finite_values() {
        let values = vec![1.0, 2.0, f64::NAN, f64::INFINITY, 3.0];
        let hist = compute_histogram(&values, BinRule::Manual(3)).unwrap();
        assert_eq!(hist.n, 3);
        assert_eq!(hist.counts.iter().sum::<usize>(), 3);
    }

    #[test]
    fn last_bin_is_right_closed() {
        let values = vec![0.0, 1.0, 2.0, 3.0, 4.0];
        let hist = compute_histogram(&values, BinRule::Manual(4)).unwrap();
        // edges: 0,1,2,3,4 -> value 4.0 (== max) should land in the last bin.
        assert_eq!(hist.counts.iter().sum::<usize>(), 5);
        assert_eq!(*hist.counts.last().unwrap(), 2); // values 3.0 and 4.0
    }

    #[test]
    fn freedman_diaconis_falls_back_to_sturges_when_iqr_zero() {
        // Many repeated values collapse IQR to 0, so FD must fall back.
        let values = vec![1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 10.0];
        let fd = compute_histogram(&values, BinRule::FreedmanDiaconis).unwrap();
        let sturges = compute_histogram(&values, BinRule::Sturges).unwrap();
        assert_eq!(fd.counts.len(), sturges.counts.len());
    }

    #[test]
    fn empty_or_all_non_finite_returns_none() {
        assert!(compute_histogram(&[], BinRule::Sturges).is_none());
        assert!(compute_histogram(&[f64::NAN, f64::INFINITY], BinRule::Sturges).is_none());
    }

    #[test]
    fn manual_zero_treated_as_one() {
        let values = vec![1.0, 2.0, 3.0];
        let hist = compute_histogram(&values, BinRule::Manual(0)).unwrap();
        assert_eq!(hist.counts.len(), 1);
    }

    #[test]
    fn bin_count_clamped_to_200() {
        let values = vec![1.0, 2.0];
        let hist = compute_histogram(&values, BinRule::Manual(10_000)).unwrap();
        assert_eq!(hist.counts.len(), 200);
    }
}
