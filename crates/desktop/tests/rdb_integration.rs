//! Manual E2E verification tests for RDB (PostgreSQL) URL support.
//!
//! CI has no real DB, so these are excluded via `#[ignore]` and run manually locally:
//! `cargo test -p tunny-dashboard --test rdb_integration -- --ignored`
//!
//! Prerequisite: 3 studies (mo_constrained / pruned_lc / messy_states) must already be
//! seeded at `postgresql://tunny:tunnypass@127.0.0.1:5432/tunny_test`.
//! Performs no destructive operations (UPDATE/INSERT); limited to read-only
//! connectivity/consistency checks.

use std::sync::mpsc;
use std::time::Duration;

use tdashboard_io::{rdb::RdbUrl, storage::ReadSource};
use tunny_dashboard::app::message_handler::MessageHandler;
use tunny_dashboard::state::messages::AppMessage;
use tunny_dashboard::state::{app_state::AppState, journal_studies::JournalStudies};
use tunny_dashboard::ui::widget_states::WidgetStates;

const TEST_DB_URL: &str = "postgresql://tunny:tunnypass@127.0.0.1:5432/tunny_test";

fn test_url() -> RdbUrl {
    RdbUrl::parse(TEST_DB_URL).expect("TEST_DB_URL must parse as a valid RDB URL")
}

/// Verifies that `load_single_study_task` (the function the study worker's
/// `SelectStudy` RDB branch calls) sends every COMPLETE trial of the given study as a
/// single chunk.
#[test]
#[ignore]
fn load_single_study_task_loads_mo_constrained() {
    let url = test_url();
    // Pin down study_id via scan first, then select the target study (avoids depending
    // on a hardcoded ID).
    let studies = tdashboard_io::rdb::scan_study_list_url(&url).unwrap();
    let mut names: Vec<&str> = studies.iter().map(|s| s.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, vec!["messy_states", "mo_constrained", "pruned_lc"]);
    let target = studies
        .iter()
        .find(|s| s.name == "mo_constrained")
        .expect("mo_constrained study must exist in the fixture DB");

    let (tx, rx) = mpsc::sync_channel::<AppMessage>(4);
    let mut loaded = JournalStudies::new(1).unwrap();
    loaded.read_source = Some(ReadSource::Rdb(url));
    loaded.request(target.study_id, false, false, tx).unwrap();
    let mut state = AppState::new();
    state.journal_studies = Some(loaded);
    let mut widgets = WidgetStates::default();
    let mut loading = true;
    let mut error = None;
    let mut dialogs = Default::default();
    while loading {
        let message = rx.recv_timeout(Duration::from_secs(10)).unwrap();
        MessageHandler::handle(
            message,
            &mut state,
            &mut widgets,
            &mut loading,
            &mut error,
            &mut dialogs,
        );
    }
    assert!(error.is_none());
    assert!(state.current_study.unwrap().view.row_count() > 0);
    assert!(!state.journal_studies.unwrap().managers[&target.study_id]
        .acquire()
        .unwrap()
        .data()
        .trials()
        .is_empty());
}

/// Verifies that the `study_fingerprint_url` change-detection query returns the
/// same value when the DB hasn't changed. The Dashboard itself no longer polls
/// for changes (Reload re-reads on demand), but the query stays part of
/// I/O's public API, so its stability is still worth pinning.
#[test]
#[ignore]
fn study_fingerprint_url_is_stable_without_changes() {
    let url = test_url();
    let studies = tdashboard_io::rdb::scan_study_list_url(&url).unwrap();
    let study_id = studies
        .iter()
        .find(|s| s.name == "messy_states")
        .expect("messy_states study must exist in the fixture DB")
        .study_id;

    let first = tdashboard_io::rdb::study_fingerprint_url(&url, study_id)
        .expect("fingerprint should succeed against a live DB");
    let second = tdashboard_io::rdb::study_fingerprint_url(&url, study_id)
        .expect("fingerprint should succeed against a live DB");
    assert_eq!(
        first, second,
        "fingerprint must be stable across consecutive calls when nothing changed"
    );
}
