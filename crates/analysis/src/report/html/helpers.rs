//! Shared escaping and table-building primitives used across the
//! `html` report submodules.

use std::fmt::Write as _;

use crate::report::format_number;
use crate::report::model::ParamValue;
use crate::report::svg;

/// Escapes for HTML text nodes / attribute values (shared with `svg`).
pub(super) fn esc(s: &str) -> String {
    svg::escape_xml(s)
}

/// Returns a parameter value as `(display string, is numeric)`.
pub(super) fn param_value(v: &ParamValue) -> (String, bool) {
    match v {
        ParamValue::Num(x) => (format_number(*x), true),
        ParamValue::Cat(s) => (s.clone(), false),
    }
}

// =============================================================================
// Table output helpers
// =============================================================================

pub(super) fn open_table(s: &mut String) {
    s.push_str("<div class=\"table-wrap\"><table>\n");
}

pub(super) fn close_table(s: &mut String) {
    s.push_str("</table></div>\n");
}

/// Writes out a `<th>` cell.
pub(super) fn th(s: &mut String, text: &str, numeric: bool) {
    let cls = if numeric { " class=\"num\"" } else { "" };
    let _ = write!(s, "<th{cls}>{}</th>", esc(text));
}

/// Writes out a `<td>` cell.
pub(super) fn td(s: &mut String, text: &str, numeric: bool) {
    let cls = if numeric { " class=\"num\"" } else { "" };
    let _ = write!(s, "<td{cls}>{}</td>", esc(text));
}

pub(super) fn fact_row(s: &mut String, key: &str, value: &str) {
    let _ = writeln!(
        s,
        "<li><span class=\"k\">{}</span><span class=\"v\">{}</span></li>",
        esc(key),
        esc(value)
    );
}
