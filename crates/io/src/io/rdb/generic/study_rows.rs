//! Single-study row parsing: the Phase 2 query-building logic for `RDBStorage`.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde_json::Value;
use std::sync::Arc;
use tdashboard_study::{
    AttributeValue, ConstraintObservation, Number, ObjectiveIndex, ParameterObservation,
    StudyBatch, StudyKey, StudyTrialNumber, TrialRecord, TrialState,
};

use crate::extras::parse_rdb_trial_state;
use crate::io::datetime::parse_naive_datetime;
use crate::io::journal::parser::distribution::declared_bounds;
use crate::io::journal::parser::StudyMeta;
use crate::io::rdb::backend::{OptunaBackend, SqlParam, SqlValue};

use super::study_list::{fetch_directions, fetch_metric_names, objective_names_for};
use super::{ensure_optuna_schema, query_scalar_i64};

struct DecodedTrial {
    id: u32,
    number: StudyTrialNumber,
    state: TrialState,
    datetime_start: Option<Number>,
    datetime_complete: Option<Number>,
    intermediate: Vec<(u64, Number)>,
    parameters: BTreeMap<String, ParameterObservation>,
    objectives: BTreeMap<ObjectiveIndex, Number>,
    attributes: BTreeMap<String, Arc<AttributeValue>>,
    constraints: ConstraintObservation,
}

/// Owned acquisition contents. Callers consume `into_batch` with their source key
/// and apply all-state records through their Study manager.
pub struct RdbStudyRows {
    records: Vec<DecodedTrial>,
    /// The finalized `StudyMeta` (includes param_bounds / param_names / user_attr_names).
    pub meta: StudyMeta,
}

impl RdbStudyRows {
    pub fn into_batch(self, key: StudyKey) -> StudyBatch {
        let mut metadata = crate::decoded::metadata(&self.meta);
        let mut order = 0;
        let trials = self
            .records
            .into_iter()
            .map(|record| {
                let mut trial = TrialRecord::new(key, record.id, record.number, record.state);
                metadata
                    .observed_parameters
                    .extend(record.parameters.keys().cloned());
                metadata
                    .user_attribute_names
                    .extend(record.attributes.keys().cloned());
                trial.parameters = Arc::new(record.parameters);
                trial.objectives = Arc::new(record.objectives);
                trial.user_attributes = Arc::new(record.attributes);
                trial.constraints = record.constraints;
                trial.datetime_start = record.datetime_start;
                trial.datetime_complete = record.datetime_complete;
                trial.intermediate = Arc::new(record.intermediate);
                if record.state == TrialState::Complete {
                    trial.completed_order = Some(order);
                    order += 1;
                }
                Arc::new(trial)
            })
            .collect();
        StudyBatch::Replace { metadata, trials }
    }
}

