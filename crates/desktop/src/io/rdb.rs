//! Bridge for RDB (PostgreSQL/MySQL) connection URLs stored in the session path.

use std::path::Path;

use tdashboard_io::rdb::RdbUrl;

/// Reconstructs an RDB connection URL from the session path when possible.
pub fn path_as_rdb_url(path: &Path) -> Option<RdbUrl> {
    path.to_str().and_then(RdbUrl::parse)
}
