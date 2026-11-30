use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::app_state::StudyView;

pub type TrialFilter<'a> = Option<&'a HashSet<u32>>;

pub fn includes_trial(filter: TrialFilter<'_>, trial_id: u32) -> bool {
    filter.is_none_or(|ids| ids.contains(&trial_id))
}

pub(crate) struct FilteredStudyView {
    source: Arc<tdashboard_analysis::dataframe::DataFrame>,
    selection: Arc<HashSet<u32>>,
    view: StudyView,
}

impl FilteredStudyView {
    pub(crate) fn resolve<'a>(
        cached: &'a mut Option<Self>,
        view: &'a StudyView,
        selection: &TrialSelection,
    ) -> &'a StudyView {
        let Some(ids) = &selection.selected else {
            *cached = None;
            return view;
        };
        if cached.as_ref().is_none_or(|entry| {
            !Arc::ptr_eq(&entry.source, &view.df) || !Arc::ptr_eq(&entry.selection, ids)
        }) {
            *cached = Some(Self {
                source: view.df.clone(),
                selection: ids.clone(),
                view: view.filter_trials(ids),
            });
        }
        &cached.as_ref().unwrap().view
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum TrialSelectionChange {
    Select(Vec<u32>),
    Clear,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct TrialSelection {
    #[serde(skip)]
    pub(crate) selected: Option<Arc<HashSet<u32>>>,
    #[serde(skip)]
    pub highlighted_trial: Option<u32>,
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub filter_ranges: HashMap<String, (f64, f64)>,
}

impl TrialSelection {
    pub(crate) fn has_no_filters(&self) -> bool {
        self.filter_ranges.is_empty()
    }

    pub fn filter(&self) -> TrialFilter<'_> {
        self.selected.as_deref()
    }

    pub(crate) fn replace(&mut self, ui: &egui::Ui, change: TrialSelectionChange) {
        let selected = match change {
            TrialSelectionChange::Select(ids) => Some(Arc::new(ids.into_iter().collect())),
            TrialSelectionChange::Clear => None,
        };
        if self.selected != selected {
            self.selected = selected;
            ui.ctx().request_repaint();
        }
    }

    pub(crate) fn highlight(&mut self, ui: &egui::Ui, trial_id: u32) {
        if self.highlighted_trial != Some(trial_id) {
            self.highlighted_trial = Some(trial_id);
            ui.ctx().request_repaint();
        }
    }

    /// Sets the filter range for a parameter and updates selected_indices.
    pub fn set_filter(&mut self, view: &StudyView, param: &str, min: f64, max: f64) {
        self.filter_ranges.insert(param.to_string(), (min, max));
        self.apply_filters(view);
    }

    pub(crate) fn refresh(&mut self, view: &StudyView, live: &HashSet<u32>) {
        if self.filter_ranges.is_empty() {
            if let Some(ids) = &mut self.selected {
                Arc::make_mut(ids).retain(|id| live.contains(id));
            }
        } else {
            self.apply_filters(view);
        }
        self.highlighted_trial = self.highlighted_trial.filter(|id| live.contains(id));
    }

    /// Recomputes selected_indices based on filter_ranges.
    ///
    /// The actual row filtering is delegated to
    /// `tdashboard_analysis::filter::filter_rows_permissive` (a "pass-through" behavior that does
    /// not exclude rows when a column does not exist).
    fn apply_filters(&mut self, view: &StudyView) {
        let ranges = self
            .filter_ranges
            .iter()
            .map(|(param, &(min, max))| {
                (
                    param.clone(),
                    tdashboard_analysis::filter::Range {
                        min: Some(min),
                        max: Some(max),
                    },
                )
            })
            .collect();
        self.selected = Some(Arc::new(
            tdashboard_analysis::filter::filter_rows_permissive(&view.df, &ranges)
                .into_iter()
                .map(|i| view.trial_ids.get(i as usize).copied().unwrap_or(i))
                .collect(),
        ));
    }
}

// ============================================================
// Tests
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::app_state::*;

    fn make_study_ctx_with_params() -> StudyContext {
        let mut params0 = HashMap::new();
        params0.insert("x".to_string(), 0.2);
        let mut params1 = HashMap::new();
        params1.insert("x".to_string(), 0.6);
        let mut params2 = HashMap::new();
        params2.insert("x".to_string(), 0.9);
        let trial_rows = vec![
            TrialRow {
                trial_id: 0,
                trial_number: 0,
                params: params0,
                objectives: vec![],
                pareto_rank: 0,
                cluster_id: None,
            },
            TrialRow {
                trial_id: 1,
                trial_number: 1,
                params: params1,
                objectives: vec![],
                pareto_rank: 0,
                cluster_id: None,
            },
            TrialRow {
                trial_id: 2,
                trial_number: 2,
                params: params2,
                objectives: vec![],
                pareto_rank: 0,
                cluster_id: None,
            },
        ];
        let meta = StudyMeta {
            study_id: 0,
            name: "test".to_string(),
            directions: vec![Direction::Minimize],
            completed_trials: 3,
            param_names: vec!["x".to_string()],
            objective_names: vec![],
            param_bounds: Default::default(),
        };
        StudyContext::from_rows_for_test(meta, trial_rows)
    }

    #[test]
    fn set_filter_excludes_out_of_range_trials() {
        let mut state = TrialSelection::default();
        let study = make_study_ctx_with_params();
        state.set_filter(&study.view, "x", 0.0, 0.5);
        // x=0.2 -> in range (trial_id=0), x=0.6 -> out, x=0.9 -> out
        assert_eq!(state.filter().unwrap(), &HashSet::from([0]));
        assert_eq!(state.filter_ranges.get("x"), Some(&(0.0, 0.5)));
        state.set_filter(&study.view, "x", 0.2, 0.8);
        assert_eq!(state.filter_ranges.get("x"), Some(&(0.2, 0.8)));
        assert_eq!(state.filter().unwrap(), &HashSet::from([0, 1]));
    }
}
