//! Per-trial recording shared by the generic and Grasshopper sampler loops.
use crate::evaluation::{AttrValue, Evaluation, Evaluator, FAIL_PENALTY};
use crate::problem::Problem;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use tdashboard_analysis::surrogate_opt::FitProgress;
use tdashboard_io::journal::writer::{JournalWriter, ParamDistribution};
use tdashboard_study::{Direction, TrialState};

/// Evaluates one trial and records it to the journal. Shared across parallel
/// evaluation threads.
pub(crate) struct TrialRecorder<'a> {
    writer: &'a Mutex<JournalWriter>,
    study_id: u32,
    problem: &'a Problem,
    directions: &'a [Direction],
    evaluator: &'a dyn Evaluator,
    progress: &'a FitProgress,
    completed: AtomicUsize,
    failed: AtomicUsize,
    io_error: Mutex<Option<String>>,
}

impl<'a> TrialRecorder<'a> {
    pub(crate) fn new(
        writer: &'a Mutex<JournalWriter>,
        study_id: u32,
        problem: &'a Problem,
        directions: &'a [Direction],
        evaluator: &'a dyn Evaluator,
        progress: &'a FitProgress,
    ) -> Self {
        Self {
            writer,
            study_id,
            problem,
            directions,
            evaluator,
            progress,
            completed: AtomicUsize::new(0),
            failed: AtomicUsize::new(0),
            io_error: Mutex::new(None),
        }
    }

    pub(crate) fn finish(self) -> Result<(usize, usize), String> {
        if let Some(error) = self
            .io_error
            .into_inner()
            .unwrap_or_else(|e| e.into_inner())
        {
            return Err(error);
        }
        Ok((self.completed.into_inner(), self.failed.into_inner()))
    }

    /// Evaluates a normalized point, records the trial, and returns the
    /// minimize-convention fitness for the sampler.
    pub(crate) fn eval_signed(&self, x_norm: &[f64]) -> Vec<f64> {
        let n_obj = self.directions.len();
        if self.progress.is_cancelled() || self.has_io_error() {
            return vec![FAIL_PENALTY; n_obj];
        }
        let values = self.problem.denormalize(x_norm);
        self.evaluate_and_record(&values)
            .map(|eval| eval.fitness(self.directions))
            .unwrap_or_else(|| vec![FAIL_PENALTY; n_obj])
    }

    /// Evaluates real-unit values, records COMPLETE (with constraints/attrs) or
    /// FAIL, and returns the evaluation on success (`None` on any non-success).
    pub(crate) fn evaluate_and_record(&self, values: &[f64]) -> Option<Evaluation> {
        let n_obj = self.directions.len();
        if self.progress.is_cancelled() || self.has_io_error() {
            return None;
        }
        let trial_id = match self.begin_trial(values) {
            Ok(id) => id,
            Err(e) => {
                self.set_io_error(e);
                return None;
            }
        };
        match self.evaluator.evaluate(values) {
            Ok(eval) => {
                if let Err(reason) = eval.validate(
                    n_obj,
                    self.problem.constraint_names.len(),
                    self.problem.attribute_names.len(),
                ) {
                    self.record_failure(trial_id, reason);
                    return None;
                }
                if let Err(e) = self.finish_complete(trial_id, &eval) {
                    self.set_io_error(e);
                    return None;
                }
                self.completed.fetch_add(1, Ordering::Relaxed);
                self.progress.inc_done();
                Some(eval)
            }
            Err(e) => {
                self.record_failure(trial_id, e);
                None
            }
        }
    }

    fn begin_trial(&self, values: &[f64]) -> Result<u32, String> {
        let mut writer = self.writer.lock().unwrap_or_else(|e| e.into_inner());
        let trial_id = writer.create_trial(self.study_id)?;
        for (var, value) in self.problem.variables.iter().zip(values) {
            let dist = if var.is_integer {
                ParamDistribution::Int {
                    low: var.low.round() as i64,
                    high: var.high.round() as i64,
                }
            } else {
                ParamDistribution::Float {
                    low: var.low,
                    high: var.high,
                }
            };
            writer.set_trial_param(trial_id, &var.name, *value, &dist)?;
        }
        Ok(trial_id)
    }

    fn finish_fail(&self, trial_id: u32) -> Result<(), String> {
        self.writer
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .finish_trial(trial_id, TrialState::Fail, &[])
    }

    /// Keep all outcome records under a single writer lock so another
    /// evaluation cannot interleave its attributes with this completion.
    fn finish_complete(&self, trial_id: u32, eval: &Evaluation) -> Result<(), String> {
        let mut writer = self.writer.lock().unwrap_or_else(|e| e.into_inner());
        for (name, &value) in self.problem.constraint_names.iter().zip(&eval.constraints) {
            writer.set_trial_constraint(trial_id, name, value)?;
        }
        for (name, value) in self.problem.attribute_names.iter().zip(&eval.attributes) {
            let json = match value {
                Some(AttrValue::Number(v)) if v.is_finite() => serde_json::json!(v),
                Some(AttrValue::Number(_)) | None => continue,
                Some(AttrValue::Text(s)) => serde_json::json!(s),
            };
            writer.set_trial_user_attr(trial_id, name, &json)?;
        }
        writer.finish_trial(trial_id, TrialState::Complete, &eval.objectives)
    }

    fn record_failure(&self, trial_id: u32, reason: String) {
        if let Err(e) = self.finish_fail(trial_id) {
            self.set_io_error(e);
            return;
        }
        self.failed.fetch_add(1, Ordering::Relaxed);
        self.progress.inc_done();
        let short: String = reason.chars().take(120).collect();
        self.progress
            .set_stage(format!("Evaluation errors: {short}"));
    }

    pub(crate) fn has_io_error(&self) -> bool {
        self.io_error
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
    }

    fn set_io_error(&self, e: String) {
        let mut guard = self.io_error.lock().unwrap_or_else(|e| e.into_inner());
        guard.get_or_insert(e);
    }
}
