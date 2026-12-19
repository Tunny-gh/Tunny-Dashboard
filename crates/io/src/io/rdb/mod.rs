//! Common foundation for reading Optuna's RDBStorage.
//!
//! Isolates the per-backend (SQLite/PostgreSQL/MySQL) differences in connection
//! handling and type conversion into the `OptunaBackend` trait (`backend.rs`),
//! consolidating shared queries in `generic.rs`.

mod backend;
mod generic;
mod mysql_backend;
mod postgres_backend;
mod sqlite_backend;
mod url;

use tdashboard_study::StudySummary;

pub use backend::{OptunaBackend, SqlParam, SqlValue};
pub use generic::{
    parse_single_study_rows, scan_study_list, study_fingerprint, RdbStudyRows, StudyFingerprint,
};
pub use mysql_backend::MysqlBackend;
pub use postgres_backend::PostgresBackend;
pub use sqlite_backend::SqliteBackend;
pub use url::{check_tls_precondition, has_explicit_plaintext_optin, is_rdb_url, RdbKind, RdbUrl};

/// Connects to the appropriate backend based on the `RdbUrl` kind.
///
/// Neither backend currently supports TLS (both are hard-coded to `NoTls`), so
/// before connecting we check whether a plaintext connection is acceptable via
/// `check_tls_precondition`: it errors (fail-closed) if `sslmode`/`ssl-mode`
/// requests encryption, errors for a plaintext connection to a non-loopback host
/// unless `sslmode=disable` is explicitly opted in, and allows loopback hosts
/// even without any explicit setting (see `url::check_tls_precondition` for details).
fn connect(url: &RdbUrl) -> Result<Box<dyn OptunaBackend>, String> {
    check_tls_precondition(&url.url)?;
    match url.kind {
        RdbKind::Postgres => Ok(Box::new(PostgresBackend::connect(&url.url)?)),
        RdbKind::Mysql => Ok(Box::new(MysqlBackend::connect(&url.url)?)),
    }
}

/// URL variant: opens the DB and returns the list of studies. See `scan_study_list` for details.
pub fn scan_study_list_url(url: &RdbUrl) -> Result<Vec<StudySummary>, String> {
    let mut backend = connect(url)?;
    scan_study_list(backend.as_mut())
}

/// URL variant: reads the selected study's metadata and trials in all states.
/// See `parse_single_study_rows` for details.
/// Related queries share a read-only REPEATABLE READ transaction. The session
/// and connection end before returning owned rows. MySQL requires ordinary
/// transactional Optuna tables (validated with InnoDB); its first data read
/// establishes the snapshot. No automatic retry or mixed-read fallback is used.
pub fn parse_single_study_rows_url(url: &RdbUrl, study_id: u32) -> Result<RdbStudyRows, String> {
    check_tls_precondition(&url.url)?;
    match url.kind {
        RdbKind::Postgres => PostgresBackend::connect(&url.url)?
            .with_study_read(|session| parse_single_study_rows(session, study_id)),
        RdbKind::Mysql => MysqlBackend::connect(&url.url)?
            .with_study_read(|session| parse_single_study_rows(session, study_id)),
    }
}

/// URL variant of the public change-detection query. See `study_fingerprint`
/// for coverage, attribute scan cost and limitations.
pub fn study_fingerprint_url(url: &RdbUrl, study_id: u32) -> Result<StudyFingerprint, String> {
    let mut backend = connect(url)?;
    study_fingerprint(backend.as_mut(), study_id)
}

#[cfg(test)]
mod server_snapshot_tests;
#[cfg(test)]
mod snapshot_view {
    use std::sync::{Arc, OnceLock};
    use tdashboard_study::{
        IdentityAllocator, SourceInstanceId, StudyBatch, StudyKey, StudyMetadata, TrialRecord,
    };

    use super::{RdbStudyRows, StudySummary};

    #[derive(Debug, PartialEq)]
    pub(super) struct SnapshotView {
        pub(super) meta: StudySummary,
        pub(super) metadata: StudyMetadata,
        pub(super) trials: Vec<Arc<TrialRecord>>,
    }

    pub(super) fn view(load: RdbStudyRows) -> SnapshotView {
        static SOURCE: OnceLock<SourceInstanceId> = OnceLock::new();
        let meta = load.meta.clone();
        let key = StudyKey {
            source: *SOURCE.get_or_init(|| IdentityAllocator::new().unwrap().source().unwrap()),
            stored_id: meta.study_id,
        };
        let StudyBatch::Replace { metadata, trials } = load.into_batch(key) else {
            panic!("Expected a whole Study");
        };
        SnapshotView {
            meta,
            metadata,
            trials,
        }
    }
}
