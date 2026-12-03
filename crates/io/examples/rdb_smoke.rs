//! CLI for manual E2E verification of the RDB backends (SQLite/PostgreSQL/MySQL).
//!
//! ```text
//! cargo run -p tdashboard-io --example rdb_smoke -- <url-or-sqlite-path> [study_id]
//! ```
//!
//! - When `study_id` is omitted: prints the study list (id, name, directions,
//!   completed/total).
//! - When `study_id` is given: prints the resolved metadata, row data, extras
//!   (trial state counts / intermediate value count), and fingerprint.
//!
//! `<url-or-sqlite-path>` accepts either a `postgresql://`/`mysql://`-style URL
//! or a SQLite file path (when `is_rdb_url` is false, it is treated as a local
//! file and falls back to `io::sqlite`). This is a hand-run E2E verification
//! harness for cross-checking the 3 backends against the same data, so the
//! output uses a `key=value` format, one item per line, to withstand diffing
//! against other tools.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use tdashboard_io::journal::parser::OptimizationDirection;
use tdashboard_io::rdb::{
    parse_single_study_rows_url, scan_study_list_url, study_fingerprint_url, RdbUrl,
};
use tdashboard_io::sqlite;
use tdashboard_study::{IdentityAllocator, StudyBatch, StudyKey, TrialState};

fn direction_label(direction: &OptimizationDirection) -> &'static str {
    match direction {
        OptimizationDirection::Minimize => "MINIMIZE",
        OptimizationDirection::Maximize => "MAXIMIZE",
    }
}

fn print_study_list(target: &str) -> Result<(), String> {
    let studies = match RdbUrl::parse(target) {
        Some(url) => scan_study_list_url(&url)?,
        None => sqlite::scan_study_list(Path::new(target))?,
    };
    for study in studies {
        let directions = study
            .directions
            .iter()
            .map(direction_label)
            .collect::<Vec<_>>()
            .join(",");
        println!(
            "study_id={} name={} directions={} completed={} total={}",
            study.study_id, study.name, directions, study.completed_trials, study.total_trials
        );
    }
    Ok(())
}

fn print_study_detail(target: &str, study_id: u32) -> Result<(), String> {
    let is_url = RdbUrl::parse(target);

    let rows = match &is_url {
        Some(url) => parse_single_study_rows_url(url, study_id)?,
        None => sqlite::parse_single_study_rows(Path::new(target), study_id)?,
    };

    println!("study_id={}", rows.meta.study_id);
    println!("name={}", rows.meta.name);
    let directions = rows
        .meta
        .directions
        .iter()
        .map(direction_label)
        .collect::<Vec<_>>()
        .join(",");
    println!("directions={directions}");
    println!("param_names={}", rows.meta.param_names.join(","));
    println!("objective_names={}", rows.meta.objective_names.join(","));
    println!("row_count={}", rows.meta.completed_trials);

    let key = StudyKey {
        source: IdentityAllocator::new()
            .and_then(|mut allocator| allocator.source())
            .map_err(|error| error.to_string())?,
        stored_id: study_id,
    };
    let StudyBatch::Replace { trials, .. } = rows.into_batch(key) else {
        return Err("Expected a whole Study".into());
    };
    let mut state_counts: BTreeMap<&'static str, u32> = BTreeMap::new();
    let mut intermediate_total: u64 = 0;
    for trial in &trials {
        *state_counts.entry(trial.state.label()).or_insert(0) += 1;
        intermediate_total += trial.intermediate.len() as u64;
    }
    let state_counts_str = state_counts
        .iter()
        .map(|(state, count)| format!("{state}:{count}"))
        .collect::<Vec<_>>()
        .join(",");
    println!("state_counts={state_counts_str}");
    println!("intermediate_total={intermediate_total}");

    let mut complete = trials
        .iter()
        .filter(|trial| trial.state == TrialState::Complete);
    for (position, trial) in [
        ("first", complete.clone().next()),
        ("last", complete.next_back()),
    ] {
        if let Some(trial) = trial {
            println!("{position}_trial_id={}", trial.key.stored_id);
            let values = trial
                .objectives
                .values()
                .map(|value| value.0.to_string())
                .collect::<Vec<_>>()
                .join(",");
            println!("{position}_objective_values={values}");
        }
    }

    // Fingerprint (for live-update polling). The caller (orchestrator) verifies
    // it is nonzero and that calling it twice in a row yields the same value.
    let fingerprint = match &is_url {
        Some(url) => study_fingerprint_url(url, study_id)?,
        None => sqlite::study_fingerprint(Path::new(target), study_id)?,
    };
    println!("fingerprint_total_trials={}", fingerprint.total_trials);
    println!(
        "fingerprint_completed_trials={}",
        fingerprint.completed_trials
    );
    println!("fingerprint_max_trial_id={}", fingerprint.max_trial_id);
    println!(
        "fingerprint_intermediate_count={}",
        fingerprint.intermediate_count
    );
    println!("fingerprint_state_digest={}", fingerprint.state_digest);

    Ok(())
}

fn run(target: &str, study_id: Option<u32>) -> Result<(), String> {
    match study_id {
        None => print_study_list(target),
        Some(id) => print_study_detail(target, id),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 || args.len() > 3 {
        eprintln!("usage: rdb_smoke <url-or-sqlite-path> [study_id]");
        return ExitCode::FAILURE;
    }
    let target = &args[1];
    let study_id = match args.get(2) {
        Some(s) => match s.parse::<u32>() {
            Ok(v) => Some(v),
            Err(_) => {
                eprintln!("error=invalid study_id: {s}");
                return ExitCode::FAILURE;
            }
        },
        None => None,
    };

    match run(target, study_id) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error={e}");
            ExitCode::FAILURE
        }
    }
}