/// Reads the selected study and returns owned records for all trial states.
///
/// This decoder does not start a read transaction. The caller must supply a
/// backend session spanning all queries when a consistent snapshot is required.
/// SQLite file-path callers should use `crate::io::sqlite::parse_single_study_rows`.
pub fn parse_single_study_rows(
    backend: &mut dyn OptunaBackend,
    study_id: u32,
) -> Result<RdbStudyRows, String> {
    ensure_optuna_schema(backend)?;

    let sid = i64::from(study_id);

    // As in the original rusqlite implementation, both a missing study and a
    // query failure are folded into "study_id {id} not found in database".
    let name = backend
        .query(
            "SELECT study_name FROM studies WHERE study_id = ?",
            &[SqlParam::I64(sid)],
        )
        .ok()
        .and_then(|rows| rows.into_iter().next())
        .and_then(|row| row.into_iter().next())
        .and_then(SqlValue::into_text)
        .ok_or_else(|| format!("study_id {study_id} not found in database"))?;

    let directions = fetch_directions(backend, sid)?;
    let metric_names = fetch_metric_names(backend, sid)?;
    let objective_names = objective_names_for(&directions, metric_names);

    let total_trials = query_scalar_i64(
        backend,
        "SELECT COUNT(*) FROM trials WHERE study_id = ?",
        &[SqlParam::I64(sid)],
        "Failed to count trials",
    )?;

    let (mut records, index_of) = fetch_trials(backend, sid)?;

    // ── trial_values ──────────────────────────────────────────────────
    backend.query_for_each(
        "SELECT tv.trial_id, tv.objective, tv.value, tv.value_type \
         FROM trial_values tv JOIN trials t ON tv.trial_id = t.trial_id \
          WHERE t.study_id = ?",
        &[SqlParam::I64(sid)],
        &mut |row| {
            let trial_id = row[0].as_i64().ok_or_else(|| {
                "Failed to read trial_values: trial_id is not an integer".to_string()
            })?;
            let objective = row[1].as_i64().ok_or_else(|| {
                "Failed to read trial_values: objective is not an integer".to_string()
            })?;
            let value = row[2].as_f64();
            let value_type = row[3]
                .as_text()
                .ok_or_else(|| "Failed to read trial_values: value_type is not text".to_string())?;
            let v = match value_type {
                "INF_POS" => f64::INFINITY,
                "INF_NEG" => f64::NEG_INFINITY,
                _ => value.unwrap_or(f64::NAN),
            };
            if let (Some(&idx), Ok(objective)) = (index_of.get(&trial_id), u32::try_from(objective))
            {
                records[idx]
                    .objectives
                    .insert(ObjectiveIndex(objective), Number(v));
            }
            Ok(())
        },
    )?;

    // ── trial_params ─────────────────────────────────────────────────
    let mut param_names = BTreeSet::new();
    let mut param_bounds: HashMap<String, (f64, f64)> = HashMap::new();
    backend.query_for_each(
        "SELECT tp.trial_id, tp.param_name, tp.param_value, tp.distribution_json \
         FROM trial_params tp JOIN trials t ON tp.trial_id = t.trial_id \
          WHERE t.study_id = ? ORDER BY tp.trial_id",
        &[SqlParam::I64(sid)],
        &mut |row| {
            let trial_id = row[0].as_i64().ok_or_else(|| {
                "Failed to read trial_params: trial_id is not an integer".to_string()
            })?;
            let param_name = row[1]
                .as_text()
                .ok_or_else(|| "Failed to read trial_params: param_name is not text".to_string())?
                .to_string();
            let param_value = row[2].as_f64().ok_or_else(|| {
                "Failed to read trial_params: param_value is not numeric".to_string()
            })?;
            let distribution_json = row[3].as_text().ok_or_else(|| {
                "Failed to read trial_params: distribution_json is not text".to_string()
            })?;
            let Some(&idx) = index_of.get(&trial_id) else {
                return Ok(());
            };
            let trial = &mut records[idx];
            let dist_value: Value = serde_json::from_str(distribution_json).unwrap_or(Value::Null);
            if trial.state == TrialState::Complete {
                if let Some(bounds) = declared_bounds(&dist_value) {
                    param_bounds.entry(param_name.clone()).or_insert(bounds);
                }
                param_names.insert(param_name.clone());
            }
            trial.parameters.insert(
                param_name,
                crate::journal::parser::study::parameter_number(
                    param_value,
                    Some(&dist_value),
                    false,
                ),
            );
            Ok(())
        },
    )?;

    // ── trial_user_attributes ────────────────────────────────────────
    let mut user_attr_names = BTreeSet::new();
    backend.query_for_each(
        "SELECT tua.trial_id, tua.key, tua.value_json \
         FROM trial_user_attributes tua JOIN trials t ON tua.trial_id = t.trial_id \
          WHERE t.study_id = ?",
        &[SqlParam::I64(sid)],
        &mut |row| {
            let trial_id = row[0].as_i64().ok_or_else(|| {
                "Failed to read trial_user_attributes: trial_id is not an integer".to_string()
            })?;
            let key = row[1].as_text().ok_or_else(|| {
                "Failed to read trial_user_attributes: key is not text".to_string()
            })?;
            let value_json = row[2].as_text().ok_or_else(|| {
                "Failed to read trial_user_attributes: value_json is not text".to_string()
            })?;
            let Some(&idx) = index_of.get(&trial_id) else {
                return Ok(());
            };
            let Ok(decoded) = crate::optuna_json::record(value_json) else {
                return Ok(());
            };
            let trial = &mut records[idx];
            if trial.state == TrialState::Complete {
                user_attr_names.insert(key.to_string());
            }
            trial.attributes.insert(
                key.to_string(),
                Arc::new(decoded.attribute(decoded.root().clone())),
            );
            Ok(())
        },
    )?;

    // ── trial_system_attributes (constraints only) ───────────────────
    let mut has_constraints = false;
    backend.query_for_each(
        "SELECT tsa.trial_id, tsa.key, tsa.value_json \
         FROM trial_system_attributes tsa JOIN trials t ON tsa.trial_id = t.trial_id \
         WHERE t.study_id = ? AND (tsa.key = 'constraints' OR SUBSTR(tsa.key, 1, 12) = 'constraints:')",
        &[SqlParam::I64(sid)],
        &mut |row| {
            let trial_id = row[0].as_i64().ok_or_else(|| {
                "Failed to read trial_system_attributes: trial_id is not an integer".to_string()
            })?;
            let key = row[1].as_text().ok_or("Failed to read trial_system_attributes: key is not text")?;
            if !crate::io::constraint_attr::is_constraint(key) {
                return Ok(());
            }
            let value_json = row[2].as_text().ok_or_else(|| {
                "Failed to read trial_system_attributes: value_json is not text".to_string()
            })?;
            has_constraints = true;
            let Some(&idx) = index_of.get(&trial_id) else {
                return Ok(());
            };
            let decoded = crate::optuna_json::record(value_json).ok();
            crate::io::constraint_attr::update(
                &mut records[idx].constraints,
                key,
                decoded.as_ref().map_or(&serde_json::Value::Null, |record| record.root()),
                |value| decoded.as_ref().and_then(|record| record.number(value)),
            );
            Ok(())
        },
    )?;

    #[allow(clippy::cast_sign_loss)]
    let meta = StudyMeta {
        study_id,
        name,
        directions,
        completed_trials: records
            .iter()
            .filter(|trial| trial.state == TrialState::Complete)
            .count() as u32,
        total_trials: total_trials as u32,
        param_names: param_names.into_iter().collect(),
        objective_names,
        user_attr_names: user_attr_names.into_iter().collect(),
        has_constraints,
        param_bounds,
    };

    Ok(RdbStudyRows { records, meta })
}

