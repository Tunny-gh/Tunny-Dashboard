use crate::state::app_state::AppState;
use crate::state::types::format_user_attribute;
use crate::theme::chart_colors::COLOR_LINK;
use serde_json::Value;

fn user_attribute_preview(value: Option<&Value>) -> String {
    const MAX_BYTES: usize = 256;

    match value {
        Some(Value::String(text)) if text.len() > MAX_BYTES => {
            format!("{}…", &text[..text.floor_char_boundary(MAX_BYTES)])
        }
        Some(value @ (Value::Array(_) | Value::Object(_))) => {
            // A fixed buffer stops JSON serialization as soon as the preview is full.
            let mut bytes = [0; MAX_BYTES];
            let mut writer = std::io::Cursor::new(bytes.as_mut_slice());
            let truncated = serde_json::to_writer(&mut writer, value).is_err();
            let len = writer.position() as usize;
            let bytes = &bytes[..len];
            let mut preview = match std::str::from_utf8(bytes) {
                Ok(text) => text.to_owned(),
                Err(error) => String::from_utf8_lossy(&bytes[..error.valid_up_to()]).into_owned(),
            };
            if truncated {
                preview.push('…');
            }
            preview
        }
        _ => format_user_attribute(value),
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct TrialTable {
    /// Show trial user attributes.
    pub show_user_attrs: bool,
    /// Show one additional column per array element under each attribute key.
    pub expand_user_attr_lists: bool,
    #[serde(skip)]
    visible_cache: Option<Vec<usize>>,
    #[serde(skip)]
    visible_cache_key: Option<VisibleRowsKey>,
}

#[derive(PartialEq, Eq)]
struct VisibleRowsKey {
    selected: Option<std::sync::Arc<std::collections::HashSet<u32>>>,
    trial_ids: Vec<u32>,
}

impl Default for TrialTable {
    fn default() -> Self {
        Self {
            show_user_attrs: true,
            expand_user_attr_lists: false,
            visible_cache: None,
            visible_cache_key: None,
        }
    }
}

impl TrialTable {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        app_state: &mut AppState,
        selection: &mut crate::state::filter::TrialSelection,
    ) {
        let Some(study_ctx) = &app_state.current_study else {
            ui.label("Open a study");
            return;
        };
        let pinned = &app_state.pinned_trials;
        let highlighted = selection.highlighted_trial;

        let param_names = study_ctx.meta.param_names.clone();
        let obj_names = study_ctx.meta.objective_names.clone();

        let view = &study_ctx.view;
        let n = view.row_count();
        let cache_key = VisibleRowsKey {
            selected: selection.selected.clone(),
            trial_ids: view.trial_ids.clone(),
        };
        if self.visible_cache.is_none() || self.visible_cache_key.as_ref() != Some(&cache_key) {
            let visible = view
                .trial_ids
                .iter()
                .enumerate()
                .filter_map(|(row, &id)| {
                    crate::state::filter::includes_trial(selection.filter(), id).then_some(row)
                })
                .collect();
            self.visible_cache = Some(visible);
            self.visible_cache_key = Some(cache_key);
        }
        let visible = self.visible_cache.as_ref().unwrap();
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("{} of {n} trials", visible.len()));
            ui.checkbox(&mut self.show_user_attrs, "User attrs");
            if self.show_user_attrs && view.has_array_user_attributes() {
                ui.checkbox(&mut self.expand_user_attr_lists, "Expand lists");
            }
        });
        ui.separator();
        let param_cols = view.numeric_columns(&param_names);
        let obj_cols = view.numeric_columns(&obj_names);
        let attr_cols = if self.show_user_attrs {
            view.user_attribute_columns(self.expand_user_attr_lists)
        } else {
            Vec::new()
        };
        let trial_ids = &view.trial_ids;
        let pareto_rank = &view.pareto_rank;

        use egui_extras::{Column, TableBuilder};

        let mut clicked_trial: Option<u32> = None;
        let mut pin_toggled: Option<u32> = None;

        egui::ScrollArea::horizontal().show(ui, |ui| {
            // Emphasize the stripe color to make it easy to tell even/odd rows apart.
            ui.visuals_mut().faint_bg_color = crate::theme::TABLE_STRIPE_BG();
            TableBuilder::new(ui)
                .striped(true)
                .resizable(true)
                .column(Column::exact(30.0)) // Pin column
                .column(Column::initial(110.0).at_least(50.0)) // Trial Number
                .columns(Column::initial(90.0).at_least(50.0), param_names.len()) // per variable
                .columns(Column::initial(90.0).at_least(50.0), obj_names.len()) // per objective
                .columns(Column::initial(110.0).at_least(60.0), attr_cols.len()) // user attrs
                .column(Column::initial(90.0).at_least(50.0)) // Pareto Rank
                .header(20.0, |mut header| {
                    header.col(|ui| {
                        ui.strong("📌");
                    });
                    header.col(|ui| {
                        ui.strong("Trial Number");
                    });
                    for name in &param_names {
                        header.col(|ui| {
                            ui.strong(name);
                        });
                    }
                    for name in &obj_names {
                        header.col(|ui| {
                            ui.strong(name);
                        });
                    }
                    for column in &attr_cols {
                        header.col(|ui| {
                            ui.strong(format!("User attr: {}", column.label()));
                        });
                    }
                    header.col(|ui| {
                        ui.strong("Pareto Rank");
                    });
                })
                .body(|body| {
                    body.rows(18.0, visible.len(), |mut row| {
                        let idx = visible[row.index()];
                        let trial_id = trial_ids.get(idx).copied().unwrap_or(idx as u32);
                        // Display Optuna's trial.number (the 0-based creation-order
                        // number within the Study).
                        let trial_number = view.df.get_trial_number(idx).unwrap_or(idx as u32);
                        let rank = pareto_rank.get(idx).copied().unwrap_or(0);
                        let is_highlighted = highlighted == Some(trial_id);
                        let is_pinned = pinned.contains(&trial_id);

                        row.col(|ui| {
                            let pin_label = if is_pinned { "📌" } else { "·" };
                            if ui.small_button(pin_label).clicked() {
                                pin_toggled = Some(trial_id);
                            }
                        });
                        row.col(|ui| {
                            let res = ui.selectable_label(is_highlighted, trial_number.to_string());
                            if res.clicked() {
                                clicked_trial = Some(trial_id);
                            }
                            if is_highlighted {
                                ui.painter().rect_filled(res.rect, 0.0, COLOR_LINK());
                            }
                        });
                        for col in &param_cols {
                            row.col(|ui| {
                                let v = col.and_then(|c| c.get(idx)).copied().unwrap_or(0.0);
                                ui.label(format!("{:.3}", v));
                            });
                        }
                        for col in &obj_cols {
                            row.col(|ui| {
                                let v = col.and_then(|c| c.get(idx)).copied().unwrap_or(0.0);
                                ui.label(format!("{:.4}", v));
                            });
                        }
                        for column in &attr_cols {
                            row.col(|ui| {
                                let value = user_attribute_preview(column.value(&view.df, idx));
                                ui.add(egui::Label::new(value.as_str()).truncate())
                                    .on_hover_text(value);
                            });
                        }
                        row.col(|ui| {
                            ui.label(rank.to_string());
                        });
                    });
                });
        });

        if let Some(trial_id) = clicked_trial {
            selection.highlight(ui, trial_id);
        }
        if let Some(trial_id) = pin_toggled {
            // Ignore limit error for now; UI notification is handled by caller
            let _ = app_state.toggle_pinned_trial(trial_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attribute_preview_bounds_large_strings_and_json() {
        let text = Value::String("あ".repeat(100));
        let preview = user_attribute_preview(Some(&text));
        assert_eq!(preview, format!("{}…", "あ".repeat(85)));
        let array = serde_json::json!(["あ".repeat(1000), "end"]);
        let preview = user_attribute_preview(Some(&array));
        assert!(preview.starts_with("[\"あ"));
        assert!(preview.ends_with('…'));
        assert!(preview.len() <= 259);
        assert_eq!(
            user_attribute_preview(Some(&serde_json::json!([1, false]))),
            "[1,false]"
        );
    }

    #[test]
    fn user_attributes_default_on_and_old_widget_state_loads_on() {
        assert!(TrialTable::default().show_user_attrs);
        let table: TrialTable = serde_json::from_str("{}").unwrap();
        assert!(table.show_user_attrs);
    }
}

#[cfg(test)]
#[path = "trial_table_tests.rs"]
mod rendering_tests;
