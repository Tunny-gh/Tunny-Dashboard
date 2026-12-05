use serde_json::Value;
use std::sync::Arc;
use tdashboard_study::{ConstraintObservation, Number};

pub(super) fn is_constraint(key: &str) -> bool {
    key == "constraints" || key.starts_with("constraints:")
}

pub(super) fn update(
    observation: &mut ConstraintObservation,
    key: &str,
    value: &Value,
    number: impl Fn(&Value) -> Option<f64>,
) {
    let decode = |value| Number(number(value).unwrap_or(f64::NAN));
    if key == "constraints" {
        observation.present = true;
        observation.values = Arc::new(
            value
                .as_array()
                .map(|values| values.iter().map(decode).collect())
                .unwrap_or_default(),
        );
    } else if let Some(name) = key.strip_prefix("constraints:") {
        observation.present = true;
        Arc::make_mut(&mut observation.named).insert(name.to_owned(), decode(value));
    }
}
