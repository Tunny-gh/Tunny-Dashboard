use crate::ui::widgets::region_selection::RegionSelection;
use std::collections::HashMap;

use crate::io::artifacts::ArtifactEntry;
use crate::state::types::{Direction, StudyContext, StudyView};
use crate::theme::chart_colors::{COLOR_NON_PARETO, COLOR_PARETO};
use crate::ui::widgets::common::plot_legend::AutoLegend;
use crate::ui::widgets::common::plot_nav::{apply_wheel_zoom, UnifiedNav};
use crate::ui::widgets::common::range_math::value_range;
use crate::ui::widgets::trial_detail_modal::{
    axis_row, resolve_click_hover, show_hover_tooltip, TrialDetailModal, TrialDetailTarget,
};

/// A Slice scatter widget of parameter vs. objective function.
///
/// Plots the selected parameter value on the X axis and the selected objective function
/// value on the Y axis, highlighting Pareto-optimal (pareto_rank == 0) trials with the
/// accent color.
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SliceChart {
    pub selected_param_idx: usize,
    pub selected_obj_idx: usize,
    /// Y axis (objective function) log-scale toggle
    pub log_scale: bool,
    /// Trial detail modal opened by clicking a point.
    #[serde(skip)]
    pub detail_modal: TrialDetailModal,
}

