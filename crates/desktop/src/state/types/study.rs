use std::sync::Arc;
use std::{borrow::Cow, collections::HashMap};

use tdashboard_analysis::dataframe::DataFrame;

use crate::ui::widgets::range_math::value_range;

// ============================================================
// Basic type definitions
// ============================================================

#[derive(Debug, Clone, PartialEq)]
pub enum Direction {
    Minimize,
    Maximize,
}

#[derive(Debug, Clone)]
pub struct StudyMeta {
    pub study_id: u32,
    pub name: String,
    pub directions: Vec<Direction>,
    pub completed_trials: usize,
    pub param_names: Vec<String>,
    pub objective_names: Vec<String>,
    /// Declared range (low, high) per parameter (display units, numeric parameters only).
    /// Search-space range derived from the log. Used as the search box for surrogate optimization. Empty = range unknown.
    pub param_bounds: HashMap<String, (f64, f64)>,
}

impl StudyMeta {
    pub(crate) fn has_same_objectives(&self, other: &Self) -> bool {
        let count = self.directions.len();
        if count == 0 || count != other.directions.len() {
            return false;
        }
        let names = self.comparison_objective_names();
        let other_names = other.comparison_objective_names();
        names.len() == count
            && other_names.len() == count
            && names.iter().enumerate().all(|(index, name)| {
                !names[..index].contains(name)
                    && other_names
                        .iter()
                        .position(|other_name| other_name == name)
                        .is_some_and(|other_index| {
                            self.directions[index] == other.directions[other_index]
                        })
            })
    }

    fn comparison_objective_names(&self) -> Cow<'_, [String]> {
        // Journal scans omit implicit names until a Study has been projected.
        if self.objective_names.is_empty() {
            Cow::Owned(
                (0..self.directions.len())
                    .map(|index| format!("obj{index}"))
                    .collect(),
            )
        } else {
            Cow::Borrowed(&self.objective_names)
        }
    }
}

/// Edit state for the CSV import confirmation dialog.
///
/// A flat CSV doesn't include the optimization directions (maximize/minimize) or the variables'
/// declared ranges, so this dialog lets the user check and correct them right after loading.
/// The dialog is shown while `AppState::csv_import_settings` is `Some`.
#[derive(Debug, Clone)]
pub struct CsvImportSettings {
    /// The target Study (CSV always yields a single Study, so this is always exactly one).
    pub study_id: u32,
    pub study_name: String,
    /// Objective names (same order and length as `maximize`).
    pub objective_names: Vec<String>,
    /// Per-objective maximize flag (true=Maximize, false=Minimize).
    pub maximize: Vec<bool>,
    /// Range edits for numeric parameters (sorted by parameter name).
    pub param_bounds: Vec<ParamBoundEdit>,
}

/// A single range-edit row for one numeric parameter.
#[derive(Debug, Clone)]
pub struct ParamBoundEdit {
    pub name: String,
    pub low: f64,
    pub high: f64,
}

impl CsvImportSettings {
    /// Builds the edit state from a freshly parsed `StudyMeta` (directions default to Minimize,
    /// ranges default to the observed min/max).
    pub fn from_meta(meta: &StudyMeta) -> Self {
        let maximize: Vec<bool> = meta
            .directions
            .iter()
            .map(|d| matches!(d, Direction::Maximize))
            .collect();
        let mut param_bounds: Vec<ParamBoundEdit> = meta
            .param_bounds
            .iter()
            .map(|(name, &(low, high))| ParamBoundEdit {
                name: name.clone(),
                low,
                high,
            })
            .collect();
        param_bounds.sort_by(|a, b| a.name.cmp(&b.name));
        Self {
            study_id: meta.study_id,
            study_name: meta.name.clone(),
            objective_names: meta.objective_names.clone(),
            maximize,
            param_bounds,
        }
    }

    /// Applies the edited values to `meta` (overwrites `directions` and `param_bounds`).
    pub fn apply_to(&self, meta: &mut StudyMeta) {
        meta.directions = self
            .maximize
            .iter()
            .map(|&m| {
                if m {
                    Direction::Maximize
                } else {
                    Direction::Minimize
                }
            })
            .collect();
        for pb in &self.param_bounds {
            meta.param_bounds.insert(pb.name.clone(), (pb.low, pb.high));
        }
    }

