use serde_json::Value;

/// Reads the declared numeric search range in display units, including for log distributions.
pub(crate) fn declared_bounds(json: &Value) -> Option<(f64, f64)> {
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
