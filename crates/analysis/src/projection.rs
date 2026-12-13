//! Derived tables and row correspondence from an immutable acquired input.
use crate::data::extras::{StudyExtras, TrialExtra};
use crate::dataframe::{DataFrame, TrialRow};
use std::collections::BTreeSet;
use std::sync::Arc;
use tdashboard_study::*;

pub use tdashboard_study::Direction as OptimizationDirection;

/// Names and bounds of the derived COMPLETE-only analysis view.
#[derive(Debug, Clone)]
pub struct StudyMeta {
    pub study_id: u32,
    pub name: String,
    pub directions: Vec<OptimizationDirection>,
    pub completed_trials: u32,
    pub total_trials: u32,
    pub param_names: Vec<String>,
    pub objective_names: Vec<String>,
    pub user_attr_names: Vec<String>,
    pub has_constraints: bool,
    pub param_bounds: std::collections::HashMap<String, (f64, f64)>,
}

#[derive(Clone, Debug)]
pub struct Projection {
    pub stamp: AcquiredStamp,
    pub rows: Vec<TrialKey>,
    pub meta: StudyMeta,
    pub dataframe: std::sync::Arc<DataFrame>,
    pub extras: StudyExtras,
    pub history: Option<Vec<(u32, f64)>>,
    pub trial_rows: Vec<TrialRow>,
}

/// Transitional caller-owned projection state (#252). Only the derived empty
/// schema is retained, never trial values or another writable domain authority.
#[derive(Debug, Default)]
pub struct TableProjection {
    input: Option<InputStamp>,
    schema: Option<DataFrame>,
}

impl TableProjection {
    pub fn project(&mut self, input: &StudyInput) -> Projection {
        let stamp = input.stamp().input;
        if !self.input.is_some_and(|previous| {
            previous.study == stamp.study
                && previous.generation == stamp.generation
                && previous.revision <= stamp.revision
        }) {
            self.schema = None;
        }
        let result = project_with_schema(input, self.schema.as_ref());
        self.schema = Some(result.dataframe.empty_with_schema());
        self.input = Some(stamp);
        result
    }
}

pub fn project(input: &StudyInput) -> Projection {
    project_with_schema(input, None)
}

