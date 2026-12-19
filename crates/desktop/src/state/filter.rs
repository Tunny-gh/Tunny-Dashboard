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

pub(crate) type BrushRanges = HashMap<String, Option<(f32, f32)>>;

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) enum FilterMarks {
    #[default]
    Region,
    ParallelCoordinates(BrushRanges),
    Som {
        map: u64,
        nodes: Vec<usize>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WidgetFilter {
    ids: Arc<HashSet<u32>>,
    pub(crate) marks: FilterMarks,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct WidgetFilters {
    pub(crate) members: HashMap<u64, WidgetFilter>,
    front: Option<Arc<HashSet<u32>>>,
}

impl WidgetFilters {
    pub(crate) fn is_empty(&self) -> bool {
        self.members.is_empty() && self.front.is_none()
    }
}

#[derive(Debug, Clone, Default)]
pub struct TrialSelection {
    pub(crate) selected: Option<Arc<HashSet<u32>>>,
    pub highlighted_trial: Option<u32>,
    pub(crate) filters: WidgetFilters,
    pub(crate) undo: Vec<WidgetFilters>,
    pub(crate) redo: Vec<WidgetFilters>,
}

impl TrialSelection {
    pub(crate) fn pareto_only(&self) -> bool {
        self.filters.front.is_some()
    }

    pub(crate) fn toggle_pareto(&mut self, view: &StudyView) {
        let mut filters = self.filters.clone();
        filters.front = if self.pareto_only() {
            None
        } else {
            Some(Arc::new(view.front_ids()))
        };
        self.commit(filters);
    }

    pub fn filter(&self) -> TrialFilter<'_> {
        self.selected.as_deref()
    }

    pub(crate) fn update(
        &mut self,
        member: u64,
        change: TrialSelectionChange,
        marks: FilterMarks,
    ) -> bool {
        let filter = match change {
            TrialSelectionChange::Select(ids) => Some(WidgetFilter {
                ids: Arc::new(ids.into_iter().collect()),
                marks,
            }),
            TrialSelectionChange::Clear => None,
        };
        if self.filters.members.get(&member) == filter.as_ref() {
            return false;
        }
        let mut filters = self.filters.clone();
        if let Some(filter) = filter {
            filters.members.insert(member, filter);
        } else {
            filters.members.remove(&member);
        }
        self.commit(filters);
        true
    }

    pub(crate) fn replace(&mut self, member: u64, ids: HashSet<u32>) {
        let filters = WidgetFilters {
            front: None,
            members: HashMap::from([(
                member,
                WidgetFilter {
                    ids: Arc::new(ids),
                    marks: FilterMarks::Region,
                },
            )]),
        };
        if self.filters != filters {
            self.commit(filters);
        }
    }

    pub(crate) fn clear(&mut self) -> bool {
        if self.filters.is_empty() {
            return false;
        }
        self.commit(WidgetFilters::default());
        true
    }

    fn commit(&mut self, filters: WidgetFilters) {
        self.undo
            .push(std::mem::replace(&mut self.filters, filters));
        self.redo.clear();
        self.recompute();
    }

    pub(crate) fn undo(&mut self) {
        if let Some(previous) = self.undo.pop() {
            self.redo
                .push(std::mem::replace(&mut self.filters, previous));
            self.recompute();
        }
    }

    pub(crate) fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.filters, next));
            self.recompute();
        }
    }

    fn recompute(&mut self) {
        let sets = self
            .filters
            .members
            .values()
            .map(|f| &f.ids)
            .chain(&self.filters.front);
        let selected = sets.clone().min_by_key(|ids| ids.len()).map(|smallest| {
            if sets.clone().nth(1).is_none() {
                return smallest.clone();
            }
            Arc::new(
                smallest
                    .iter()
                    .copied()
                    .filter(|id| sets.clone().all(|set| set.contains(id)))
                    .collect(),
            )
        });
        if self.selected != selected {
            self.selected = selected;
        }
    }

    pub(crate) fn remove_sources(&mut self, keep: impl Fn(u64) -> bool) {
        self.filters.members.retain(|&member, _| keep(member));
        for history in [&mut self.undo, &mut self.redo] {
            for filters in history.iter_mut() {
                filters.members.retain(|&member, _| keep(member));
            }
            history.dedup();
            if history.last() == Some(&self.filters) {
                history.pop();
            }
        }
        self.recompute();
    }

    pub(crate) fn needs_refresh(&self) -> bool {
        !self.filters.is_empty()
            || !self.undo.is_empty()
            || !self.redo.is_empty()
            || self.highlighted_trial.is_some()
    }

    pub(crate) fn highlight(&mut self, ui: &egui::Ui, trial_id: u32) {
        if self.highlighted_trial != Some(trial_id) {
            self.highlighted_trial = Some(trial_id);
            ui.ctx().request_repaint();
        }
    }

    pub(crate) fn refresh(
        &mut self,
        live: &HashSet<u32>,
        front: &mut impl FnMut() -> Arc<HashSet<u32>>,
    ) {
        let mut refreshed = HashMap::new();
        for filters in std::iter::once(&mut self.filters)
            .chain(&mut self.undo)
            .chain(&mut self.redo)
        {
            if filters.front.is_some() {
                filters.front = Some(front());
            }
            for filter in filters.members.values_mut() {
                let old = &filter.ids;
                filter.ids = refreshed
                    .entry(Arc::as_ptr(old))
                    .or_insert_with(|| {
                        // Keep the original Arc alive while its address is used as a cache key.
                        let ids = if old.is_subset(live) {
                            old.clone()
                        } else {
                            Arc::new(old.intersection(live).copied().collect())
                        };
                        (old.clone(), ids)
                    })
                    .1
                    .clone();
            }
        }
        self.recompute();
        self.highlighted_trial = self.highlighted_trial.filter(|id| live.contains(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_intersect_across_widgets_and_can_be_replaced_or_cleared() {
        let mut selection = TrialSelection::default();
        let change = |selection: &mut TrialSelection, member, ids| {
            selection.update(
                member,
                TrialSelectionChange::Select(ids),
                FilterMarks::Region,
            );
        };
        change(&mut selection, 10, vec![1, 2, 3]);
        change(&mut selection, 20, vec![1, 4]);
        assert_eq!(selection.filter(), Some(&HashSet::from([1])));

        change(&mut selection, 20, vec![2, 3, 4]);
        assert_eq!(selection.filter(), Some(&HashSet::from([2, 3])));
        selection.update(10, TrialSelectionChange::Clear, FilterMarks::Region);
        assert_eq!(selection.filter(), Some(&HashSet::from([2, 3, 4])));
        selection.undo();
        assert_eq!(selection.filter(), Some(&HashSet::from([2, 3])));
        selection.undo();
        assert_eq!(selection.filter(), Some(&HashSet::from([1])));
        selection.redo();
        assert_eq!(selection.filter(), Some(&HashSet::from([2, 3])));

        change(&mut selection, 20, vec![4]);
        assert_eq!(selection.filter(), Some(&HashSet::new()));
        assert!(selection.redo.is_empty());
        assert!(selection.clear());
        assert_eq!(selection.filter(), None);
        selection.undo();
        assert_eq!(selection.filter(), Some(&HashSet::new()));
        selection.redo();
        assert_eq!(selection.filter(), None);
    }

    #[test]
    fn undo_cannot_restore_removed_sources_or_missing_trials() {
        let mut selection = TrialSelection::default();
        selection.update(
            10,
            TrialSelectionChange::Select(vec![1, 2]),
            FilterMarks::Region,
        );
        selection.update(
            20,
            TrialSelectionChange::Select(vec![2]),
            FilterMarks::Region,
        );
        selection.update(
            10,
            TrialSelectionChange::Select(vec![3]),
            FilterMarks::Region,
        );
        selection.clear();
        selection.remove_sources(|member| member != 20);
        selection.refresh(&HashSet::from([1, 3]), &mut || unreachable!());
        selection.undo();
        assert_eq!(selection.filter(), Some(&HashSet::from([3])));
        selection.undo();
        assert_eq!(selection.filter(), Some(&HashSet::from([1])));
    }
}
