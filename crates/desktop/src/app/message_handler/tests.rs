use super::*;

fn make_gh_opt_run_state() -> crate::state::app_state::GhOptRunState {
    crate::state::app_state::GhOptRunState {
        progress: tdashboard_analysis::surrogate_opt::FitProgress::new(),
        journal_path: std::path::PathBuf::from("/tmp/model_optuna.log"),
        study_name: "model-000001".into(),
        finished: None,
    }
}

#[test]
fn gh_opt_finished_ok_formats_success_message() {
    use tdashboard_optimization_runner::gh::{GhRunSummary, GhStopReason};
    let mut app_state = AppState::new();
    let mut widgets = WidgetStates::default();
    let mut is_loading = false;
    let mut load_error = None;
    for (completed, failed, stop_reason, expected) in [
        (
            48,
            2,
            GhStopReason::Completed,
            "Done: 48 trials succeeded / 2 failed",
        ),
        (
            10,
            0,
            GhStopReason::Cancelled,
            "Done: 10 trials succeeded / 0 failed (cancelled)",
        ),
    ] {
        app_state.gh_opt_run = Some(make_gh_opt_run_state());
        MessageHandler::handle(
            AppMessage::GhOptFinished {
                result: Ok(GhRunSummary {
                    study_id: 0,
                    completed,
                    failed,
                    adaptive_diagnostics: vec![],
                    stop_reason,
                }),
            },
            &mut app_state,
            &mut widgets,
            &mut is_loading,
            &mut load_error,
            &mut DialogStates::default(),
        );
        assert_eq!(
            app_state.gh_opt_run.as_ref().unwrap().finished.as_ref(),
            Some(&Ok(expected.to_string()))
        );
    }
}

#[test]
fn gh_opt_finished_err_sets_error_string() {
    let mut app_state = AppState::new();
    let mut widgets = WidgetStates::default();
    let mut is_loading = false;
    let mut load_error = None;
    app_state.gh_opt_run = Some(make_gh_opt_run_state());
    MessageHandler::handle(
        AppMessage::GhOptFinished {
            result: Err("journal write failed".into()),
        },
        &mut app_state,
        &mut widgets,
        &mut is_loading,
        &mut load_error,
        &mut DialogStates::default(),
    );
    assert_eq!(
        app_state.gh_opt_run.as_ref().unwrap().finished.as_ref(),
        Some(&Err("journal write failed".into()))
    );
    app_state.gh_opt_run = None;
    MessageHandler::handle(
        AppMessage::GhOptFinished {
            result: Err("no run".into()),
        },
        &mut app_state,
        &mut widgets,
        &mut is_loading,
        &mut load_error,
        &mut DialogStates::default(),
    );
    assert!(app_state.gh_opt_run.is_none());
    assert!(load_error.is_none());
}