fn project_with_schema(input: &StudyInput, previous: Option<&DataFrame>) -> Projection {
    let data = input.data();
    let metadata = data.metadata();
    let schema = data.constraint_schema();
    let mut trials: Vec<_> = data
        .trials()
        .iter()
        .filter(|t| t.state == TrialState::Complete)
        .collect();
    trials.sort_by_key(|t| t.completed_order);
    // Declared names are source metadata; fallback column discovery remains
    // COMPLETE-only, including the valid empty-Study case.
    let fallback_width = trials
        .iter()
        .find(|t| !t.objectives.is_empty())
        .and_then(|t| t.objectives.keys().next_back())
        .map(|i| u64::from(i.0) + 1)
        .unwrap_or(0);
    let declared_names = metadata.objectives.iter().any(|o| o.name.is_some());
    let objectives: Vec<_> = metadata
        .objectives
        .iter()
        .filter(|o| {
            if declared_names {
                o.name.is_some()
            } else {
                u64::from(o.index.0) < fallback_width
            }
        })
        .collect();
    let objective_names: Vec<_> = objectives
        .iter()
        .map(|o| {
            o.name
                .clone()
                .unwrap_or_else(|| format!("obj{}", o.index.0))
        })
        .collect();
    let mut params = BTreeSet::new();
    let mut numeric_attrs = BTreeSet::new();
    let mut string_attrs = BTreeSet::new();
    let mut attrs = BTreeSet::new();
    let mut rows = Vec::new();
    for trial in &trials {
        let mut row = TrialRow {
            trial_id: trial.key.stored_id,
            trial_number: trial.number.0,
            ..Default::default()
        };
        for (name, observation) in trial.parameters.iter() {
            params.insert(name.clone());
            if let Some(Distribution::Numeric { kind, step, .. }) = &observation.distribution {
                row.distribution_metadata
                    .numeric_discrete
                    .insert(name.clone(), kind.is_discrete(step.map(|s| s.0)));
            } else if matches!(
                observation.distribution,
                Some(Distribution::Categorical { .. })
            ) {
                // Presence distinguishes a declared but unavailable category from
                // the legacy label-only fallback in DataFrame construction.
                row.distribution_metadata
                    .numeric_discrete
                    .insert(name.clone(), false);
            }
            match &observation.value {
                ParameterValue::Numeric(n) => {
                    let n = if matches!(
                        observation.distribution,
                        Some(Distribution::Numeric {
                            kind: NumericKind::Int,
                            ..
                        })
                    ) && !observation.external_encoding
                    {
                        n.0.round()
                    } else {
                        n.0
                    };
                    row.param_display.insert(name.clone(), n);
                }
                ParameterValue::Category(value) => {
                    row.distribution_metadata.categorical.insert(name.clone());
                    row.distribution_metadata
                        .categories
                        .insert(name.clone(), (**value).clone());
                    let index = observation
                        .encoded_numeric
                        .filter(|_| !observation.external_encoding)
                        .map(|n| n.0.round())
                        .unwrap_or_else(|| match &observation.distribution {
                            Some(Distribution::Categorical { choices }) => choices
                                .iter()
                                .position(|v| v == value.as_ref())
                                .unwrap_or(0)
                                as f64,
                            _ => 0.0,
                        });
                    if !observation.external_encoding
                        || value.is_string()
                        || value.is_boolean()
                        || value.is_number()
                    {
                        row.param_display.insert(
                            name.clone(),
                            if observation.external_encoding {
                                value.as_f64().unwrap_or(index)
                            } else {
                                index
                            },
                        );
                    }
                    if !observation.external_encoding || value.is_string() || value.is_boolean() {
                        row.param_category_label.insert(
                            name.clone(),
                            value
                                .as_str()
                                .map(str::to_string)
                                .unwrap_or_else(|| value.to_string()),
                        );
                    }
                }
                ParameterValue::Unavailable(_) => {
                    if matches!(
                        observation.distribution,
                        Some(Distribution::Categorical { .. })
                    ) {
                        row.distribution_metadata.categorical.insert(name.clone());
                    }
                    if !observation.external_encoding {
                        let encoded = observation.encoded_numeric.map(|n| n.0).unwrap_or(f64::NAN);
                        row.param_display.insert(name.clone(), encoded.round());
                        if let Some(Distribution::Categorical { choices }) =
                            &observation.distribution
                        {
                            if let Some(value) = choices.get(encoded.round() as usize) {
                                row.param_category_label.insert(
                                    name.clone(),
                                    value
                                        .as_str()
                                        .map(str::to_string)
                                        .unwrap_or_else(|| value.to_string()),
                                );
                            }
                        }
                    }
                }
            }
        }
        row.objective_values = objectives
            .iter()
            .map(|o| {
                trial
                    .objectives
                    .get(&o.index)
                    .map(|n| n.0)
                    .unwrap_or(f64::NAN)
            })
            .collect();
        for (name, value) in trial.user_attributes.iter() {
            attrs.insert(name.clone());
            let json = match value.as_ref() {
                AttributeValue::Number(number) => {
                    row.user_attrs_numeric.insert(name.clone(), number.0);
                    continue;
                }
                AttributeValue::Json(json) => Arc::clone(json),
                value => Arc::new(value.json_view()),
            };
            if let Some(number) = json.as_f64() {
                row.user_attrs_numeric.insert(name.clone(), number);
            } else if let Some(string) = json.as_str() {
                row.user_attrs_string
                    .insert(name.clone(), string.to_owned());
            }
            row.user_attrs_json.insert(name.clone(), json);
        }
        numeric_attrs.extend(row.user_attrs_numeric.keys().cloned());
        string_attrs.extend(row.user_attrs_string.keys().cloned());
        let constraint_values = &trial.constraints;
        let observed_width = schema
            .ids
            .iter()
            .rposition(|id| constraint_values.value(id).is_some())
            .map_or(0, |index| index + 1);
        row.constraint_values = schema.ids[..observed_width]
            .iter()
            .map(|id| constraint_values.value(id).unwrap_or(f64::NAN))
            .collect();
        rows.push(row);
    }
    let param_names: Vec<_> = params.into_iter().collect();
    let mut dataframe = previous
        .map(|df| df.empty_with_constraint_width(schema.ids.len()))
        .unwrap_or_else(DataFrame::empty);
    // Objective identity is its index; late source names replace labels rather
    // than introducing a second set of objective columns into the retained layout.
    dataframe.rename_objectives(&objective_names);
    // A late overwrite can remove the last numeric/text observation of a key.
    // Keep its discovered column, but fill missing cells rather than stale values.
    numeric_attrs.extend(dataframe.user_attr_numeric_col_names().iter().cloned());
    string_attrs.extend(dataframe.user_attr_string_col_names().iter().cloned());
    // Retained display columns still need one missing cell per current row when
    // an update removes the last parameter observation. They do not become new
    // observed features in the current metadata.
    let mut fill_params = param_names.clone();
    for name in dataframe.param_col_names() {
        if !fill_params.contains(name) {
            fill_params.push(name.clone());
        }
    }
    dataframe.append_trials(
        &rows,
        &fill_params,
        &objective_names,
        &numeric_attrs.into_iter().collect::<Vec<_>>(),
        &string_attrs.into_iter().collect::<Vec<_>>(),
        schema.ids.len(),
    );
    if schema.present {
        // Display columns pad absent IDs with NaN. Only a recorded NaN disqualifies a trial.
        dataframe.set_feasibility(
            trials
                .iter()
                .map(|t| schema.classify(&t.constraints).numeric())
                .collect(),
        );
    }
    let directions: Vec<_> = metadata.objectives.iter().map(|o| o.direction).collect();
    let history = if objective_names.len() == 1 && directions.len() == 1 {
        let feasibility = dataframe.feasibility();
        let (numbers, values): (Vec<_>, Vec<_>) = rows
            .iter()
            .enumerate()
            .filter(|(i, _)| feasibility.is_feasible(*i))
            .map(|(_, row)| (row.trial_number, row.objective_values[0]))
            .unzip();
        Some(crate::convergence::build_best_trial_history(
            &numbers,
            &values,
            matches!(directions[0], OptimizationDirection::Minimize),
        ))
    } else {
        None
    };
    let extras = StudyExtras {
        trials: data
            .trials()
            .iter()
            .map(|t| TrialExtra {
                trial_id: t.key.stored_id,
                trial_number: t.number.0,
                state: match t.state {
                    TrialState::Running => crate::data::extras::TrialState::Running,
                    TrialState::Complete => crate::data::extras::TrialState::Complete,
                    TrialState::Pruned => crate::data::extras::TrialState::Pruned,
                    TrialState::Fail => crate::data::extras::TrialState::Fail,
                    TrialState::Waiting => crate::data::extras::TrialState::Waiting,
                },
                datetime_start: t.datetime_start.map(|n| n.0),
                datetime_complete: t.datetime_complete.map(|n| n.0),
                intermediate_values: t.intermediate.iter().map(|(s, n)| (*s, n.0)).collect(),
            })
            .collect(),
    };
    dataframe.identify(input.stamp(), trials.iter().map(|t| t.key).collect());
    Projection {
        stamp: input.stamp(),
        rows: trials.iter().map(|t| t.key).collect(),
        meta: StudyMeta {
            study_id: input.stamp().input.study.stored_id,
            name: metadata.name.clone(),
            directions,
            completed_trials: rows.len() as u32,
            total_trials: data.trials().len() as u32,
            param_names,
            objective_names,
            user_attr_names: attrs.into_iter().collect(),
            has_constraints: schema.present,
            param_bounds: metadata
                .declared_bounds
                .iter()
                .map(|(k, (l, h))| (k.clone(), (l.0, h.0)))
                .collect(),
        },
        dataframe: std::sync::Arc::new(dataframe),
        extras,
        history,
        trial_rows: rows,
    }
}
