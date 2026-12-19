//! Self-contained optimization runner (no Python / Optuna at runtime).
//!
//! Drives a sampler loop over an arbitrary [`Evaluator`] and writes every trial
//! to an Optuna-compatible journal using the dashboard's own Rust writer, so an
//! optimization runs with **only the Dashboard and the target process** — the
//! samplers (Random / NSGA-II) are Rust implementations and the journal is just
//! a file format, with no dependency on the Optuna Python package.
//!
//! This generalizes the Grasshopper runner (`crate::gh::runner`) so any
//! evaluator — an external command via [`crate::process::ProcessEvaluator`], a
//! mock, or Rhino.Compute — can be optimized the same way. The problem is
//! described by real-valued [`Variable`] ranges; the runner normalizes to
//! `[0,1]^d` internally (the convention the samplers use) and denormalizes back
//! to real units (with per-variable rounding) before each evaluation.
//!
//! Usage mirrors the GH runner: [`prepare_run`] creates the study (so the
//! journal can be opened for live updates immediately), then [`run_prepared`]
//! blocks on the sampler loop.

use std::path::Path;
use std::sync::Mutex;

use rayon::prelude::*;

use tdashboard_analysis::math::rng::SeededRng;
use tdashboard_analysis::surrogate_opt::optimizers::nsga2::{nsga2_minimize, Nsga2Config};
use tdashboard_analysis::surrogate_opt::FitProgress;
use tdashboard_io::journal::writer::JournalWriter;
use tdashboard_study::Direction;

pub use crate::evaluation::{AttrValue, Evaluation, Evaluator};
pub use crate::problem::{Problem, Variable};
use crate::recorder::TrialRecorder;

/// The kind of sampler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sampler {
    /// Uniform random sampling (trial count = `n_trials`).
    Random,
    /// NSGA-II (trial count = even population × (generations + 1)).
    Nsga2,
}

/// Configuration for a run.
#[derive(Debug, Clone)]
pub struct RunConfig {
    pub study_name: String,
    /// Reuse a compatible Study for recording only; each optimizer starts fresh.
    pub load_if_exists: bool,
    /// Direction per objective (same count/order as `Problem.objective_names`).
    pub directions: Vec<Direction>,
    pub sampler: Sampler,
    pub n_trials: usize,
    pub population_size: usize,
    pub generations: usize,
    pub seed: u64,
}

impl Default for RunConfig {
    fn default() -> Self {
        Self {
            study_name: "optimization".to_string(),
            load_if_exists: false,
            directions: Vec::new(),
            sampler: Sampler::Nsga2,
            n_trials: 50,
            population_size: 16,
            generations: 10,
            seed: 42,
        }
    }
}

/// Summary of a run.
#[derive(Debug, Clone)]
pub struct RunSummary {
    pub study_id: u32,
    pub completed: usize,
    pub failed: usize,
    pub cancelled: bool,
}

/// A prepared run: the journal writer with the recording Study resolved.
pub struct PreparedRun {
    writer: Mutex<JournalWriter>,
    study_id: u32,
}

impl PreparedRun {
    pub fn study_id(&self) -> u32 {
        self.study_id
    }
}

/// Opens the journal and creates or explicitly reuses the recording Study. The
/// study exists immediately, so the caller can open the journal for live
/// updates before [`run_prepared`] starts. Duplicate names default to an error;
/// `load_if_exists` requires matching objective count and ordered directions.
/// Reuse preserves existing labels and records, but starts a fresh optimizer.
pub fn prepare_run(
    journal_path: &Path,
    problem: &Problem,
    cfg: &RunConfig,
) -> Result<PreparedRun, String> {
    if cfg.directions.len() != problem.objective_names.len() {
        return Err(format!(
            "directions ({}) do not match objectives ({})",
            cfg.directions.len(),
            problem.objective_names.len()
        ));
    }
    if problem.variables.is_empty() {
        return Err("no variables".to_string());
    }
    crate::validate_constraint_names(problem.constraint_names.iter().map(String::as_str))?;
    let mut writer = JournalWriter::open(journal_path)?;
    let study_id = writer.create_study_with_options(
        &cfg.study_name,
        &cfg.directions,
        &problem.objective_names,
        cfg.load_if_exists,
    )?;
    Ok(PreparedRun {
        writer: Mutex::new(writer),
        study_id,
    })
}

