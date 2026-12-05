//! Constraint history and summaries over recorded trials, including all-state metadata.
use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::ops::Range;
use tdashboard_study::{FeasibilityState, StudyData, TrialState};

pub type NormalizationScales = BTreeMap<String, f64>;

pub fn automatic_scales(study: &StudyData) -> NormalizationScales {
    let completed: Vec<_> = study
        .trials()
        .iter()
        .filter(|trial| trial.state == TrialState::Complete)
        .collect();
    let mut magnitudes = Vec::new();
    study
        .constraint_schema()
        .ids
        .iter()
        .map(|id| {
            magnitudes.clear();
            magnitudes.extend(
                completed
                    .iter()
                    .filter_map(|trial| trial.constraints.value(id))
                    .filter(|value| value.is_finite() && *value != 0.0)
                    .map(f64::abs),
            );
            let len = magnitudes.len();
            let scale = if len == 0 {
                1.0
            } else {
                let (lower, middle, _) = magnitudes.select_nth_unstable_by(len / 2, f64::total_cmp);
                if len.is_multiple_of(2) {
                    let lower = lower.iter().copied().max_by(f64::total_cmp).unwrap();
                    lower.midpoint(*middle)
                } else {
                    *middle
                }
            };
            (id.clone(), scale)
        })
        .collect()
}

pub fn effective_scales(
    automatic: &NormalizationScales,
    overrides: &NormalizationScales,
) -> NormalizationScales {
    automatic
        .iter()
        .map(|(id, &automatic)| {
            let scale = overrides
                .get(id)
                .copied()
                .filter(|value| value.is_finite() && *value > 0.0)
                .unwrap_or(automatic);
            (id.clone(), scale)
        })
        .collect()
}

#[derive(Clone, Copy)]
pub struct HistoryPoint {
    pub trial_id: u32,
    pub number: u32,
    pub value: f64,
    pub raw: f64,
}

pub fn history(
    study: &StudyData,
    constraint: Option<&str>,
    scales: Option<&NormalizationScales>,
) -> Vec<HistoryPoint> {
    let schema = study.constraint_schema();
    if schema.ids.is_empty() {
        return Vec::new();
    }
    let ids: Vec<_> = constraint.map_or_else(
        || schema.ids.iter().map(String::as_str).collect(),
        |id| vec![id],
    );
    let weights = ids
        .iter()
        .map(|id| {
            scales
                .map_or(Some(1.0), |scales| scales.get(*id).copied())
                .filter(|scale| scale.is_finite() && *scale > 0.0)
        })
        .collect::<Option<Vec<_>>>();
    let Some(weights) = weights else {
        return Vec::new();
    };
    let mut points: Vec<_> = study
        .trials()
        .iter()
        .filter(|trial| trial.state == TrialState::Complete)
        .filter_map(|trial| {
            let mut raw = 0.0;
            let mut value = 0.0;
            for (&id, &weight) in ids.iter().zip(&weights) {
                let recorded = trial
                    .constraints
                    .value(id)
                    .filter(|value| value.is_finite())?;
                let contribution = if constraint.is_some() {
                    recorded
                } else {
                    recorded.max(0.0)
                };
                raw += contribution;
                let scaled = contribution / weight;
                // Preserve the side of the feasibility boundary when division underflows.
                value += if scaled == 0.0 && contribution != 0.0 {
                    f64::from_bits(1).copysign(contribution)
                } else {
                    scaled
                };
            }
            value.is_finite().then_some(HistoryPoint {
                trial_id: trial.key.stored_id,
                number: trial.number.0,
                value,
                raw,
            })
        })
        .collect();
    points.sort_unstable_by_key(|point| point.number);
    points
}

#[derive(Clone, Copy, Default)]
pub struct Excluded {
    pub failed: usize,
    pub pruned: usize,
    pub running: usize,
    pub waiting: usize,
}

impl Excluded {
    fn add(&mut self, state: TrialState) {
        match state {
            TrialState::Fail => self.failed += 1,
            TrialState::Pruned => self.pruned += 1,
            TrialState::Running => self.running += 1,
            TrialState::Waiting => self.waiting += 1,
            TrialState::Complete => {}
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Division {
    Fixed(NonZeroU32),
    Automatic,
}

#[derive(Clone, Default)]
pub struct IntervalCounts {
    pub feasible: usize,
    pub infeasible: usize,
    pub unverified: usize,
    pub excluded: Excluded,
}

impl IntervalCounts {
    pub fn completed(&self) -> usize {
        self.feasible + self.infeasible + self.unverified
    }
}

pub struct Intervals {
    pub counts: BTreeMap<u64, IntervalCounts>,
    pub observed: Range<u64>,
    pub division: Division,
    boundaries: Vec<u64>,
}

impl Intervals {
    pub fn range_at(&self, number: u64) -> Range<u64> {
        match self.division {
            Division::Fixed(width) => {
                let width = u64::from(width.get());
                let start = number / width * width;
                start..start + width
            }
            Division::Automatic => {
                let index = self.boundaries.partition_point(|&start| start <= number);
                self.boundaries[index - 1]..self.boundaries[index]
            }
        }
    }
}

pub fn intervals(
    study: &StudyData,
    constraint: Option<&str>,
    division: Division,
) -> Option<Intervals> {
    let first = u64::from(study.trials().iter().map(|trial| trial.number.0).min()?);
    let end = u64::from(study.trials().iter().map(|trial| trial.number.0).max()?) + 1;
    let mut intervals = Intervals {
        counts: BTreeMap::new(),
        observed: first..end,
        division,
        boundaries: Vec::new(),
    };
    if division == Division::Automatic {
        let n = study
            .trials()
            .iter()
            .filter(|trial| trial.state == TrialState::Complete)
            .count() as u64;
        if n == 0 {
            return None;
        }
        let span = end - first;
        let k = (n / 10).clamp(1, 10).min(span);
        intervals.boundaries = (0..=k).map(|j| first + j * span / k).collect();
    }
    let schema = study.constraint_schema();
    for trial in study.trials().iter() {
        let range = intervals.range_at(u64::from(trial.number.0));
        let counts = intervals.counts.entry(range.start).or_default();
        if trial.state == TrialState::Complete {
            let state = match constraint {
                Some(id) => match trial
                    .constraints
                    .value(id)
                    .filter(|value| value.is_finite())
                {
                    Some(value) if value > 0.0 => FeasibilityState::Infeasible,
                    Some(_) => FeasibilityState::Feasible,
                    None => FeasibilityState::Unverified,
                },
                None => schema.classify(&trial.constraints),
            };
            match state {
                FeasibilityState::Feasible => counts.feasible += 1,
                FeasibilityState::Infeasible => counts.infeasible += 1,
                FeasibilityState::Unverified => counts.unverified += 1,
            }
        } else {
            counts.excluded.add(trial.state);
        }
    }
    Some(intervals)
}
