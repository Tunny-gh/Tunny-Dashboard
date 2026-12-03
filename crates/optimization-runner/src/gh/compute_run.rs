//! Compute launch and lifetime around the existing Grasshopper optimization loop.
use std::path::Path;

use tdashboard_analysis::surrogate_opt::FitProgress;

use super::{
    build_compute_definition, prepare_gh_run, run_prepared, start_compute_server, ComputeConfig,
    ComputeDefinition, ComputeEvaluator, ComputeTarget, GhProblem, GhRunConfig, GhRunSummary,
    PreparedGhRun,
};

/// Connection and local-launch settings confirmed by the caller.
pub struct ComputeLaunchConfig {
    pub target: ComputeTarget,
    pub port: u16,
    pub startup_timeout_secs: u64,
    pub api_key: Option<String>,
    pub max_parallel: usize,
}

/// A synchronous preparation: the study already exists before the worker starts.
pub struct PreparedComputeRun {
    run: PreparedGhRun,
    definition: ComputeDefinition,
    definition_pointer: Option<String>,
}

/// Builds the injected definition, persists it beside the journal (best-effort),
/// then creates the study. Validation and error ordering match the GUI launch path.
pub fn prepare_compute_run(
    journal_path: &Path,
    ghx: &str,
    problem: &GhProblem,
    config: &GhRunConfig,
) -> Result<PreparedComputeRun, String> {
    let definition = build_compute_definition(ghx, problem)?;
    let compute_path = journal_path.with_extension("compute.ghx");
    let absolute = std::path::absolute(&compute_path).unwrap_or(compute_path);
    let definition_pointer = std::fs::write(&absolute, &definition.ghx)
        .ok()
        .map(|()| absolute.to_string_lossy().into_owned());
    let run = prepare_gh_run(journal_path, problem, config)?;
    Ok(PreparedComputeRun {
        run,
        definition,
        definition_pointer,
    })
}

impl PreparedComputeRun {
    /// Runs on a worker, retaining a locally launched Compute server until the
    /// optimization ends. Remote servers receive the embedded definition only;
    /// a file pointer is valid only for the local EXE target.
    pub fn run(
        &self,
        problem: &GhProblem,
        config: &GhRunConfig,
        launch: ComputeLaunchConfig,
        progress: &FitProgress,
    ) -> Result<GhRunSummary, String> {
        let (server_url, local_server) = match launch.target {
            ComputeTarget::Url(url) => (url, None),
            ComputeTarget::Exe(path) => {
                progress.set_stage("Starting rhino.compute…");
                let handle =
                    start_compute_server(&path, launch.port, launch.startup_timeout_secs, &|| {
                        progress.is_cancelled()
                    })?;
                (handle.url().to_string(), Some(handle))
            }
        };
        let compute_config = ComputeConfig {
            server_url,
            api_key: launch.api_key,
            max_parallel: launch.max_parallel,
            ..ComputeConfig::default()
        };
        let mut evaluator = ComputeEvaluator::new(&compute_config, &self.definition);
        if let (Some(_), Some(pointer)) = (&local_server, &self.definition_pointer) {
            evaluator = evaluator.with_definition_pointer(pointer.clone());
        }
        run_prepared(&self.run, problem, &evaluator, config, progress)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gh::{extract_problem, fixtures::sample_ghx, GhSampler, GhStopReason};
    use tdashboard_io::journal::parser::OptimizationDirection;

    fn config() -> GhRunConfig {
        GhRunConfig {
            directions: vec![OptimizationDirection::Minimize; 2],
            sampler: GhSampler::Random,
            n_trials: 1,
            ..Default::default()
        }
    }

    #[test]
    fn duplicate_rejection_keeps_journal_but_does_not_roll_back_sidecar() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("run.log");
        let ghx = sample_ghx();
        let problem = extract_problem(&ghx).unwrap();
        let cfg = config();
        drop(prepare_compute_run(&path, &ghx, &problem, &cfg).unwrap());
        let prefix = std::fs::read(&path).unwrap();
        let sidecar = path.with_extension("compute.ghx");
        std::fs::remove_file(&sidecar).unwrap();
        let err = prepare_compute_run(&path, &ghx, &problem, &cfg)
            .err()
            .unwrap();
        assert!(err.contains("already exists"));
        assert_eq!(std::fs::read(&path).unwrap(), prefix);
        assert!(
            sidecar.exists(),
            "Definition persistence precedes Journal validation, not a filesystem transaction"
        );
    }

    #[test]
    fn preparation_preserves_error_order_and_best_effort_definition_write() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("run.log");
        let problem = extract_problem(&sample_ghx()).unwrap();
        assert!(prepare_compute_run(&path, "broken", &problem, &config()).is_err());
        assert!(!path.exists());
        let mut invalid = config();
        invalid.directions.clear();
        let error = prepare_compute_run(&path, &sample_ghx(), &problem, &invalid)
            .err()
            .unwrap();
        assert!(
            error.contains("does not match the number of objectives"),
            "{error}"
        );
        assert!(!path.exists());
        let definition_path = path.with_extension("compute.ghx");
        assert!(std::fs::read_to_string(&definition_path)
            .unwrap()
            .contains("RH_IN:span"));
        // A directory at the sidecar destination forces a write failure without
        // relying on platform-specific permissions or elevated-user behavior.
        std::fs::remove_file(&definition_path).unwrap();
        std::fs::create_dir(&definition_path).unwrap();
        let prep = prepare_compute_run(&path, &sample_ghx(), &problem, &config()).unwrap();
        assert!(prep.definition_pointer.is_none());
        let progress = FitProgress::new();
        progress.request_cancel();
        let summary = prep
            .run(
                &problem,
                &config(),
                ComputeLaunchConfig {
                    target: ComputeTarget::Url("http://127.0.0.1:1".into()),
                    port: 8081,
                    startup_timeout_secs: 1,
                    api_key: None,
                    max_parallel: 1,
                },
                &progress,
            )
            .unwrap();
        assert_eq!(summary.stop_reason, GhStopReason::Cancelled);
        assert_eq!(summary.completed, 0);
    }

    #[test]
    fn local_launch_failure_preserves_prepared_journal() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("run.log");
        let problem = extract_problem(&sample_ghx()).unwrap();
        let prep = prepare_compute_run(&path, &sample_ghx(), &problem, &config()).unwrap();
        let before = std::fs::read(&path).unwrap();
        let error = prep
            .run(
                &problem,
                &config(),
                ComputeLaunchConfig {
                    target: ComputeTarget::Exe(dir.path().join("missing.exe")),
                    port: 8081,
                    startup_timeout_secs: 1,
                    api_key: None,
                    max_parallel: 1,
                },
                &FitProgress::new(),
            )
            .unwrap_err();
        assert!(
            error.contains("executable not found") && error.contains("missing.exe"),
            "{error}"
        );
        assert_eq!(std::fs::read(path).unwrap(), before);
    }
}
