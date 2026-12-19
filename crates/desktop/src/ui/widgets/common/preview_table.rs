use crate::io::artifacts::{ArtifactEntry, ArtifactFileType};
use std::io::Read;
use std::sync::mpsc;

const MAX_ROWS: usize = 1000;
const MAX_COLUMNS: usize = 100;
const MAX_BYTES: usize = 8 * 1024 * 1024;

pub(super) enum PreviewTable {
    Loading(mpsc::Receiver<Result<Table, String>>),
    Ready(Result<Table, String>),
}

impl PreviewTable {
    pub(super) fn load(entry: &ArtifactEntry, ctx: egui::Context) -> Self {
        let entry = entry.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result = std::fs::File::open(&entry.path)
                .map_err(|e| e.to_string())
                .and_then(|file| Table::parse(file, entry.file_type()));
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        Self::Loading(rx)
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui, height: f32) {
        if let Self::Loading(rx) = self {
            match rx.try_recv() {
                Ok(result) => *self = Self::Ready(result),
                Err(mpsc::TryRecvError::Disconnected) => {
                    *self = Self::Ready(Err("Could not load table".into()))
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ui.spinner();
                    return;
                }
            }
        }
        match self {
            Self::Ready(Ok(table)) => table.show(ui, height),
            Self::Ready(Err(error)) => {
                ui.colored_label(crate::theme::ERROR_COLOR(), error.as_str());
            }
            Self::Loading(_) => unreachable!(),
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct Table {
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
    truncated: bool,
}

impl Table {
    fn parse(reader: impl Read, kind: ArtifactFileType) -> Result<Self, String> {
        let mut bytes = Vec::new();
        reader
            .take((MAX_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > MAX_BYTES {
            return Err("Table preview supports files up to 8 MiB.".into());
        }
        let text = std::str::from_utf8(&bytes)
            .map_err(|_| "Expected UTF-8 text.")?
            .trim_start_matches('\u{feff}');
        let mut table = Self::default();
        if kind == ArtifactFileType::Csv {
            let mut csv = tdashboard_io::flat_csv::csv_records(text, MAX_COLUMNS);
            table.headers = csv.next().transpose()?.unwrap_or_default();
            for row in csv {
                if table.rows.len() == MAX_ROWS {
                    table.truncated = true;
                    break;
                }
                let row = row?;
                if row.len() != table.headers.len() {
                    return Err(format!(
                        "Unexpected column count in CSV record {}.",
                        table.rows.len() + 2
                    ));
                }
                table.rows.push(row);
            }
        } else {
            for (i, line) in text.lines().enumerate() {
                if line.trim().is_empty() {
                    continue;
                }
                if table.rows.len() == MAX_ROWS {
                    table.truncated = true;
                    break;
                }
                let fields: serde_json::Map<String, serde_json::Value> =
                    serde_json::from_str(line).map_err(|e| format!("JSONL line {}: {e}", i + 1))?;
                let mut row = Vec::new();
                for (key, value) in fields {
                    let index = match table.headers.iter().position(|name| name == &key) {
                        Some(i) => i,
                        None if table.headers.len() == MAX_COLUMNS => {
                            return Err("Preview supports up to 100 columns.".into())
                        }
                        None => {
                            table.headers.push(key);
                            table.headers.len() - 1
                        }
                    };
                    if row.len() <= index {
                        row.resize(index + 1, String::new());
                    }
                    row[index] = match value {
                        serde_json::Value::String(s) => s,
                        other => other.to_string(),
                    };
                }
                table.rows.push(row);
            }
        }
        if table.headers.is_empty() {
            return Err("No table columns found.".into());
        }
        Ok(table)
    }

    fn show(&self, ui: &mut egui::Ui, height: f32) {
        ui.label(format!(
            "{} rows · {} columns{}",
            self.rows.len(),
            self.headers.len(),
            if self.truncated {
                " · Preview limited to first 1,000 rows"
            } else {
                ""
            }
        ));
        let cell = |ui: &mut egui::Ui, s: &str| {
            ui.add(egui::Label::new(s).truncate().selectable(true));
        };
        egui::ScrollArea::horizontal().show(ui, |ui| {
            egui_extras::TableBuilder::new(ui)
                .striped(true)
                .resizable(true)
                .max_scroll_height((height - 60.).max(80.))
                .columns(
                    egui_extras::Column::initial(150.).at_least(55.).clip(true),
                    self.headers.len(),
                )
                .header(24., |mut header| {
                    for name in &self.headers {
                        header.col(|ui| {
                            ui.strong(name);
                        });
                    }
                })
                .body(|body| {
                    body.rows(22., self.rows.len(), |mut row| {
                        let values = &self.rows[row.index()];
                        for i in 0..self.headers.len() {
                            row.col(|ui| cell(ui, values.get(i).map_or("", String::as_str)));
                        }
                    })
                });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn csv_preserves_quoted_cells_and_limits_rows() {
        let csv = format!("\u{feff}x,y\n{}", "\"a,b\",\"c\nd\"\n".repeat(MAX_ROWS + 1));
        let table = Table::parse(csv.as_bytes(), ArtifactFileType::Csv).unwrap();
        assert_eq!(table.headers, ["x", "y"]);
        assert_eq!(table.rows[0], ["a,b", "c\nd"]);
        assert!(table.truncated);
        assert_eq!(table.rows.len(), MAX_ROWS);
    }

    #[test]
    fn csv_handles_escaped_quotes_and_reports_invalid_tables() {
        let parse = |s: &str| Table::parse(s.as_bytes(), ArtifactFileType::Csv);
        let table = parse("id,value\r\n\r\n1,\"say \"\"hi\"\"\"\r\n2,\r\n").unwrap();
        assert_eq!(table.rows[0], ["1", "say \"hi\""]);
        assert_eq!(table.rows[1], ["2", ""]);
        assert!(parse("a,b\n1").is_err());
        assert!(parse("a,b\n1,\"unfinished").is_err());
        assert!(parse(&"a,".repeat(MAX_COLUMNS)).is_err());
        assert!(parse("").is_err());
    }

    #[test]
    fn json_lines_align_sparse_fields_and_identify_bad_lines() {
        let kind = ArtifactFileType::JsonLines;
        let table = Table::parse(
            b"{\"x\":null}\n\n{\"z\":[1,2]}\n{\"x\":\"test\"}".as_slice(),
            kind,
        )
        .unwrap();
        assert_eq!(table.headers, ["x", "z"]);
        assert_eq!(table.rows[0], ["null"]);
        assert_eq!(table.rows[1], ["", "[1,2]"]);
        assert_eq!(table.rows[2], ["test"]);
        assert!(Table::parse(b"{}\nbad".as_slice(), kind)
            .unwrap_err()
            .contains("line 2"));
    }
}