    /// Whether all ranges are valid (min < max and finite). Loading is blocked if invalid.
    pub fn bounds_valid(&self) -> bool {
        self.param_bounds
            .iter()
            .all(|p| p.low.is_finite() && p.high.is_finite() && p.low < p.high)
    }
}

/// Row-oriented test fixture (legacy representation, already replaced by the column-oriented
/// `StudyView` in MEM-001).
#[cfg(test)]
#[derive(Debug, Clone, Default)]
pub struct TrialRow {
    pub trial_id: u32,
    /// 0-based sequence number within the Study (for display)
    pub trial_number: u32,
    pub params: HashMap<String, f64>,
    pub objectives: Vec<f64>,
    pub pareto_rank: u32,
    pub cluster_id: Option<i32>,
}

#[derive(Debug, Clone)]
pub struct StudyContext {
    pub meta: StudyMeta,
    /// Lightweight view over the column-oriented data (replaces the legacy `trial_rows: Vec<TrialRow>`, MEM-001).
    pub view: StudyView,
    #[cfg(test)]
    pub pareto_indices: Vec<u32>,
}

impl StudyContext {
    pub fn pareto_indices(&self) -> &[u32] {
        if let Some(front) = &self.view.front {
            return &front.pareto_indices;
        }
        #[cfg(test)]
        return &self.pareto_indices;
        #[cfg(not(test))]
        &[]
    }
    /// Trial count (equivalent to the legacy `trial_rows.len()`). Read from the column view without copying.
    pub fn trial_count(&self) -> usize {
        self.view.row_count()
    }

    /// Returns the parameter's data range [min, max] (returns [0.0, 1.0] if there's no data)
    pub fn param_range(&self, param_name: &str) -> (f64, f64) {
        let Some(values) = self.view.numeric_column(param_name) else {
            return (0.0, 1.0);
        };
        if values.is_empty() {
            return (0.0, 1.0);
        }
        // `values` is guaranteed non-empty by the emptiness check just above.
        let (min, max) = value_range(values.iter().cloned()).unwrap();
        if (max - min).abs() < f64::EPSILON {
            (min - 0.5, max + 0.5)
        } else {
            (min, max)
        }
    }

    /// Test-only: replaces the row data of an existing StudyContext (rebuilds view/pareto_indices).
    #[cfg(test)]
    pub(crate) fn set_rows_for_test(&mut self, rows: Vec<TrialRow>) {
        let rebuilt = StudyContext::from_rows_for_test(self.meta.clone(), rows);
        self.view = rebuilt.view;
        self.pareto_indices = rebuilt.pareto_indices;
    }

    /// Test-only: builds a StudyContext from a Vec of egui `TrialRow`.
    /// Column names are derived from the row data, and a DataFrame -> StudyView is assembled.
    /// pareto_rank / cluster_id are carried over from the rows into parallel arrays.
    #[cfg(test)]
    pub(crate) fn from_rows_for_test(meta: StudyMeta, rows: Vec<TrialRow>) -> Self {
        use tdashboard_analysis::dataframe::TrialRow as CoreRow;

        let mut param_set = std::collections::BTreeSet::new();
        for r in &rows {
            for k in r.params.keys() {
                param_set.insert(k.clone());
            }
        }
        let param_names: Vec<String> = param_set.into_iter().collect();
        // Prefer meta.objective_names so it matches the DataFrame column names.
        // If meta is empty, auto-generate names from the row data (backward compatibility).
        let n_obj = rows.iter().map(|r| r.objectives.len()).max().unwrap_or(0);
        let obj_names: Vec<String> = if !meta.objective_names.is_empty() {
            meta.objective_names.clone()
        } else {
            (0..n_obj).map(|i| format!("obj{i}")).collect()
        };

        let core_rows: Vec<CoreRow> = rows
            .iter()
            .map(|r| CoreRow {
                trial_id: r.trial_id,
                trial_number: r.trial_number,
                param_display: r.params.clone(),
                distribution_metadata: Default::default(),
                param_category_label: HashMap::new(),
                objective_values: r.objectives.clone(),
                user_attrs_numeric: HashMap::new(),
                user_attrs_string: HashMap::new(),
                user_attrs_json: HashMap::new(),
                constraint_values: vec![],
            })
            .collect();
        let df = DataFrame::from_trials(&core_rows, &param_names, &obj_names, &[], &[], 0);
        let pareto_rank: Vec<u32> = rows.iter().map(|r| r.pareto_rank).collect();
        let mut view = StudyView::new(Arc::new(df), pareto_rank);
        for (i, r) in rows.iter().enumerate() {
            view.cluster_id[i] = r.cluster_id;
        }
        StudyContext {
            meta,
            view,
            pareto_indices: vec![],
        }
    }
}

