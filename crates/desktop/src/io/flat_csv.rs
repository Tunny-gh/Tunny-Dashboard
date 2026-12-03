//! DesignExplorer CSV path checks and session-root composition. Format decoding
//! and safe resolution live in I/O; the entry applies owned batches to managers.

use std::collections::HashMap;
use std::path::Path;

use crate::io::artifacts::ArtifactEntry;

/// Resolves DesignExplorer `img` paths against the effective root, grouped by
/// trial_id. Files that don't exist are excluded; relative path rules are unchanged.
pub fn build_artifact_map(
    base_dir: &Path,
    images: &[(u32, String)],
) -> HashMap<u32, Vec<ArtifactEntry>> {
    tdashboard_io::artifacts::resolve_csv_images(base_dir, images)
}

/// Determines whether the path is the flat CSV format (extension `.csv`).
pub fn is_csv_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("csv"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_csv_path_detects_extension() {
        assert!(is_csv_path(Path::new("data.csv")));
        assert!(is_csv_path(Path::new("DATA.CSV")));
        assert!(!is_csv_path(Path::new("study.log")));
        assert!(!is_csv_path(Path::new("noext")));
    }
}
