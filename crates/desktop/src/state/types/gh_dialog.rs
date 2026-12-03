use std::path::PathBuf;

// ============================================================
// .ghx D&D -> optimization setup modal / background run state
// ============================================================

/// State of the optimization setup dialog opened via .ghx D&D.
///
/// While `AppState::gh_opt_dialog` is `Some`, `ghx_opt_modal` displays and edits this state.
/// The side that receives [`GhxOptAction::Run`](crate::ui::widgets::common::ghx_opt_modal::GhxOptAction)
/// (app.rs) assembles `GhRunConfig` / `ComputeConfig` from it.
#[derive(Debug, Clone)]
pub struct GhOptDialogState {
    /// Absolute path of the .ghx file selected via D&D / Open.
    pub ghx_path: PathBuf,
    /// The original full .ghx XML text (passed as-is to `build_compute_definition` on Run).
    pub ghx_text: String,
    /// Extraction result from `extract_problem` (variables, objectives, warnings).
    pub problem: tdashboard_optimization_runner::gh::GhProblem,
    /// Per-objective maximize flag (same order and length as `problem.objectives`, default false = Minimize).
    pub maximize: Vec<bool>,
    /// Study name used to keep it unique within the journal (default: "<ghx stem>-<last 6 digits of unix seconds>").
    pub study_name: String,
    /// Explicit recording-only reuse; defaults to false.
    pub load_if_exists: bool,
    /// Output journal path (default: "<stem>_optuna.log" in the same directory as the ghx).
    pub journal_path: String,
    pub prefs: GhComputePrefs,
    /// Display text for when Run fails (errors from `build_compute_definition` / `prepare_gh_run`).
    pub error: Option<String>,
}

/// Sampler selection for a .ghx optimization run (maps onto
/// `tdashboard_optimization_runner::gh::GhSampler`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum GhSamplerChoice {
    Nsga2,
    Random,
    /// Adaptive surrogate loop (random bootstrap → fit → EI/EHVI suggest →
    /// evaluate → refit).
    BoGpFitc,
    BoGpVfe,
    CmaEs,
}

impl GhSamplerChoice {
    pub const ALL: [Self; 5] = [
        Self::Nsga2,
        Self::CmaEs,
        Self::BoGpFitc,
        Self::BoGpVfe,
        Self::Random,
    ];

    pub fn supports_objectives(self, count: usize) -> bool {
        self != Self::CmaEs || count == 1
    }

    pub fn label(&self) -> &'static str {
        match self {
            GhSamplerChoice::Nsga2 => "NSGA-II",
            GhSamplerChoice::Random => "Random",
            GhSamplerChoice::BoGpFitc => "BO-GP-FITC",
            GhSamplerChoice::BoGpVfe => "BO-GP-VFE",
            GhSamplerChoice::CmaEs => "CMA-ES",
        }
    }

    pub fn to_core(self) -> tdashboard_optimization_runner::gh::GhSampler {
        match self {
            GhSamplerChoice::Nsga2 => tdashboard_optimization_runner::gh::GhSampler::Nsga2,
            GhSamplerChoice::Random => tdashboard_optimization_runner::gh::GhSampler::Random,
            GhSamplerChoice::BoGpFitc => tdashboard_optimization_runner::gh::GhSampler::BoGpFitc,
            GhSamplerChoice::BoGpVfe => tdashboard_optimization_runner::gh::GhSampler::BoGpVfe,
            GhSamplerChoice::CmaEs => tdashboard_optimization_runner::gh::GhSampler::CmaEs,
        }
    }
}

/// User preferences for the .ghx optimization setup, persisted across app
/// sessions (eframe storage). Captured from the dialog when a run starts and
/// applied as defaults the next time the dialog opens, so the Compute
/// connection (EXE path, port, …) and sampler settings don't have to be
/// re-entered every session.
///
/// Per-file values (study name, journal path, directions) are intentionally
/// not persisted — they are derived from the dropped .ghx.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct GhComputePrefs {
    /// EXE mode lets the app manage the Rhino.Compute process lifecycle.
    pub compute_use_exe: bool,
    pub compute_exe_path: String,
    /// The server URL field also accepts a pasted EXE path, classified at run time.
    pub compute_url: String,
    pub compute_port: u16,
    pub api_key: String,
    pub max_parallel: usize,
    pub sampler: GhSamplerChoice,
    pub n_trials: usize,
    pub population_size: usize,
    pub generations: usize,
    pub cma_generations: usize,
    /// Bootstrap trials before the first fit. The runner enforces the surrogate minimum.
    pub adaptive_initial: usize,
    pub adaptive_batch: usize,
    pub adaptive_iterations: usize,
    pub adaptive_early_stop: bool,
    /// Consecutive low-improvement iterations before stopping.
    pub adaptive_patience: usize,
    pub adaptive_min_improvement_pct: f64,
    pub seed: u64,
}

