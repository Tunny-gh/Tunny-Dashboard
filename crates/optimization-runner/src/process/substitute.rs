//! Parameter substitution: turning a trial's `(name, value)` pairs into the
//! concrete inputs a command receives (a rendered template string, CLI args,
//! environment variables, or a JSON stdin payload).

use std::collections::HashMap;

/// Renders `{name}` placeholders in `template` using `values` (name → value).
///
/// Integral values render without a trailing `.0` (`3`, not `3.0`) so solvers
/// that parse integers see the expected token; other values use the shortest
/// round-trippable form. `{{` / `}}` are literal braces. An unknown
/// placeholder is an error (fail loud rather than silently emit an empty
/// value).
pub fn render_template(template: &str, values: &HashMap<&str, f64>) -> Result<String, String> {
    expand_template(template, |name| values.get(name).copied().map(format_value)).map_err(|error| {
        match error {
            ExpansionError::Unclosed => format!("unclosed placeholder in template: \"{template}\""),
            ExpansionError::Unknown(name) => {
                format!("unknown placeholder \"{{{name}}}\" in template")
            }
            ExpansionError::UnmatchedClose => format!("unmatched '}}' in template: \"{template}\""),
        }
    })
}

enum ExpansionError<'a> {
    Unclosed,
    Unknown(&'a str),
    UnmatchedClose,
}

fn expand_template<'a, T: AsRef<str>>(
    template: &'a str,
    resolve: impl Fn(&str) -> Option<T>,
) -> Result<String, ExpansionError<'a>> {
    let mut out = String::with_capacity(template.len());
    let mut chars = template.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        match c {
            '{' | '}' if chars.next_if(|&(_, next)| next == c).is_some() => {
                out.push(c);
            }
            '{' => {
                let (end, _) = chars
                    .find(|&(_, ch)| ch == '}')
                    .ok_or(ExpansionError::Unclosed)?;
                let name = &template[start + 1..end];
                let value = resolve(name).ok_or(ExpansionError::Unknown(name))?;
                out.push_str(value.as_ref());
            }
            '}' => return Err(ExpansionError::UnmatchedClose),
            _ => out.push(c),
        }
    }
    Ok(out)
}

/// Formats a parameter value: integral values as integers, others with the
/// shortest round-trippable representation.
pub fn format_value(value: f64) -> String {
    if value.is_finite() && value.fract() == 0.0 && value.abs() < 9.007_199_254_740_992e15 {
        format!("{}", value as i64)
    } else {
        // Rust's default float formatting is already shortest-round-trippable.
        format!("{value}")
    }
}

/// Builds CLI arguments by expanding `arg_template` (with `{name}` and
/// `{value}`) once per parameter, in `param_names` order. Each expansion is
/// split on whitespace into separate argv entries, so a template like
/// `"--{name} {value}"` yields two args per parameter.
pub fn build_args<'a>(
    arg_template: &str,
    params: impl Iterator<Item = (&'a str, f64)>,
) -> Result<Vec<String>, String> {
    let mut args = Vec::new();
    for (name, value) in params {
        let value = format_value(value);
        let expanded = expand_template(arg_template, |key| match key {
            "name" => Some(name),
            "value" => Some(value.as_str()),
            _ => None,
        })
        .map_err(|error| match error {
            ExpansionError::Unclosed => format!("unclosed placeholder in \"{arg_template}\""),
            ExpansionError::Unknown(key) => format!("unknown placeholder \"{{{key}}}\""),
            ExpansionError::UnmatchedClose => format!("unmatched '}}' in \"{arg_template}\""),
        })?;
        args.extend(expanded.split_whitespace().map(str::to_string));
    }
    Ok(args)
}

/// Builds a JSON object `{name: value}` (numbers, integral values as integers).
pub fn build_json_stdin<'a>(
    params: impl Iterator<Item = (&'a str, f64)>,
) -> Result<String, String> {
    let mut map = serde_json::Map::new();
    for (name, value) in params {
        if !value.is_finite() {
            // serde_json encodes a non-finite f64 as `null`, silently changing
            // the parameter type the command receives — reject instead.
            return Err(format!(
                "parameter \"{name}\" value must be finite (got {value})"
            ));
        }
        let json = if value.fract() == 0.0 && value.abs() < 9.007_199_254_740_992e15 {
            serde_json::Value::from(value as i64)
        } else {
            serde_json::Value::from(value)
        };
        map.insert(name.to_owned(), json);
    }
    serde_json::to_string(&serde_json::Value::Object(map))
        .map_err(|e| format!("failed to build JSON stdin: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(pairs: &[(&'static str, f64)]) -> HashMap<&'static str, f64> {
        pairs.iter().copied().collect()
    }

    #[test]
    fn render_template_substitutes_and_formats() {
        let values = map(&[("span", 5.5), ("count", 3.0)]);
        assert_eq!(
            render_template("span={span}\ncount={count}", &values).unwrap(),
            "span=5.5\ncount=3"
        );
    }

    #[test]
    fn render_template_handles_escaped_braces() {
        let values = map(&[("幅", 1.0)]);
        assert_eq!(render_template("幅={{{幅}}}", &values).unwrap(), "幅={1}");
    }

    #[test]
    fn render_template_rejects_unknown_and_unclosed() {
        let values = map(&[("x", 1.0)]);
        assert!(render_template("{y}", &values)
            .unwrap_err()
            .contains("unknown"));
        assert!(render_template("{x", &values)
            .unwrap_err()
            .contains("unclosed"));
    }

    #[test]
    fn build_args_expands_per_parameter() {
        let args = build_args("--{name}={value}", [("a", 1.0), ("b", 2.5)].into_iter()).unwrap();
        assert_eq!(args, vec!["--a=1", "--b=2.5"]);

        // Whitespace in the template splits into separate argv entries.
        let args = build_args("--{name} {value}", [("a", 1.0), ("b", 2.0)].into_iter()).unwrap();
        assert_eq!(args, vec!["--a", "1", "--b", "2"]);
    }

    #[test]
    fn build_json_stdin_uses_integers_for_integral_values() {
        let json = build_json_stdin([("x", 3.0), ("y", 1.5)].into_iter()).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["x"], serde_json::json!(3));
        assert_eq!(parsed["y"], serde_json::json!(1.5));
    }
}
