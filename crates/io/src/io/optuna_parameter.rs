//! Optuna parameter decoding shared by Journal and RDB storage.
use serde_json::Value;
use std::sync::Arc;
use tdashboard_study::{
    Distribution, Number, NumericKind, ParameterObservation, ParameterValue, UnavailableValue,
};

/// Reads the declared numeric search range in display units, including for log distributions.
pub(super) fn declared_bounds(json: &Value) -> Option<(f64, f64)> {
    if let Some(serialized) = json.as_str() {
        return declared_bounds(&serde_json::from_str(serialized).ok()?);
    }
    let attrs = json.get("attributes").unwrap_or(json);
    match json.get("name")?.as_str()? {
        "FloatDistribution" => {
            let low = attrs.get("low")?.as_f64()?;
            let high = attrs.get("high")?.as_f64()?;
            (low.is_finite() && high.is_finite() && high > low).then_some((low, high))
        }
        "IntDistribution" => {
            // Older records can omit the lower bound. Preserve their zero-based search range.
            let low = attrs.get("low").and_then(Value::as_i64).unwrap_or(0);
            let high = attrs.get("high")?.as_i64()?;
            (high > low).then_some((low as f64, high as f64))
        }
        _ => None,
    }
}

fn distribution(value: &Value) -> Option<Distribution> {
    let parsed;
    let value = if let Some(text) = value.as_str() {
        parsed = serde_json::from_str::<Value>(text).ok()?;
        &parsed
    } else {
        value
    };
    let attrs = value.get("attributes").unwrap_or(value);
    let number = |name| attrs.get(name).and_then(Value::as_f64).map(Number);
    let log = attrs.get("log").and_then(Value::as_bool).unwrap_or(false);
    match value.get("name")?.as_str()? {
        "CategoricalDistribution" => Some(Distribution::Categorical {
            choices: Arc::new(
                attrs
                    .get("choices")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default(),
            ),
        }),
        name @ ("FloatDistribution" | "IntDistribution") => {
            let int = name == "IntDistribution";
            let step = number("step");
            let kind = if int {
                NumericKind::Int
            } else {
                NumericKind::Float
            };
            Some(Distribution::Numeric {
                kind,
                low: number("low"),
                high: number("high"),
                step,
                log,
            })
        }
        _ => None,
    }
}

pub(super) fn parameter(
    encoded: Option<&Value>,
    dist: Option<&Value>,
    external: bool,
) -> ParameterObservation {
    let distribution = dist.and_then(distribution);
    let value = match (&distribution, encoded) {
        (_, None) => ParameterValue::Unavailable(UnavailableValue::MissingEncodedValue),
        (Some(Distribution::Categorical { choices }), Some(value)) => {
            let category = if external {
                Some(value.clone())
            } else {
                value
                    .as_f64()
                    .filter(|n| n.is_finite() && *n >= 0.0 && n.fract() == 0.0)
                    .and_then(|n| choices.get(n as usize))
                    .cloned()
            };
            category
                .map(|v| ParameterValue::Category(Arc::new(v)))
                .unwrap_or(ParameterValue::Unavailable(
                    UnavailableValue::InvalidEncodedValue,
                ))
        }
        (_, Some(value)) => value
            .as_f64()
            .map(|n| ParameterValue::Numeric(Number(n)))
            .unwrap_or(ParameterValue::Unavailable(
                UnavailableValue::InvalidEncodedValue,
            )),
    };
    ParameterObservation {
        encoded_numeric: if matches!(distribution, Some(Distribution::Categorical { .. }))
            || matches!(value, ParameterValue::Unavailable(_))
        {
            encoded.and_then(Value::as_f64).map(Number)
        } else {
            None
        },
        value,
        distribution,
        external_encoding: external,
    }
}

/// Decode an observed number without losing nonfinite values in a JSON conversion.
pub(super) fn parameter_number(
    value: f64,
    dist: Option<&Value>,
    external: bool,
) -> ParameterObservation {
    let mut observation = parameter(Some(&Value::from(value)), dist, external);
    if matches!(
        observation.distribution,
        Some(Distribution::Categorical { .. })
    ) {
        if !value.is_finite() {
            observation.value = ParameterValue::Unavailable(UnavailableValue::InvalidEncodedValue);
            observation.encoded_numeric = Some(Number(value));
        }
    } else {
        observation.value = ParameterValue::Numeric(Number(value));
    }
    observation
}