impl Default for GhComputePrefs {
    fn default() -> Self {
        Self {
            compute_use_exe: true,
            compute_exe_path: String::new(),
            compute_url: "http://localhost:6500".to_string(),
            compute_port: 6500,
            api_key: String::new(),
            max_parallel: 4,
            sampler: GhSamplerChoice::Nsga2,
            n_trials: 50,
            population_size: 16,
            generations: 10,
            cma_generations: 10,
            adaptive_initial: 10,
            adaptive_batch: 4,
            adaptive_iterations: 10,
            adaptive_early_stop: false,
            adaptive_patience: 3,
            adaptive_min_improvement_pct: 1.0,
            seed: 42,
        }
    }
}

impl GhOptDialogState {
    /// Builds the dialog after .ghx extraction using the last confirmed preferences.
    pub fn new(
        ghx_path: PathBuf,
        ghx_text: String,
        problem: tdashboard_optimization_runner::gh::GhProblem,
        mut prefs: GhComputePrefs,
    ) -> Self {
        let stem = ghx_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("gh_opt")
            .to_string();
        let secs_suffix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() % 1_000_000)
            .unwrap_or(0);
        let study_name = format!("{stem}-{secs_suffix:06}");
        let journal_path = ghx_path
            .parent()
            .map(|dir| dir.join(format!("{stem}_optuna.log")))
            .unwrap_or_else(|| PathBuf::from(format!("{stem}_optuna.log")))
            .to_string_lossy()
            .into_owned();
        let maximize = vec![false; problem.objectives.len()];
        // Saved preferences can be hand-edited outside the dialog controls.
        prefs.max_parallel = prefs.max_parallel.clamp(1, 16);
        prefs.n_trials = prefs.n_trials.max(1);
        prefs.population_size = prefs.population_size.max(1);
        prefs.generations = prefs.generations.max(1);
        prefs.cma_generations = prefs.cma_generations.max(1);
        prefs.adaptive_initial = prefs.adaptive_initial.max(1);
        prefs.adaptive_batch = prefs.adaptive_batch.max(1);
        prefs.adaptive_iterations = prefs.adaptive_iterations.max(1);
        prefs.adaptive_patience = prefs.adaptive_patience.max(1);
        prefs.adaptive_min_improvement_pct = prefs.adaptive_min_improvement_pct.clamp(0.0, 100.0);
        Self {
            ghx_path,
            ghx_text,
            problem,
            maximize,
            study_name,
            load_if_exists: false,
            journal_path,
            prefs,
            error: None,
        }
    }
}

/// State of a running .ghx optimization (used by the non-modal progress overlay).
///
/// While `AppState::gh_opt_run` is `Some`, the progress overlay (app.rs) is displayed.
/// `progress` is a handle shared with the background thread running `run_prepared`;
/// progress is read via `snapshot()` and cancellation requested via `request_cancel()`.
/// `#[derive(Debug)]` isn't possible because `FitProgress` doesn't implement `Debug`
/// (the same constraint as other existing progress-holding fields like `SurrogateOptState::fit_progress`).
/// Since `AppState` derives `Debug`, a manual implementation is provided here that
/// substitutes a placeholder for `progress`.
#[derive(Clone)]
pub struct GhOptRunState {
    pub progress: tdashboard_analysis::surrogate_opt::FitProgress,
    pub journal_path: PathBuf,
    pub study_name: String,
    /// `None` = running. `Some` = finished (success message or error string).
    pub finished: Option<Result<String, String>>,
}

impl std::fmt::Debug for GhOptRunState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GhOptRunState")
            .field("progress", &"FitProgress { .. }")
            .field("journal_path", &self.journal_path)
            .field("study_name", &self.study_name)
            .field("finished", &self.finished)
            .finish()
    }
}