/// The main optimization loop (blocking; call from a background thread). Every
/// trial is written to the journal; evaluation failures are recorded as FAIL
/// and fed a penalty fitness so the sampler continues. Returns `Err` only when
/// writing to the journal fails.
pub fn run_prepared(
    prep: &PreparedRun,
    problem: &Problem,
    evaluator: &dyn Evaluator,
    cfg: &RunConfig,
    progress: &FitProgress,
) -> Result<RunSummary, String> {
    let recorder = TrialRecorder::new(
        &prep.writer,
        prep.study_id,
        problem,
        &cfg.directions,
        evaluator,
        progress,
    );
    let n_dims = problem.variables.len();
    progress.set_stage("Evaluating");

    match cfg.sampler {
        Sampler::Random => {
            let n = cfg.n_trials.max(1);
            progress.set_total(n);
            (0..n).into_par_iter().for_each(|i| {
                let mut rng = SeededRng::from_seed(
                    cfg.seed
                        .wrapping_add((i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)),
                );
                let x: Vec<f64> = (0..n_dims).map(|_| rng.next_f64()).collect();
                recorder.eval_signed(&x);
            });
        }
        Sampler::Nsga2 => {
            let pop_even = (cfg.population_size.max(4) + 1) & !1;
            progress.set_total(pop_even * (cfg.generations + 1));
            let nsga_cfg = Nsga2Config {
                pop_size: cfg.population_size,
                generations: cfg.generations,
                seed: cfg.seed,
                ..Nsga2Config::for_objectives(cfg.directions.len())
            };
            let initial = vec![problem.normalize_current()];
            nsga2_minimize(|x| recorder.eval_signed(x), n_dims, &initial, &nsga_cfg);
        }
    }

    let (completed, failed) = recorder
        .finish()
        .map_err(|e| format!("aborted because writing to the journal failed: {e}"))?;
    Ok(RunSummary {
        study_id: prep.study_id,
        completed,
        failed,
        cancelled: progress.is_cancelled(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::parse_single_study;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct FnEvaluator<F: Fn(&[f64]) -> Result<Evaluation, String> + Sync>(F);
    impl<F: Fn(&[f64]) -> Result<Evaluation, String> + Sync> Evaluator for FnEvaluator<F> {
        fn evaluate(&self, values: &[f64]) -> Result<Evaluation, String> {
            (self.0)(values)
        }
    }

    fn two_var_problem() -> Problem {
        Problem {
            variables: vec![
                Variable::float("x", 0.0, 10.0, 2),
                Variable::integer("n", 1.0, 5.0),
            ],
            objective_names: vec!["f".to_string()],
            constraint_names: vec!["g".to_string()],
            attribute_names: vec!["area".to_string()],
        }
    }

    fn cfg(sampler: Sampler) -> RunConfig {
        RunConfig {
            study_name: "generic".to_string(),
            load_if_exists: false,
            directions: vec![Direction::Minimize],
            sampler,
            n_trials: 8,
            population_size: 4,
            generations: 1,
            seed: 3,
        }
    }

    #[test]
    fn duplicate_constraint_names_are_rejected_before_recording() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("run.log");
        let mut problem = two_var_problem();
        problem.constraint_names.push("g".into());
        let error = prepare_run(&path, &problem, &cfg(Sampler::Random))
            .err()
            .unwrap();
        assert!(error.contains("duplicate constraint"));
        assert!(!path.exists());
    }

    #[test]
    fn recording_reuse_is_explicit_compatible_and_starts_a_fresh_invocation() {
        for sampler in [Sampler::Random, Sampler::Nsga2] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("run.log");
            let mut problem = two_var_problem();
            let mut config = cfg(sampler);
            assert!(!RunConfig::default().load_if_exists);
            let calls = AtomicUsize::new(0);
            let eval = FnEvaluator(|v: &[f64]| {
                calls.fetch_add(1, Ordering::Relaxed);
                Ok(Evaluation {
                    objectives: vec![v[0]],
                    constraints: vec![v[0] - 8.0],
                    attributes: vec![Some(AttrValue::Number(v[0] * v[1]))],
                })
            });
            let prep = prepare_run(&path, &problem, &config).unwrap();
            let first = run_prepared(&prep, &problem, &eval, &config, &FitProgress::new()).unwrap();
            assert_eq!(first.completed, 8);
            assert_eq!(first.failed, 0);
            drop(prep);
            let prefix = std::fs::read(&path).unwrap();
            assert!(std::str::from_utf8(&prefix)
                .unwrap()
                .contains("\"constraints:g\""));
            assert!(prepare_run(&path, &problem, &config)
                .err()
                .unwrap()
                .contains("already exists"));
            config.load_if_exists = true;
            config.directions[0] = Direction::Maximize;
            assert!(prepare_run(&path, &problem, &config).is_err());
            config.directions.push(Direction::Minimize);
            problem.objective_names.push("extra".into());
            assert!(prepare_run(&path, &problem, &config).is_err());
            assert_eq!(calls.load(Ordering::Relaxed), first.completed);
            assert_eq!(std::fs::read(&path).unwrap(), prefix);
            config.directions = vec![Direction::Minimize];
            problem.objective_names = vec!["new label".into()];
            let prep = prepare_run(&path, &problem, &config).unwrap();
            assert_eq!(prep.study_id(), first.study_id);
            assert_eq!(std::fs::read(&path).unwrap(), prefix);
            let progress = FitProgress::new();
            let second = run_prepared(&prep, &problem, &eval, &config, &progress).unwrap();
            assert_eq!(second.completed, first.completed);
            assert_eq!(progress.snapshot().done, second.completed);
            let bytes = std::fs::read(&path).unwrap();
            assert!(bytes.starts_with(&prefix));
            let (meta, df, extras) = parse_single_study(&bytes, first.study_id).unwrap();
            assert_eq!(meta.objective_names, vec!["f"]);
            assert_eq!(meta.completed_trials, 16);
            assert_eq!(df.row_count(), first.completed + second.completed);
            assert!(df.get_numeric_column("c1").is_some());
            assert!(df.get_numeric_column("area").is_some());
            assert_eq!(
                extras.trials.last().unwrap().trial_number as usize,
                df.row_count() - 1
            );
            let mut first_points = df.get_numeric_column("x").unwrap()[..first.completed].to_vec();
            let mut second_points = df.get_numeric_column("x").unwrap()[first.completed..].to_vec();
            first_points.sort_by(f64::total_cmp);
            second_points.sort_by(f64::total_cmp);
            assert_eq!(first_points, second_points);
            drop(prep);
            config.study_name = "other".into();
            assert_eq!(prepare_run(&path, &problem, &config).unwrap().study_id(), 1);
        }
    }

    #[test]
    fn evaluation_errors_recorded_as_fail() {
        let problem = two_var_problem();
        let dir = tempfile::tempdir().unwrap();
        let journal = dir.path().join("run.log");
        let eval = FnEvaluator(|_: &[f64]| Err("boom".to_string()));
        let prep = prepare_run(&journal, &problem, &cfg(Sampler::Random)).unwrap();
        let progress = FitProgress::new();
        let summary =
            run_prepared(&prep, &problem, &eval, &cfg(Sampler::Random), &progress).unwrap();
        assert_eq!(summary.completed, 0);
        assert_eq!(summary.failed, 8);
    }

    #[test]
    fn seeds_bounds_rounding_and_method_objective_combinations() {
        for sampler in [Sampler::Random, Sampler::Nsga2] {
            for multi in [false, true] {
                let mut problem = two_var_problem();
                problem.constraint_names.clear();
                problem.attribute_names.clear();
                let mut config = cfg(sampler);
                if multi {
                    problem.objective_names.push("second".into());
                    config.directions.push(Direction::Maximize);
                }
                let run = |seed| {
                    let dir = tempfile::tempdir().unwrap();
                    let path = dir.path().join("run.log");
                    let mut config = config.clone();
                    config.seed = seed;
                    let prep = prepare_run(&path, &problem, &config).unwrap();
                    let eval = FnEvaluator(|v: &[f64]| {
                        Ok(Evaluation {
                            objectives: if multi {
                                vec![v[0] + v[1], v[0] - v[1]]
                            } else {
                                vec![v[0] + v[1]]
                            },
                            constraints: vec![],
                            attributes: vec![],
                        })
                    });
                    let summary =
                        run_prepared(&prep, &problem, &eval, &config, &FitProgress::new()).unwrap();
                    assert_eq!(summary.completed, 8);
                    assert_eq!(summary.failed, 0);
                    let (_, df, _) = parse_single_study(&std::fs::read(path).unwrap(), 0).unwrap();
                    let mut points = df
                        .get_numeric_column("x")
                        .unwrap()
                        .iter()
                        .zip(df.get_numeric_column("n").unwrap())
                        .map(|(&x, &n)| {
                            assert!((0.0..=10.0).contains(&x));
                            assert!((x * 100.0 - (x * 100.0).round()).abs() < 1e-9);
                            assert!((1.0..=5.0).contains(&n));
                            assert_eq!(n, n.round());
                            (x, n)
                        })
                        .collect::<Vec<_>>();
                    points.sort_by(|a, b| a.partial_cmp(b).unwrap());
                    points
                };
                let first = run(3);
                assert_eq!(first, run(3));
                assert_ne!(first, run(4));
            }
        }
    }

    #[test]
    fn penalty_fitness_does_not_replace_recorded_values_or_global_ids() {
        let problem = two_var_problem();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("run.log");
        let config = cfg(Sampler::Random);
        let prep = prepare_run(&path, &problem, &config).unwrap();
        let progress = FitProgress::new();
        let eval = FnEvaluator(|_: &[f64]| {
            Ok(Evaluation {
                objectives: vec![-123.0],
                constraints: vec![2.0],
                attributes: vec![None],
            })
        });
        let recorder = TrialRecorder::new(
            &prep.writer,
            prep.study_id,
            &problem,
            &config.directions,
            &eval,
            &progress,
        );
        assert_eq!(recorder.eval_signed(&[0.5, 0.5]), vec![1_000_000_000_002.0]);
        let mut second_config = config.clone();
        second_config.study_name = "second".into();
        let second = prepare_run(&path, &problem, &second_config).unwrap();
        assert_eq!(second.study_id(), 1);
        run_prepared(&second, &problem, &eval, &config, &progress).unwrap();
        let bytes = std::fs::read(path).unwrap();
        let (_, df, _) = parse_single_study(&bytes, 0).unwrap();
        assert_eq!(df.get_numeric_column("f").unwrap(), &[-123.0]);
        assert_eq!(df.get_numeric_column("c1").unwrap(), &[2.0]);
        let (_, _, extras) = parse_single_study(&bytes, 1).unwrap();
        let mut ids = extras.trials.iter().map(|t| t.trial_id).collect::<Vec<_>>();
        ids.sort();
        assert_eq!(ids, (1..=8).collect::<Vec<_>>());
        assert_eq!(extras.trials.iter().map(|t| t.trial_number).min(), Some(0));
    }

    #[test]
    fn cancellation_and_journal_failures_stop_new_evaluations() {
        for sampler in [Sampler::Random, Sampler::Nsga2] {
            for during in [false, true] {
                let problem = two_var_problem();
                let dir = tempfile::tempdir().unwrap();
                let path = dir.path().join("run.log");
                let config = cfg(sampler);
                let prep = prepare_run(&path, &problem, &config).unwrap();
                let progress = FitProgress::new();
                let calls = AtomicUsize::new(0);
                let eval = FnEvaluator(|_: &[f64]| {
                    calls.fetch_add(1, Ordering::Relaxed);
                    progress.request_cancel();
                    Ok(Evaluation {
                        objectives: vec![1.0],
                        constraints: vec![0.0],
                        attributes: vec![None],
                    })
                });
                if !during {
                    progress.request_cancel();
                }
                let pool = rayon::ThreadPoolBuilder::new()
                    .num_threads(1)
                    .build()
                    .unwrap();
                let summary = pool
                    .install(|| run_prepared(&prep, &problem, &eval, &config, &progress))
                    .unwrap();
                assert!(summary.cancelled);
                assert_eq!(summary.completed, usize::from(during));
                assert_eq!(calls.load(Ordering::Relaxed), usize::from(during));
                let (_, _, extras) = parse_single_study(&std::fs::read(&path).unwrap(), 0).unwrap();
                assert_eq!(extras.trials.len(), usize::from(during));
            }
            for finish_failure in [false, true] {
                let problem = two_var_problem();
                let dir = tempfile::tempdir().unwrap();
                let path = dir.path().join("run.log");
                let config = cfg(sampler);
                assert!(prepare_run(dir.path(), &problem, &config).is_err());
                let prep = prepare_run(&path, &problem, &config).unwrap();
                let replace = || {
                    prep.writer
                        .lock()
                        .unwrap()
                        .replace_file_for_test(std::fs::File::open(&path).unwrap())
                };
                if !finish_failure {
                    replace();
                }
                let calls = AtomicUsize::new(0);
                let eval = FnEvaluator(|_: &[f64]| {
                    calls.fetch_add(1, Ordering::Relaxed);
                    replace();
                    Ok(Evaluation {
                        objectives: vec![1.0],
                        constraints: vec![0.0],
                        attributes: vec![None],
                    })
                });
                let pool = rayon::ThreadPoolBuilder::new()
                    .num_threads(1)
                    .build()
                    .unwrap();
                let err = pool
                    .install(|| run_prepared(&prep, &problem, &eval, &config, &FitProgress::new()))
                    .unwrap_err();
                assert!(err.contains("writing to the journal failed"), "{err}");
                assert_eq!(calls.load(Ordering::Relaxed), usize::from(finish_failure));
                let (_, _, extras) = parse_single_study(&std::fs::read(path).unwrap(), 0).unwrap();
                assert_eq!(extras.trials.len(), usize::from(finish_failure));
                assert!(extras
                    .trials
                    .iter()
                    .all(|t| t.state == tdashboard_analysis::data::extras::TrialState::Running));
            }
        }
    }
}
