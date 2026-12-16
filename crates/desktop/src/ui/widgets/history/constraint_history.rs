use egui_plot::{HLine, HoverPosition, Plot, Points};
use tdashboard_analysis::constraints::{self, HistoryPoint, NormalizationScales};
use tdashboard_study::{InputStamp, StudyInput};

use super::state_colors::empty_state;
use crate::state::filter::{includes_trial, TrialSelection};
use crate::theme::chart_colors::{COLOR_NON_PARETO, COLOR_NON_PARETO_DIM};
use crate::ui::widgets::common::log_scale::LogAxes;
use crate::ui::widgets::common::plot_nav::{apply_trial_navigation, UnifiedNav};
use crate::ui::widgets::region_selection::RegionSelection;

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ConstraintHistory {
    pub(crate) log_axes: LogAxes,
    #[serde(skip)]
    individual: bool,
    #[serde(skip)]
    selected: Option<String>,
    #[serde(skip)]
    normalized: bool,
    #[serde(skip)]
    automatic_scales: Option<(InputStamp, NormalizationScales)>,
    #[serde(skip)]
    cache: Option<HistoryCache>,
}

struct HistoryCache {
    stamp: InputStamp,
    constraint: Option<String>,
    overrides: Option<NormalizationScales>,
    scale_details: Option<String>,
    points: Vec<HistoryPoint>,
}

