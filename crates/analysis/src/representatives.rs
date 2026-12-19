//! Representative selection from a completed-trial projection.
use crate::dataframe::DataFrame;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

mod methods;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Method {
    MaxMin,
    Dpp,
    FacilityLocation,
    ProtoDash,
    KMedoids,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Population {
    Pareto,
    All,
    Selected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub method: Method,
    pub population: Population,
    pub additional: usize,
    pub objective_percent: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            method: Method::MaxMin,
            population: Population::Pareto,
            additional: 10,
            objective_percent: 100,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Representatives {
    /// Projection rows, with the fixed pins first.
    pub rows: Vec<usize>,
    pub candidates: usize,
    pub separation: Option<f64>,
    pub coverage: Option<f64>,
}

pub fn select(
    df: &DataFrame,
    settings: Settings,
    front: Option<&[u32]>,
    selected: Option<&HashSet<u32>>,
    pins: &[u32],
) -> Result<Representatives, String> {
    if settings.additional == 0 || settings.objective_percent > 100 {
        return Err("Choose a positive number of additions and a weight from 0 to 100%.".into());
    }
    let feasibility = df.feasibility();
    let mut candidates: Vec<usize> = match settings.population {
        Population::Pareto => front
            .ok_or("Waiting for the Pareto front.")?
            .iter()
            .map(|&i| i as usize)
            .collect(),
        Population::All | Population::Selected => (0..df.row_count()).collect(),
    };
    candidates.retain(|&i| {
        i < df.row_count()
            && feasibility.is_feasible(i)
            && (settings.population != Population::Selected
                || selected.is_none_or(|ids| ids.contains(&df.get_trial_id(i).unwrap())))
    });
    candidates.sort_unstable_by_key(|&i| (df.get_trial_number(i), df.get_trial_id(i)));
    candidates.dedup();
    let mut rows = Vec::new();
    for &id in pins {
        let row = (0..df.row_count())
            .find(|&i| df.get_trial_id(i) == Some(id))
            .ok_or_else(|| format!("Pinned trial ID {id} is unavailable in completed trials."))?;
        if !rows.contains(&row) {
            rows.push(row);
        }
    }
    let fixed = rows.len();
    let mut target: Vec<_> = (0..fixed)
        .filter(|&i| candidates.contains(&rows[i]))
        .collect();
    for row in candidates {
        if !rows[..fixed].contains(&row) {
            target.push(rows.len());
            rows.push(row);
        }
    }
    if rows.is_empty() {
        return Err("No feasible completed trials in this population.".into());
    }
    let space = Space::new(df, &rows, settings.objective_percent)?;
    let count = fixed + settings.additional.min(rows.len() - fixed);
    let chosen = methods::choose(&space, fixed, &target, count, settings.method)?;
    let separation = chosen
        .iter()
        .enumerate()
        .flat_map(|(i, &a)| {
            let space = &space;
            chosen[..i].iter().map(move |&b| space.distance(a, b))
        })
        .reduce(f64::min);
    let coverage = (!target.is_empty()).then(|| {
        let total: f64 = target
            .iter()
            .map(|&i| {
                chosen
                    .iter()
                    .map(|&j| space.distance(i, j))
                    .fold(1.0, f64::min)
            })
            .sum();
        1.0 - total / target.len() as f64
    });
    Ok(Representatives {
        rows: chosen.iter().map(|&i| rows[i]).collect(),
        candidates: target.len(),
        separation,
        coverage,
    })
}

enum Axis<'a> {
    Numeric(Vec<f64>),
    Nominal(Vec<Option<&'a serde_json::Value>>),
}

impl Axis<'_> {
    fn numeric(column: &[f64], rows: &[usize]) -> Self {
        let mut values: Vec<_> = rows.iter().map(|&i| column[i]).collect();
        let finite = values.iter().copied().filter(|x| x.is_finite());
        let lo = finite.clone().fold(f64::INFINITY, f64::min);
        let hi = finite.fold(f64::NEG_INFINITY, f64::max);
        for x in &mut values {
            if x.is_finite() {
                *x = if lo == hi {
                    0.0
                } else if (hi - lo).is_finite() {
                    (*x - lo) / (hi - lo)
                } else {
                    (*x / 2.0 - lo / 2.0) / (hi / 2.0 - lo / 2.0)
                };
            }
        }
        Self::Numeric(values)
    }

    fn difference(&self, a: usize, b: usize) -> f64 {
        match self {
            Self::Nominal(v) => f64::from(v[a] != v[b]),
            Self::Numeric(v) => match (v[a].is_finite(), v[b].is_finite()) {
                (true, true) => (v[a] - v[b]).abs(),
                (false, false) => 0.0,
                _ => 1.0,
            },
        }
    }
}

struct Space<'a> {
    axes: Vec<(Axis<'a>, f64)>,
    len: usize,
}

impl<'a> Space<'a> {
    fn new(df: &'a DataFrame, rows: &[usize], percent: u8) -> Result<Self, String> {
        let mut axes = Vec::new();
        let weight = f64::from(percent) / 100.0;
        if percent > 0 {
            let n = df.objective_col_names().len();
            if n == 0 {
                return Err("This study has no objectives. Choose Parameters.".into());
            }
            for i in 0..n {
                axes.push((
                    Axis::numeric(df.objective_column_at(i).unwrap(), rows),
                    weight / n as f64,
                ));
            }
        }
        if percent < 100 {
            let names = df.param_col_names();
            if names.is_empty() {
                return Err("This study has no parameters. Choose Objectives.".into());
            }
            for name in names {
                let axis = if let Some(values) = df.category_values(name) {
                    Axis::Nominal(rows.iter().map(|&i| values[i].as_ref()).collect())
                } else {
                    Axis::numeric(
                        df.numeric_parameter_column(name)
                            .ok_or("Parameter is unavailable.")?,
                        rows,
                    )
                };
                axes.push((axis, (1.0 - weight) / names.len() as f64));
            }
        }
        Ok(Self {
            axes,
            len: rows.len(),
        })
    }

    fn distance(&self, a: usize, b: usize) -> f64 {
        self.axes
            .iter()
            .map(|(axis, weight)| weight * axis.difference(a, b))
            .sum::<f64>()
            .min(1.0)
    }

    fn kernel(&self, a: usize, b: usize) -> f64 {
        (-4.0 * self.distance(a, b)).exp()
    }
}
