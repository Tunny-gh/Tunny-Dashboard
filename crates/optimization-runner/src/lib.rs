//! Real-evaluation optimization with distinct generic-process and Grasshopper paths.
//!
//! [`runner`] drives generic evaluators, including [`process::ProcessEvaluator`].
//! [`gh`] owns GHX parsing, Rhino.Compute lifecycle and its method-specific loops.
//! Both record through `tdashboard-io` and reuse numerical algorithms, RNG and
//! `FitProgress` from `tdashboard-analysis`; neither calls legacy core orchestration.
mod evaluation;
pub mod gh;
mod problem;
pub mod process;
mod recorder;
pub mod runner;

#[cfg(test)]
mod test_support;

// Duplicate names would collapse distinct outputs into a single Optuna system attribute.
fn validate_constraint_names<'a>(names: impl IntoIterator<Item = &'a str>) -> Result<(), String> {
    let mut seen = std::collections::HashSet::new();
    for name in names {
        if !seen.insert(name) {
            return Err(format!("duplicate constraint name \"{name}\""));
        }
    }
    Ok(())
}