impl ConstraintHistory {
    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        input: &StudyInput,
        overrides: &mut NormalizationScales,
        selection: &TrialSelection,
        region: &mut RegionSelection,
    ) {
        let stamp = input.stamp().input;
        let data = input.data();
        let ids = &data.constraint_schema().ids;
        if self
            .cache
            .as_ref()
            .is_some_and(|cache| cache.stamp.study != stamp.study)
        {
            *self = Self::default();
        }
        if ids.is_empty() {
            empty_state(ui, "Constraint data unavailable.");
            return;
        }
        if self.selected.as_ref().is_none_or(|id| !ids.contains(id)) {
            self.selected = ids.first().cloned();
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.individual, false, "Total Violation");
            ui.selectable_value(&mut self.individual, true, "Individual Constraint");
            if self.individual {
                egui::ComboBox::from_id_salt("constraint_history_constraint")
                    .selected_text(self.selected.as_deref().unwrap_or_default())
                    .show_ui(ui, |ui| {
                        for id in ids {
                            ui.selectable_value(&mut self.selected, Some(id.clone()), id);
                        }
                    });
            }
            ui.checkbox(&mut self.normalized, "Normalize");
            ui.menu_button("Normalization Scales", |ui| {
                let automatic = study_automatic_scales(&mut self.automatic_scales, input);
                ui.label("Enter a positive value to override the automatic scale.");
                egui::ScrollArea::vertical()
                    .max_height(230.0)
                    .show(ui, |ui| {
                        for id in ids {
                            ui.push_id(id, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(id);
                                    ui.weak(format!("Auto: {}", automatic[id]));
                                    let mut value = overrides
                                        .get(id)
                                        .copied()
                                        .filter(|value| value.is_finite() && *value > 0.0)
                                        .unwrap_or_default();
                                    let edit = egui::DragValue::new(&mut value)
                                        .speed(0.1)
                                        .custom_formatter(|value, _| {
                                            if value == 0.0 {
                                                "Set Manual".into()
                                            } else {
                                                value.to_string()
                                            }
                                        });
                                    if ui.add(edit).changed() && value.is_finite() && value > 0.0 {
                                        overrides.insert(id.clone(), value);
                                    }
                                    if ui
                                        .add_enabled(
                                            overrides.contains_key(id),
                                            egui::Button::new("Use Automatic"),
                                        )
                                        .clicked()
                                    {
                                        overrides.remove(id);
                                    }
                                });
                            });
                        }
                    });
            });
        });

        let constraint = self.selected.as_deref().filter(|_| self.individual);
        let overrides = self.normalized.then_some(&*overrides);
        if self.cache.as_ref().is_none_or(|cache| {
            cache.stamp != stamp
                || cache.constraint.as_deref() != constraint
                || cache.overrides.as_ref() != overrides
        }) {
            let scales = overrides.map(|overrides| {
                let automatic = study_automatic_scales(&mut self.automatic_scales, input);
                constraints::effective_scales(automatic, overrides)
            });
            let scale_details = scales.as_ref().map(|scales| {
                ids.iter()
                    .filter(|id| constraint.is_none_or(|selected| id.as_str() == selected))
                    .map(|id| format!("{id}: {}", scales[id]))
                    .collect::<Vec<_>>()
                    .join(", ")
            });
            self.cache = Some(HistoryCache {
                stamp,
                constraint: constraint.map(str::to_owned),
                overrides: overrides.cloned(),
                scale_details,
                points: constraints::history(data, constraint, scales.as_ref()),
            });
        }
        let cache = self.cache.as_ref().unwrap();
        let points = &cache.points;
        if points.is_empty() {
            empty_state(ui, "No completed trials with plottable constraint values.");
            return;
        }

        let name = constraint.unwrap_or("Total Violation");
        let scale_label = if self.normalized { "Normalized" } else { "Raw" };
        let filter = selection.filter();
        let raw = |point: &HistoryPoint| [f64::from(point.number), point.value];
        let axes = self.log_axes.controls(ui, points.iter().map(raw));
        let mut selected = Vec::new();
        let mut dimmed = Vec::new();
        for point in points {
            let target = if includes_trial(filter, point.trial_id) {
                &mut selected
            } else {
                &mut dimmed
            };
            target.push(axes.point(raw(point)));
        }
        let boundary_color = ui.visuals().weak_text_color();
        let mut plot = Plot::new((
            "constraint_history",
            stamp.study,
            constraint,
            self.normalized,
        ))
        .trial_nav(ui, axes)
        .x_axis_label("Trial Number")
        .y_axis_label(format!("{name} ({scale_label})"));
        if !axes.y {
            plot = plot.include_y(0.0);
        }
        let response = plot
            .label_formatter(|hover| {
                let HoverPosition::NearDataPoint { position, .. } = hover else {
                    return None;
                };
                let index = points
                    .binary_search_by(|point| axes.point(raw(point))[0].total_cmp(&position.x))
                    .ok()?;
                let point = points[index];
                let mut text = format!(
                    "Trial #{}\n{name} ({scale_label}): {}",
                    point.number, point.value
                );
                if let Some(details) = &cache.scale_details {
                    text.push_str(&format!("\nRaw: {}\nScales: {details}", point.raw));
                }
                Some(text)
            })
            .show(ui, |plot| {
                apply_trial_navigation(plot, axes);
                if !axes.y {
                    plot.hline(
                        HLine::new("Feasibility Boundary", 0.0)
                            .color(boundary_color)
                            .allow_hover(false),
                    );
                }
                plot.points(
                    Points::new("Unselected Trials", dimmed)
                        .radius(3.0)
                        .color(COLOR_NON_PARETO_DIM()),
                );
                plot.points(
                    Points::new("Trials", selected)
                        .radius(3.0)
                        .color(COLOR_NON_PARETO()),
                );
            });
        region.interact(
            ui,
            &response,
            points
                .iter()
                .enumerate()
                .map(|(index, point)| (point.trial_id, index, axes.point(raw(point)))),
        );
    }
}

fn study_automatic_scales<'a>(
    cache: &'a mut Option<(InputStamp, NormalizationScales)>,
    input: &StudyInput,
) -> &'a NormalizationScales {
    let stamp = input.stamp().input;
    if cache.as_ref().is_none_or(|(cached, _)| *cached != stamp) {
        *cache = Some((stamp, constraints::automatic_scales(input.data())));
    }
    &cache.as_ref().unwrap().1
}
