//! Caller-owned Study authority. No storage, analysis, or active selection lives here.
mod manager;
mod model;
mod summary;

pub use manager::*;
pub use model::*;
pub use summary::StudySummary;
