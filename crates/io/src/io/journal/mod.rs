pub mod parser;
pub mod writer;

pub fn count_created_trials(data: &[u8]) -> u32 {
    String::from_utf8_lossy(data)
        .lines()
        .filter(|line| line_u32_field(line.trim_start(), "op_code") == Some(4))
        .count() as u32
}
pub fn line_u32_field(line: &str, key: &str) -> Option<u32> {
    let bytes = line.as_bytes();
    for (start, _) in line.match_indices(key) {
        if start == 0 || bytes[start - 1] != b'"' {
            continue;
        }
        let end = start + key.len();
        if bytes.get(end) != Some(&b'"') {
            continue;
        }
        let Some(rest) = line[end + 1..].trim_start().strip_prefix(':') else {
            continue;
        };
        let digits = rest.trim_start();
        let end = digits
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(digits.len());
        if end == 0 {
            return None;
        }
        return digits[..end].parse().ok();
    }
    None
}
pub(crate) fn constraints_from_system_attr(json: &serde_json::Value) -> Option<Vec<f64>> {
    let values = json.get("system_attr")?.get("constraints")?;
    Some(
        values
            .as_array()
            .map(|a| a.iter().map(|v| v.as_f64().unwrap_or(f64::NAN)).collect())
            .unwrap_or_default(),
    )
}

#[cfg(test)]
mod tests {
    use super::{count_created_trials, line_u32_field};

    #[test]
    fn counts_zero_for_empty_or_trialless_journal() {
        assert_eq!(count_created_trials(b""), 0);
        assert_eq!(
            count_created_trials(br#"{"op_code":0,"study_name":"a","directions":[1]}"#),
            0
        );
    }

    #[test]
    fn extracts_the_exact_key_at_any_position_with_whitespace() {
        assert_eq!(line_u32_field(r#"{"study_id":2}"#, "study_id"), Some(2));
        assert_eq!(
            line_u32_field(r#"{"study_idx":9,"study_id" : 3}"#, "study_id"),
            Some(3)
        );
    }

    #[test]
    fn rejects_missing_and_invalid_integer_fields() {
        for record in [
            "",
            r#"{"study_idx":9}"#,
            r#"{study_id:9}"#,
            r#"{"study_id":"x"}"#,
            r#"{"study_id":4294967296}"#,
        ] {
            assert_eq!(line_u32_field(record, "study_id"), None, "{record}");
        }
    }
}