// ============================================================
// TASK-2331: StudyView — a lightweight view over a column-oriented DataFrame snapshot
//
// The view retains the analysis-owned projection and finalized Pareto handle.
// Provisional ranks are display padding, not a finalized analysis dependency.
// Test-only row helpers support legacy presentation fixtures.
// ============================================================

#[derive(Clone, Debug)]
pub struct StudyView {
    input: Option<tdashboard_study::StudyInput>,
    projection: Option<Arc<tdashboard_analysis::projection::Projection>>,
    pub front: Option<
        tdashboard_analysis::shared::SharedResult<tdashboard_analysis::pareto::ParetoResult>,
    >,
    /// Shared immutable columns owned by the analysis projection.
    pub df: Arc<DataFrame>,
    /// Row index -> trial_id.
    pub trial_ids: Vec<u32>,
    /// Finalized shared ranks, or provisional display padding while loading.
    pub pareto_rank: tdashboard_analysis::shared::ParetoRanks,
    /// Cluster ID (in row-index order, None if unassigned).
    pub cluster_id: Vec<Option<i32>>,
}

/// Human-readable text for one original JSON attribute value.
/// Missing and explicit JSON null have different representations.
pub fn format_user_attribute(value: Option<&serde_json::Value>) -> String {
    match value {
        None => "—".to_string(),
        Some(serde_json::Value::Number(number)) => number
            .as_f64()
            .map(|number| format!("{number:.4}"))
            .unwrap_or_else(|| number.to_string()),
        Some(serde_json::Value::String(text)) => text.clone(),
        Some(value) => value.to_string(),
    }
}

/// A base attribute column or an optional array element column in All Trials.
pub struct UserAttributeDisplayColumn<'a> {
    pub key: &'a str,
    pub array_index: Option<usize>,
}

impl UserAttributeDisplayColumn<'_> {
    pub fn label(&self) -> String {
        match self.array_index {
            Some(index) => format!("{}[{index}]", self.key),
            None => self.key.to_string(),
        }
    }

    pub fn value<'a>(&self, df: &'a DataFrame, row: usize) -> Option<&'a serde_json::Value> {
        let value = df.user_attr_value(self.key, row)?;
        match self.array_index {
            Some(index) => value.as_array()?.get(index),
            None => Some(value),
        }
    }
}

impl StudyView {
    pub(crate) fn filter_trials(&self, selected: &std::collections::HashSet<u32>) -> Self {
        let mask: Vec<_> = self
            .trial_ids
            .iter()
            .map(|id| selected.contains(id))
            .collect();
        let ranks = mask
            .iter()
            .zip(self.pareto_rank.iter())
            .filter_map(|(&keep, &rank)| keep.then_some(rank))
            .collect();
        Self::new(Arc::new(self.df.filter_rows(&mask)), ranks)
    }

    /// Builds a StudyView from an `Arc<DataFrame>` and Pareto ranks.
    /// If the length of pareto_rank doesn't match row_count, pads with 0.
    pub fn new(df: Arc<DataFrame>, pareto_rank: Vec<u32>) -> Self {
        let n = df.row_count();
        let trial_ids: Vec<u32> = (0..n)
            .map(|r| df.get_trial_id(r).unwrap_or(r as u32))
            .collect();
        let pareto_rank = if pareto_rank.len() == n {
            pareto_rank
        } else {
            vec![0; n]
        };
        StudyView {
            input: None,
            projection: None,
            front: None,
            df,
            trial_ids,
            pareto_rank: tdashboard_analysis::shared::ParetoRanks::Pending(pareto_rank),
            cluster_id: vec![None; n],
        }
    }

    pub fn input(&self) -> Option<tdashboard_study::StudyInput> {
        self.input.clone()
    }