impl SliceChart {
    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        study: &StudyContext,
        artifact_map: &HashMap<u32, Vec<ArtifactEntry>>,
        filter: crate::state::filter::TrialFilter<'_>,
        region: &mut RegionSelection,
    ) {
        let view = &study.view;
        let param_names = &study.meta.param_names;
        let obj_names = &study.meta.objective_names;
        let directions = &study.meta.directions;
        if view.row_count() == 0 {
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new("No trial data.").weak());
            });
            return;
        }

        if param_names.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new("No parameters.").weak());
            });
            return;
        }

        if obj_names.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new("No objectives.").weak());
            });
            return;
        }

        // Clamp indices (avoids out-of-range access after a data update)
        self.selected_param_idx = self.selected_param_idx.min(param_names.len() - 1);
        self.selected_obj_idx = self.selected_obj_idx.min(obj_names.len() - 1);

        // Toolbar: parameter / objective function selection ComboBoxes
        ui.horizontal(|ui| {
            ui.label("Parameter:");
            egui::ComboBox::from_id_salt("slice_param_combo")
                .selected_text(&param_names[self.selected_param_idx])
                .show_ui(ui, |ui| {
                    for (i, name) in param_names.iter().enumerate() {
                        ui.selectable_value(&mut self.selected_param_idx, i, name);
                    }
                });

            ui.label("Objective:");
            egui::ComboBox::from_id_salt("slice_obj_combo")
                .selected_text(&obj_names[self.selected_obj_idx])
                .show_ui(ui, |ui| {
                    for (i, name) in obj_names.iter().enumerate() {
                        ui.selectable_value(&mut self.selected_obj_idx, i, name);
                    }
                });

            // Y axis log-scale toggle (same behavior as the optimization history chart)
            ui.separator();
            if ui.selectable_label(self.log_scale, "Log Scale").clicked() {
                self.log_scale = !self.log_scale;
            }
        });

        let param_name = &param_names[self.selected_param_idx];
        let obj_idx = self.selected_obj_idx;

        let is_single = directions.len() == 1;
        let minimize = is_single && matches!(directions.first(), Some(Direction::Minimize));
        let (highlighted_pts, normal_pts, dimmed, best) = plot_points(
            view, param_name, obj_names, obj_idx, is_single, minimize, filter,
        );

        let (highlight_label, normal_label) = if is_single {
            ("Best", "Trials")
        } else {
            ("Pareto", "Non-Pareto")
        };

        // In log-scale mode, draw with the Y value converted via log10. Only positive
        // values are converted; values <= 0 are passed through unchanged (since log10 is
        // undefined for them).
        let log_scale = self.log_scale;
        let apply_log = |[x, y]: [f64; 2]| -> [f64; 2] {
            [x, if log_scale && y > 0.0 { y.log10() } else { y }]
        };

        // Candidates for point-click hit testing (trial_id, row index, plot coordinates).
        // The plot coordinates use the log-converted Y to match the drawing.
        let hit_candidates =
            compute_hit_candidates(view, param_name, obj_names, obj_idx, log_scale);

        let plot_name = "slice_chart_plot";
        let mut plot = egui_plot::Plot::new(plot_name)
            .unified_nav()
            .allow_boxed_zoom(false)
            .x_axis_label(param_name)
            .y_axis_label(&obj_names[obj_idx]);
        if log_scale {
            plot = crate::ui::widgets::common::log_scale::apply_log_y_axis(plot, ui);
        }

        let mut clicked_detail: Option<(u32, usize)> = None;
        // The point currently under the mouse hover (trial_id, row index). Used for tooltip display.
        let mut hovered_detail: Option<(u32, usize)> = None;
        let response = plot.show_with_auto_legend(ui, |plot_ui| {
            apply_wheel_zoom(plot_ui);
            // Detects the target of a point click/hover.
            (clicked_detail, hovered_detail) = resolve_click_hover(plot_ui, &hit_candidates);
            if !dimmed.is_empty() {
                let pts: egui_plot::PlotPoints = dimmed.into_iter().map(apply_log).collect();
                plot_ui.points(
                    egui_plot::Points::new("Unselected Trials", pts)
                        .color(crate::theme::chart_colors::COLOR_UNSELECTED_POINT())
                        .radius(1.5),
                );
            }
            if !normal_pts.is_empty() {
                let pts: egui_plot::PlotPoints = normal_pts.into_iter().map(apply_log).collect();
                plot_ui.points(
                    egui_plot::Points::new(normal_label, pts)
                        .color(COLOR_NON_PARETO())
                        .radius(1.5),
                );
            }
            if !highlighted_pts.is_empty() {
                let pts: egui_plot::PlotPoints =
                    highlighted_pts.into_iter().map(apply_log).collect();
                plot_ui.points(
                    egui_plot::Points::new(highlight_label, pts)
                        .color(COLOR_PARETO())
                        .radius(3.0),
                );
            }
        });

        let objective = view.numeric_column(&obj_names[obj_idx]);
        region.interact_visible(
            ui,
            &response,
            Some(plot_name),
            hit_candidates.iter().copied(),
            |trial, row, hidden| {
                let name = if !crate::state::filter::includes_trial(filter, trial) {
                    "Unselected Trials"
                } else {
                    let highlighted = if is_single {
                        objective
                            .and_then(|col| col.get(row))
                            .is_some_and(|&value| value == best)
                    } else {
                        view.pareto_rank.get(row).copied().unwrap_or(0) == 0
                    };
                    if highlighted {
                        highlight_label
                    } else {
                        normal_label
                    }
                };
                !hidden.hidden_items.contains(&egui::Id::new(name))
            },
        );

        // If there's a hovered point, show a summary tooltip at the pointer position.
        if let Some((_, row)) = hovered_detail {
            let trial_number = view.df.get_trial_number(row).unwrap_or(row as u32);
            let rank = view.pareto_rank.get(row).copied().unwrap_or(0);
            let obj_label = obj_names.get(obj_idx).cloned().unwrap_or_default();
            let obj_col = obj_names
                .get(obj_idx)
                .and_then(|name| view.numeric_column(name));
            let rows = vec![
                axis_row(param_name, view.numeric_column(param_name), row),
                axis_row(&obj_label, obj_col, row),
                ("Pareto Rank".to_string(), rank.to_string()),
            ];
            show_hover_tooltip(ui, "slice_hover_tooltip", trial_number, &rows);
        }

        // A point click opens the trial detail modal (scatter plot info = Pareto rank).
        if let Some((trial_id, row)) = clicked_detail {
            let rank = view.pareto_rank.get(row).copied().unwrap_or(0);
            let context = vec![("Pareto Rank".to_string(), rank.to_string())];
            self.detail_modal.open(TrialDetailTarget {
                trial_id,
                row_index: row,
                context,
            });
        }

        self.detail_modal
            .show(ui, view, param_names, obj_names, artifact_map);
    }
}

/// Returns candidates for point-click hit testing (trial_id, row index, plot coordinates [x, y]).
/// When `log_scale` is enabled, Y is log10-converted to match the drawing position.
/// Points with NaN/Inf are skipped.
fn compute_hit_candidates(
    view: &StudyView,
    param_name: &str,
    obj_names: &[String],
    obj_idx: usize,
    log_scale: bool,
) -> Vec<(u32, usize, [f64; 2])> {
    let param_col = view.numeric_column(param_name);
    let obj_col = obj_names
        .get(obj_idx)
        .and_then(|name| view.numeric_column(name));
    let (Some(params), Some(objs)) = (param_col, obj_col) else {
        return Vec::new();
    };
    (0..view.row_count())
        .filter_map(|i| {
            let x = params.get(i).copied()?;
            let y = objs.get(i).copied()?;
            if !x.is_finite() || !y.is_finite() {
                return None;
            }
            let trial_id = view.trial_ids.get(i).copied().unwrap_or(i as u32);
            let y_plot = if log_scale && y > 0.0 { y.log10() } else { y };
            Some((trial_id, i, [x, y_plot]))
        })
        .collect()
}