/// Reads supplementary info for every trial (all states) of the given study.
///
/// - Reads trial_id / number / state / datetime_start / datetime_complete
///   from `trials`, in ascending trial_id order. Datetimes are read after
///   being stringified via `backend.text_cast()`, then converted to naive
///   unix seconds by `parse_naive_datetime` (SQLite is natively TEXT, but the
///   stringification is applied unconditionally to absorb the difference
///   from PostgreSQL/MySQL's native timestamp types).
/// - Reads intermediate values from `trial_intermediate_values` and attaches
///   them to each trial in ascending step order. This table may not exist in
///   older DBs, so its presence is checked via `backend.table_exists`; if
///   absent, intermediate values are left empty. `value_type` is interpreted
///   with the same semantics as trial_values (FINITE/INF_POS/INF_NEG/NAN).
fn fetch_trials(
    backend: &mut dyn OptunaBackend,
    sid: i64,
) -> Result<(Vec<DecodedTrial>, HashMap<i64, usize>), String> {
    let mut index_of = HashMap::new();
    let mut trials = Vec::new();
    {
        let sql = format!(
            "SELECT trial_id, number, state, {}, {} \
             FROM trials WHERE study_id = ? ORDER BY trial_id",
            backend.text_cast("datetime_start"),
            backend.text_cast("datetime_complete"),
        );
        backend.query_for_each(&sql, &[SqlParam::I64(sid)], &mut |row| {
            let trial_id = row[0].as_i64().ok_or_else(|| {
                "Failed to read trials for extras: trial_id is not an integer".to_string()
            })?;
            let number = row[1].as_i64().ok_or_else(|| {
                "Failed to read trials for extras: number is not an integer".to_string()
            })?;
            let state = row[2]
                .as_text()
                .ok_or_else(|| "Failed to read trials for extras: state is not text".to_string())?;
            let datetime_start = row[3].as_text();
            let datetime_complete = row[4].as_text();

            // Skip rows whose id column doesn't fit in u32 (don't silently truncate).
            let (Ok(id), Ok(number)) = (u32::try_from(trial_id), u32::try_from(number)) else {
                return Ok(());
            };

            index_of.insert(trial_id, trials.len());
            trials.push(DecodedTrial {
                id,
                number: StudyTrialNumber(number),
                state: parse_rdb_trial_state(state),
                datetime_start: datetime_start.and_then(parse_naive_datetime).map(Number),
                datetime_complete: datetime_complete.and_then(parse_naive_datetime).map(Number),
                intermediate: Vec::new(),
                parameters: BTreeMap::new(),
                objectives: BTreeMap::new(),
                attributes: BTreeMap::new(),
                constraints: ConstraintObservation::default(),
            });
            Ok(())
        })?;
    }

    // Check whether the trial_intermediate_values table exists (may be absent in older DBs).
    let has_intermediate_table = backend
        .table_exists("trial_intermediate_values")
        .map_err(|e| format!("Failed to inspect intermediate values table: {e}"))?;

    if has_intermediate_table {
        backend.query_for_each(
            "SELECT tiv.trial_id, tiv.step, tiv.intermediate_value, tiv.intermediate_value_type \
             FROM trial_intermediate_values tiv \
             JOIN trials t ON tiv.trial_id = t.trial_id \
             WHERE t.study_id = ? ORDER BY tiv.trial_id, tiv.step",
            &[SqlParam::I64(sid)],
            &mut |row| {
                let trial_id = row[0].as_i64().ok_or_else(|| {
                    "Failed to read trial_intermediate_values: trial_id is not an integer"
                        .to_string()
                })?;
                let step = row[1].as_i64().ok_or_else(|| {
                    "Failed to read trial_intermediate_values: step is not an integer".to_string()
                })?;
                let value = row[2].as_f64();
                let value_type = row[3].as_text().ok_or_else(|| {
                    "Failed to read trial_intermediate_values: intermediate_value_type is not text"
                        .to_string()
                })?;
                let v = match value_type {
                    "INF_POS" => f64::INFINITY,
                    "INF_NEG" => f64::NEG_INFINITY,
                    "NAN" => f64::NAN,
                    _ => value.unwrap_or(f64::NAN),
                };
                if let (Some(&idx), Ok(step)) = (index_of.get(&trial_id), u64::try_from(step)) {
                    trials[idx].intermediate.push((step, Number(v)));
                }
                Ok(())
            },
        )?;
    }

    // Sort by ascending step as a safety net (we trust SQL's ORDER BY, but this is idempotent).
    for trial in &mut trials {
        trial.intermediate.sort_by_key(|(step, _)| *step);
    }

    Ok((trials, index_of))
}