    pub(crate) fn from_projection(
        projection: Arc<tdashboard_analysis::projection::Projection>,
        input: tdashboard_study::StudyInput,
        front: Option<tdashboard_analysis::session::ResultHandle>,
    ) -> Self {
        let front = front.map(|h| tdashboard_analysis::shared::SharedResult::<tdashboard_analysis::pareto::ParetoResult>::new(h).expect("Completed Pareto result"));
        let mut view = Self::new(projection.dataframe.clone(), vec![]).with_input(input);
        if let Some(front) = &front {
            view.pareto_rank = tdashboard_analysis::shared::ParetoRanks::Finalized(front.clone());
        }
        view.projection = Some(projection);
        view.front = front;
        view
    }

    pub fn extras(&self) -> Option<&tdashboard_analysis::extras::StudyExtras> {
        self.projection.as_ref().map(|p| &p.extras)
    }

    pub fn trial_keys(&self) -> Option<&[tdashboard_study::TrialKey]> {
        self.projection.as_ref().map(|p| p.rows.as_slice())
    }

    pub(crate) fn with_input(mut self, input: tdashboard_study::StudyInput) -> Self {
        assert_eq!(self.df.provenance(), Some(input.stamp()));
        self.input = Some(input);
        self
    }

    /// Row count (= DataFrame.row_count).
    pub fn row_count(&self) -> usize {
        self.df.row_count()
    }

    /// Borrowed slice of a numeric column (doesn't build a per-row HashMap).
    pub fn numeric_column(&self, name: &str) -> Option<&[f64]> {
        self.df.get_numeric_column(name)
    }

    /// Borrowed slice of a string (categorical) column, or `None` if the column is
    /// absent or numeric.
    pub fn string_column(&self, name: &str) -> Option<&[String]> {
        self.df.get_string_column(name)
    }

    /// Feasibility view. Centralizes whether the `is_feasible` column exists, its threshold, and
    /// the "no column = all rows feasible" fallback logic.
    pub fn feasibility(&self) -> tdashboard_analysis::dataframe::Feasibility<'_> {
        self.df.feasibility()
    }

    /// Resolves multiple column names to borrowed slices at once (None for missing columns).
    pub fn numeric_columns(&self, names: &[String]) -> Vec<Option<&[f64]>> {
        names.iter().map(|name| self.numeric_column(name)).collect()
    }

    /// One display column per attribute key, in deterministic order.
    pub fn user_attribute_names(&self) -> Vec<&str> {
        self.df.user_attr_names().collect()
    }

    /// Base columns are always present. Expanded array items follow their key.
    pub fn user_attribute_columns(
        &self,
        expand_arrays: bool,
    ) -> Vec<UserAttributeDisplayColumn<'_>> {
        let mut columns = Vec::new();
        for key in self.df.user_attr_names() {
            columns.push(UserAttributeDisplayColumn {
                key,
                array_index: None,
            });
            if expand_arrays {
                for index in 0..self.df.user_attr_array_len(key).unwrap_or(0) {
                    columns.push(UserAttributeDisplayColumn {
                        key,
                        array_index: Some(index),
                    });
                }
            }
        }
        columns
    }

    pub fn has_array_user_attributes(&self) -> bool {
        self.df
            .user_attr_names()
            .any(|key| self.df.user_attr_array_len(key).is_some_and(|len| len > 0))
    }

    /// Parameter column names.
    pub fn param_names(&self) -> &[String] {
        self.df.param_col_names()
    }

    /// Objective column names.
    pub fn objective_names(&self) -> &[String] {
        self.df.objective_col_names()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum ColormapName {
    Viridis,
    Plasma,
    Jet,
    Turbo,
    Inferno,
    Coolwarm,
    Spectral,
    Cividis,
    BlueYellow,
}

impl ColormapName {
    pub fn label(&self) -> &str {
        match self {
            Self::Viridis => "Viridis",
            Self::Plasma => "Plasma",
            Self::Jet => "Jet",
            Self::Turbo => "Turbo",
            Self::Inferno => "Inferno",
            Self::Coolwarm => "Coolwarm",
            Self::Spectral => "Spectral",
            Self::Cividis => "Cividis",
            Self::BlueYellow => "Blue-Yellow",
        }
    }

    pub fn all() -> &'static [ColormapName] {
        &[
            Self::Viridis,
            Self::Plasma,
            Self::Jet,
            Self::Turbo,
            Self::Inferno,
            Self::Coolwarm,
            Self::Spectral,
            Self::Cividis,
            Self::BlueYellow,
        ]
    }
}