/// Computes the drawing points of the Slice chart from a view (a testable pure function).
///
/// - Returns a point series with the parameter matching `param_name` on the X axis and
///   the objective function `obj_names[obj_idx]` on the Y axis
/// - When `single_objective=true`: classifies the trial with the best value (minimum for
///   minimize, maximum for maximize) into the 1st tuple element and the rest into the 2nd
/// - When `single_objective=false`: classifies pareto_rank == 0 into the 1st element and
///   the rest into the 2nd
/// - Returns empty when `param_name` doesn't exist in the view, or `obj_idx` is out of range
/// - Skips NaN/Inf values
#[cfg(test)]
fn compute_plot_points(
    view: &StudyView,
    param_name: &str,
    obj_names: &[String],
    obj_idx: usize,
    single_objective: bool,
    minimize: bool,
) -> (Vec<[f64; 2]>, Vec<[f64; 2]>) {
    let (highlighted, normal, _, _) = plot_points(
        view,
        param_name,
        obj_names,
        obj_idx,
        single_objective,
        minimize,
        None,
    );
    (highlighted, normal)
}

type SlicePointSeries = (Vec<[f64; 2]>, Vec<[f64; 2]>, Vec<[f64; 2]>, f64);

fn plot_points(
    view: &StudyView,
    param_name: &str,
    obj_names: &[String],
    obj_idx: usize,
    single_objective: bool,
    minimize: bool,
    filter: crate::state::filter::TrialFilter<'_>,
) -> SlicePointSeries {
    let param_col = view.numeric_column(param_name);
    let obj_col = obj_names
        .get(obj_idx)
        .and_then(|name| view.numeric_column(name));
    let (Some(params), Some(objs)) = (param_col, obj_col) else {
        return (vec![], vec![], vec![], f64::NAN);
    };

    // Collect valid points (skipping NaN/Inf)
    let valid: Vec<(usize, f64, f64, u32)> = (0..view.row_count())
        .filter_map(|i| {
            let x = params.get(i).copied()?;
            let y = objs.get(i).copied()?;
            if !x.is_finite() || !y.is_finite() {
                return None;
            }
            let rank = view.pareto_rank.get(i).copied().unwrap_or(0);
            Some((i, x, y, rank))
        })
        .collect();

    let best = if single_objective {
        let y_range = value_range(valid.iter().map(|(_, _, y, _)| *y));
        if minimize {
            y_range.map(|(mn, _)| mn).unwrap_or(f64::INFINITY)
        } else {
            y_range.map(|(_, mx)| mx).unwrap_or(f64::NEG_INFINITY)
        }
    } else {
        f64::NAN
    };
    let mut highlighted = Vec::new();
    let mut normal = Vec::new();
    let mut dimmed = Vec::new();
    for (row, x, y, rank) in valid {
        let trial_id = view.trial_ids.get(row).copied().unwrap_or(row as u32);
        if !crate::state::filter::includes_trial(filter, trial_id) {
            dimmed.push([x, y]);
        } else if (single_objective && y == best) || (!single_objective && rank == 0) {
            highlighted.push([x, y]);
        } else {
            normal.push([x, y]);
        }
    }
    (highlighted, normal, dimmed, best)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Arc;
    use tdashboard_analysis::dataframe::{DataFrame, TrialRow as CoreRow};

    fn make_view(param_vals: &[f64], obj_vals: &[f64], pareto_ranks: Vec<u32>) -> StudyView {
        let n = param_vals.len();
        let core_rows: Vec<CoreRow> = (0..n)
            .map(|i| CoreRow {
                trial_id: i as u32,
                trial_number: i as u32,
                param_display: HashMap::from([("x".to_string(), param_vals[i])]),
                distribution_metadata: Default::default(),
                param_category_label: HashMap::new(),
                objective_values: vec![obj_vals[i]],
                user_attrs_numeric: HashMap::new(),
                user_attrs_string: HashMap::new(),
                user_attrs_json: HashMap::new(),
                constraint_values: vec![],
            })
            .collect();
        let df = DataFrame::from_trials(
            &core_rows,
            &["x".to_string()],
            &["obj0".to_string()],
            &[],
            &[],
            0,
        );
        StudyView::new(Arc::new(df), pareto_ranks)
    }

    fn make_empty_view() -> StudyView {
        let df = DataFrame::from_trials(&[], &[], &[], &[], &[], 0);
        StudyView::new(Arc::new(df), vec![])
    }

    #[test]
    fn test_compute_plot_points_empty() {
        let view = make_empty_view();
        let obj_names = vec!["obj0".to_string()];
        let (highlighted, normal) = compute_plot_points(&view, "x", &obj_names, 0, false, true);
        assert!(highlighted.is_empty());
        assert!(normal.is_empty());
        let view = make_view(&[1.0, 3.0], &[2.0, 4.0], vec![0, 1]);
        let (highlighted, normal) = compute_plot_points(&view, "y", &obj_names, 0, false, true);
        assert!(highlighted.is_empty());
        assert!(normal.is_empty());
        let view = make_view(&[1.0], &[2.0], vec![0]);
        let (highlighted, normal) = compute_plot_points(&view, "x", &obj_names, 1, false, true);
        assert!(highlighted.is_empty());
        assert!(normal.is_empty());
    }

    #[test]
    fn test_compute_plot_points_pareto_classification() {
        let view = make_view(&[1.0, 3.0, 5.0], &[2.0, 4.0, 6.0], vec![0, 1, 0]);
        let obj_names = vec!["obj0".to_string()];
        let (pareto, non_pareto) = compute_plot_points(&view, "x", &obj_names, 0, false, true);
        assert_eq!(pareto.len(), 2);
        assert_eq!(non_pareto.len(), 1);
        assert_eq!(pareto[0], [1.0, 2.0]);
        assert_eq!(non_pareto[0], [3.0, 4.0]);
    }

    #[test]
    fn test_compute_plot_points_single_obj_minimize() {
        let view = make_view(&[1.0, 2.0, 3.0], &[5.0, 3.0, 7.0], vec![0; 3]);
        let obj_names = vec!["obj0".to_string()];
        let (best, others) = compute_plot_points(&view, "x", &obj_names, 0, true, true);
        assert_eq!(best.len(), 1);
        assert_eq!(best[0], [2.0, 3.0]);
        assert_eq!(others.len(), 2);
        let view = make_view(&[1.0, 2.0, 3.0], &[5.0, 9.0, 7.0], vec![0; 3]);
        let obj_names = vec!["obj0".to_string()];
        let (best, others) = compute_plot_points(&view, "x", &obj_names, 0, true, false);
        assert_eq!(best.len(), 1);
        assert_eq!(best[0], [2.0, 9.0]);
        assert_eq!(others.len(), 2);
    }

    #[test]
    fn test_compute_plot_points_skips_nan_obj() {
        use tdashboard_analysis::dataframe::{DataFrame, TrialRow as CoreRow};
        // Rows whose obj_vals contains NaN are skipped
        let core_rows: Vec<CoreRow> = vec![
            CoreRow {
                trial_id: 0,
                trial_number: 0,
                param_display: HashMap::from([("x".to_string(), 1.0)]),
                distribution_metadata: Default::default(),
                param_category_label: HashMap::new(),
                objective_values: vec![], // no objective function → NaN
                user_attrs_numeric: HashMap::new(),
                user_attrs_string: HashMap::new(),
                user_attrs_json: HashMap::new(),
                constraint_values: vec![],
            },
            CoreRow {
                trial_id: 1,
                trial_number: 1,
                param_display: HashMap::from([("x".to_string(), 3.0)]),
                distribution_metadata: Default::default(),
                param_category_label: HashMap::new(),
                objective_values: vec![4.0],
                user_attrs_numeric: HashMap::new(),
                user_attrs_string: HashMap::new(),
                user_attrs_json: HashMap::new(),
                constraint_values: vec![],
            },
        ];
        let df = DataFrame::from_trials(
            &core_rows,
            &["x".to_string()],
            &["obj0".to_string()],
            &[],
            &[],
            0,
        );
        let view = StudyView::new(Arc::new(df), vec![0, 1]);
        let obj_names = vec!["obj0".to_string()];
        let (highlighted, normal) = compute_plot_points(&view, "x", &obj_names, 0, false, true);
        assert!(highlighted.is_empty());
        assert_eq!(normal.len(), 1);
        assert_eq!(normal[0], [3.0, 4.0]);
    }
}
