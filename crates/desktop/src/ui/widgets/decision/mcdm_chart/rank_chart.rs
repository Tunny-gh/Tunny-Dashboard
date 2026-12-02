use crate::state::results::McdmResult;
use crate::state::types::StudyView;
use crate::theme::chart_colors::{
    COLOR_BAR_ACCENT, COLOR_BAR_NEGATIVE, COLOR_BAR_PRIMARY, COLOR_EMPTY_STATE,
};

use super::controls::McdmControls;
use super::ranking::{enumerate_ranked, selected_ranks};

/// UI state for the MCDM ranking bar chart.
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct McdmRankChart {
    pub controls: McdmControls,
}

impl McdmRankChart {
    pub fn adopt_compute_state(&mut self, src: &Self) {
        self.controls.adopt_compute_state(&src.controls);
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        view: &StudyView,
        obj_names: &[String],
        result: Option<&McdmResult>,
        filter: crate::state::filter::TrialFilter<'_>,
    ) {
        if !self.controls.show_controls(ui, obj_names, "mcdm_rank") {
            return;
        }

        if self.controls.computing {
            return;
        }

        let Some(result) = result else {
            ui.vertical_centered(|ui| {
                ui.colored_label(COLOR_EMPTY_STATE(), "Press Run to compute MCDM ranking");
            });
            return;
        };

        ui.label(format!(
            "Computed in {:.1}ms ({})",
            result.duration_ms(),
            result.method_label()
        ));

        let label_width = 100.0_f32;
        let bar_height = 20.0_f32;
        let bar_gap = 4.0_f32;
        let value_text_width = 60.0_f32;

        if let McdmResult::PrometheeI(r) = result {
            let entries: Vec<_> = selected_ranks(
                &r.ranked_indices_i,
                &view.trial_ids,
                filter,
                self.controls.top_n.value(),
            )
            .collect();
            if entries.is_empty() {
                ui.label("No data");
                return;
            }
            let max_val = r
                .phi_plus
                .iter()
                .chain(r.phi_minus.iter())
                .fold(0.0_f64, |a, &b| a.max(b));
            egui::ScrollArea::vertical().show(ui, |ui| {
                let available_width = ui.available_width() - label_width - value_text_width - 8.0;
                let bar_max_width = (available_width / 2.0).max(25.0);
                show_axis_titles(ui, label_width, "Positive and Negative Flow");
                for (_, row) in entries {
                    let idx = row as usize;
                    let trial_number = view.df.get_trial_number(idx).unwrap_or(idx as u32);
                    // Access defensively via index, same as the neighboring incomparable_counts.
                    let phi_plus = r.phi_plus.get(idx).copied().unwrap_or(0.0);
                    let phi_minus = r.phi_minus.get(idx).copied().unwrap_or(0.0);
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [label_width, bar_height],
                            egui::Label::new(
                                egui::RichText::new(format!("Trial {trial_number}"))
                                    .text_style(egui::TextStyle::Body),
                            )
                            .truncate(),
                        );
                        let phi_plus_w = if max_val > 0.0 {
                            (phi_plus / max_val * bar_max_width as f64) as f32
                        } else {
                            0.0
                        };
                        let phi_minus_w = if max_val > 0.0 {
                            (phi_minus / max_val * bar_max_width as f64) as f32
                        } else {
                            0.0
                        };
                        let (rect_plus, _) = ui.allocate_exact_size(
                            egui::vec2(bar_max_width, bar_height - bar_gap),
                            egui::Sense::hover(),
                        );
                        if ui.is_rect_visible(rect_plus) {
                            ui.painter().rect_filled(
                                egui::Rect::from_min_size(
                                    rect_plus.min,
                                    egui::vec2(phi_plus_w, rect_plus.height()),
                                ),
                                2.0,
                                COLOR_BAR_PRIMARY(),
                            );
                        }
                        let (rect_minus, _) = ui.allocate_exact_size(
                            egui::vec2(bar_max_width, bar_height - bar_gap),
                            egui::Sense::hover(),
                        );
                        if ui.is_rect_visible(rect_minus) {
                            ui.painter().rect_filled(
                                egui::Rect::from_min_size(
                                    rect_minus.min,
                                    egui::vec2(phi_minus_w, rect_minus.height()),
                                ),
                                2.0,
                                COLOR_BAR_NEGATIVE(),
                            );
                        }
                        let incomparable = r
                            .incomparable_counts
                            .get(idx)
                            .copied()
                            .unwrap_or(0);
                        if incomparable > 0 {
                            ui.label(format!(
                                "Φ+{:.3} Φ-{:.3} \u{21F9}{incomparable}",
                                phi_plus, phi_minus
                            ))
                            .on_hover_text(format!(
                                "\u{21F9}{incomparable}: incomparable with {incomparable} trial(s) in the PROMETHEE I partial order \
                                 (neither trial outranks the other on both \u{3a6}+ and \u{3a6}-). \
                                 The displayed order is a tie-break for reference only."
                            ));
                        } else {
                            ui.label(format!("Φ+{:.3} Φ-{:.3}", phi_plus, phi_minus));
                        }
                    });
                }
            });
            return;
        }

        if let McdmResult::PrometheeII(r) = result {
            let entries: Vec<_> = selected_ranks(
                &r.ranked_indices_ii,
                &view.trial_ids,
                filter,
                self.controls.top_n.value(),
            )
            .collect();
            if entries.is_empty() {
                ui.label("No data");
                return;
            }
            let max_abs = r.phi_net.iter().fold(0.0_f64, |a, &b| a.max(b.abs()));
            egui::ScrollArea::vertical().show(ui, |ui| {
                let available_width = ui.available_width() - label_width - value_text_width - 8.0;
                let bar_max_width = available_width.max(50.0);
                show_axis_titles(ui, label_width, "Net Flow Magnitude");
                for (_, row) in entries {
                    let idx = row as usize;
                    let trial_number = view.df.get_trial_number(idx).unwrap_or(idx as u32);
                    let phi_net = r.phi_net.get(idx).copied().unwrap_or(0.0);
                    let bar_w = if max_abs > 0.0 {
                        (phi_net.abs() / max_abs * bar_max_width as f64) as f32
                    } else {
                        0.0
                    };
                    let color = if phi_net >= 0.0 {
                        COLOR_BAR_PRIMARY()
                    } else {
                        COLOR_BAR_ACCENT()
                    };
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [label_width, bar_height],
                            egui::Label::new(
                                egui::RichText::new(format!("Trial {trial_number}"))
                                    .text_style(egui::TextStyle::Body),
                            )
                            .truncate(),
                        );
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(bar_max_width, bar_height - bar_gap),
                            egui::Sense::hover(),
                        );
                        if ui.is_rect_visible(rect) {
                            ui.painter().rect_filled(
                                egui::Rect::from_min_size(
                                    rect.min,
                                    egui::vec2(bar_w, rect.height()),
                                ),
                                2.0,
                                color,
                            );
                        }
                        ui.label(format!("{phi_net:.4}"));
                    });
                }
            });
            return;
        }

        let entries = enumerate_ranked(result, self.controls.top_n.value(), view, filter);
        if entries.is_empty() {
            ui.label("No data");
            return;
        }

        let max_score = entries.iter().map(|e| e.score).fold(0.0_f64, f64::max);
        let bar_color = COLOR_BAR_PRIMARY();

        egui::ScrollArea::vertical().show(ui, |ui| {
            let available_width = ui.available_width() - label_width - value_text_width - 8.0;
            let bar_max_width = available_width.max(50.0);
            show_axis_titles(ui, label_width, "Score");

            for entry in &entries {
                let trial_number = view
                    .df
                    .get_trial_number(entry.trial_idx)
                    .unwrap_or(entry.trial_idx as u32);
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [label_width, bar_height],
                        egui::Label::new(
                            egui::RichText::new(format!("Trial {trial_number}"))
                                .text_style(egui::TextStyle::Body),
                        )
                        .truncate(),
                    );

                    let bar_width = if max_score > 0.0 {
                        (entry.score / max_score * bar_max_width as f64) as f32
                    } else {
                        0.0
                    };

                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(bar_max_width, bar_height - bar_gap),
                        egui::Sense::hover(),
                    );
                    if ui.is_rect_visible(rect) {
                        let bar_rect = egui::Rect::from_min_size(
                            rect.min,
                            egui::vec2(bar_width, rect.height()),
                        );
                        ui.painter().rect_filled(bar_rect, 2.0, bar_color);
                    }

                    ui.label(format!("{:.4}", entry.score));
                });
            }
        });
    }
}

fn show_axis_titles(ui: &mut egui::Ui, label_width: f32, value_title: &str) {
    ui.horizontal(|ui| {
        let height = ui.text_style_height(&egui::TextStyle::Body);
        ui.add_sized([label_width, height], egui::Label::new("Trial"));
        ui.label(value_title);
    });
}
