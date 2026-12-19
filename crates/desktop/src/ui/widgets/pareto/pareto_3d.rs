use crate::state::app_state::AppState;
use crate::state::filter::includes_trial;
use crate::theme::chart_colors::{
    COLOR_HIGHLIGHT_PT, COLOR_INFEASIBLE, COLOR_NON_PARETO, COLOR_PARETO, COLOR_REPRESENTATIVE,
    COLOR_SURROGATE_FRONT,
};
use crate::theme::TOOLBAR_BTN_FG;
use crate::ui::widgets::pareto_2d::classify_rows;
use crate::ui::widgets::range_math::{expand_degenerate, value_range};
use crate::ui::widgets::scatter_3d::{
    compute_range_from_col, draw_3d_axes, draw_3d_grid, draw_depth_sorted_points, project_value_3d,
    setup_3d_canvas, show_hover_and_click_detail, show_objective_combo, ArcballCamera, DepthPoint,
    Range3DCache,
};
use crate::ui::widgets::trial_detail_modal::{axis_row, push_feasible_row, TrialDetailModal};

use super::comparison::comparison_fronts;

/// The Pareto 3D chart widget
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Pareto3dChart {
    pub x_objective: usize,
    pub y_objective: usize,
    pub z_objective: usize,
    pub camera: ArcballCamera,
    #[serde(skip)]
    range_cache: Range3DCache<(Option<tdashboard_study::AcquiredStamp>, [usize; 3], usize)>,
    #[cfg(test)]
    #[serde(skip)]
    range_computations: usize,
    /// Whether to show infeasible solutions (effective only for constrained Studies)
    pub show_infeasible: bool,
    /// Trial detail modal opened by clicking a point
    #[serde(skip)]
    pub detail_modal: TrialDetailModal,
}

impl Default for Pareto3dChart {
    fn default() -> Self {
        Self {
            x_objective: 0,
            y_objective: 1,
            z_objective: 2,
            camera: ArcballCamera::isometric_default(),
            range_cache: Range3DCache::default(),
            #[cfg(test)]
            range_computations: 0,
            show_infeasible: true,
            detail_modal: TrialDetailModal::new(),
        }
    }
}

/// Returns the drawing color and size of a 3D point (feasible only) from its Pareto rank
/// and selection state. Excluding infeasible points and applying COLOR_INFEASIBLE is
/// done by the caller.
pub fn determine_point_color_3d(rank: u32, alpha: u8) -> (egui::Color32, f32) {
    let (base_color, radius) = if rank == 0 {
        (COLOR_PARETO(), 5.0_f32)
    } else {
        (COLOR_NON_PARETO(), 3.0_f32)
    };
    let color = if alpha == 255 {
        base_color
    } else {
        egui::Color32::from_rgba_unmultiplied(base_color.r(), base_color.g(), base_color.b(), 60)
    };
    (color, radius)
}

impl Pareto3dChart {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        app_state: &AppState,
        selection: &mut crate::state::filter::TrialSelection,
        representatives: Option<&[usize]>,
    ) {
        let Some(ctx) = &app_state.current_study else {
            ui.centered_and_justified(|ui| {
                ui.label("Select a study");
            });
            return;
        };

        let obj_names = &ctx.meta.objective_names;
        if obj_names.len() < 3 {
            ui.centered_and_justified(|ui| {
                ui.label("Need at least 3 objectives for 3D view");
            });
            return;
        }

        let view = &ctx.view;
        let trial_count = view.row_count();
        let has_constraints = view.feasibility().has_constraints();

        let (axes, mut comparison) = ui
            .horizontal_wrapped(|ui| {
                show_objective_combo(ui, "X:", "pareto3d_x", &mut self.x_objective, obj_names);
                show_objective_combo(ui, "Y:", "pareto3d_y", &mut self.y_objective, obj_names);
                show_objective_combo(ui, "Z:", "pareto3d_z", &mut self.z_objective, obj_names);
                let axes = [self.x_objective, self.y_objective, self.z_objective]
                    .map(|index| obj_names.get(index).map(String::as_str).unwrap_or_default());
                if let Some(rows) = representatives {
                    if !rows.is_empty() {
                        ui.colored_label(COLOR_REPRESENTATIVE(), "New representatives");
                    }
                    if !app_state.pinned_trials.is_empty() {
                        ui.colored_label(COLOR_SURROGATE_FRONT(), "Pinned");
                    }
                    return (axes, None);
                }
                let comparison = comparison_fronts(ui, app_state, ctx, axes);
                if comparison.is_none() && has_constraints {
                    ui.separator();
                    ui.checkbox(&mut self.show_infeasible, "Show Infeasible");
                    ui.colored_label(
                        crate::theme::chart_colors::COLOR_UNVERIFIED(),
                        "Feasibility unverified",
                    );
                }
                (axes, comparison)
            })
            .inner;

        let front_only = representatives.is_none() && selection.pareto_only();
        let visible = |id| !front_only || includes_trial(selection.filter(), id);
        if let Some(series) = &mut comparison {
            series
                .base
                .points
                .retain(|&(row, _)| visible(view.trial_ids[row]));
        }
        let [x_name, y_name, z_name] = axes;
        let [x_col, y_col, z_col] = axes.map(|axis| view.numeric_column(axis));

        let ranges = if let Some(comparison) = &comparison {
            ui.horizontal_wrapped(|ui| {
                for series in comparison
                    .series()
                    .filter(|series| !series.points.is_empty())
                {
                    ui.horizontal(|ui| {
                        ui.colored_label(series.color, "●");
                        ui.label(series.name);
                    });
                }
            });
            std::array::from_fn(|axis| {
                value_range(
                    comparison
                        .series()
                        .flat_map(|series| series.points.iter().map(move |(_, point)| point[axis])),
                )
                .map(|(min, max)| expand_degenerate(min, max))
                .unwrap_or((-1.0, 1.0))
            })
        } else {
            let input = view.df.provenance();
            // Unstamped tables have no input identity with which to validate reuse.
            if input.is_none() {
                self.range_cache = Range3DCache::default();
            }
            let range_cache_key = (
                input,
                [self.x_objective, self.y_objective, self.z_objective],
                trial_count,
            );
            self.range_cache.get_or_compute(range_cache_key, || {
                #[cfg(test)]
                {
                    self.range_computations += 1;
                }
                [x_col, y_col, z_col].map(compute_range_from_col)
            })
        };

        let (painter, _rect, project, click_pos, hover_pos) = setup_3d_canvas(ui, &mut self.camera);

        draw_3d_grid(&painter, &project);

        draw_3d_axes(&painter, &project, axes, ranges);

        let highlighted = selection.highlighted_trial;
        let feas = view.feasibility();

        let capacity = comparison.as_ref().map_or(trial_count, |comparison| {
            comparison.series().map(|series| series.points.len()).sum()
        });
        let mut draw_calls = Vec::with_capacity(capacity);
        let mut highlight_call: Option<egui::Pos2> = None;
        // For left-click point hit testing (trial_id, row, and screen coordinates of drawn points)
        let mut candidates = Vec::with_capacity(
            comparison
                .as_ref()
                .map_or(trial_count, |comparison| comparison.base.points.len()),
        );

        if let Some(comparison) = &comparison {
            for (index, series) in comparison.series().enumerate() {
                for &(row, point) in &series.points {
                    let (pos, depth) = project_value_3d(&project, point, ranges);
                    if index == 0 {
                        if let Some(&trial_id) = view.trial_ids.get(row) {
                            candidates.push((trial_id, row, pos));
                            if highlighted == Some(trial_id) {
                                highlight_call = Some(pos);
                            }
                        }
                    }
                    draw_calls.push(DepthPoint {
                        pos,
                        depth,
                        color: series.color,
                        radius: 5.0,
                    });
                }
            }
        } else {
            let mut infeasible_draw_calls = Vec::new();
            let filter = selection.filter();
            for r in classify_rows(view) {
                if !visible(r.trial_id) {
                    continue;
                }
                let i = r.row;
                let xv = x_col.and_then(|c| c.get(i)).copied().unwrap_or(0.0);
                let yv = y_col.and_then(|c| c.get(i)).copied().unwrap_or(0.0);
                let zv = z_col.and_then(|c| c.get(i)).copied().unwrap_or(0.0);
                let (screen_pos, depth) = project_value_3d(&project, [xv, yv, zv], ranges);
                let trial_id = r.trial_id;

                if r.feasible != tdashboard_analysis::dataframe::FeasibilityState::Feasible {
                    if representatives.is_some()
                        || self.show_infeasible
                        || r.feasible
                            == tdashboard_analysis::dataframe::FeasibilityState::Unverified
                    {
                        infeasible_draw_calls.push(DepthPoint {
                            pos: screen_pos,
                            depth,
                            color: crate::theme::color_compute::trial_point_color(
                                filter,
                                trial_id,
                                if r.feasible
                                    == tdashboard_analysis::dataframe::FeasibilityState::Unverified
                                {
                                    crate::theme::chart_colors::COLOR_UNVERIFIED()
                                } else {
                                    COLOR_INFEASIBLE()
                                },
                            ),
                            radius: 3.0,
                        });
                        candidates.push((trial_id, i, screen_pos));
                    }
                    continue;
                }

                candidates.push((trial_id, i, screen_pos));

                if highlighted == Some(trial_id) {
                    highlight_call = Some(screen_pos);
                    continue;
                }

                let alpha = if includes_trial(filter, trial_id) {
                    255
                } else {
                    50
                };
                let rank = if representatives.is_some() && view.front.is_none() {
                    1
                } else {
                    r.rank
                };
                let (color, radius) = determine_point_color_3d(rank, alpha);
                draw_calls.push(DepthPoint {
                    pos: screen_pos,
                    depth,
                    color,
                    radius,
                });
            }
            draw_depth_sorted_points(&painter, &mut infeasible_draw_calls, None);
        }

        draw_depth_sorted_points(&painter, &mut draw_calls, None);

        let mut markers = std::collections::HashMap::new();
        if let Some(rows) = representatives {
            for &row in rows {
                markers.insert(row, "New representatives");
            }
            for &(id, row, pos) in &candidates {
                if app_state.pinned_trials.contains(&id) {
                    markers.insert(row, "Pinned");
                    painter.rect_stroke(
                        egui::Rect::from_center_size(pos, egui::vec2(16., 16.)),
                        0.,
                        egui::Stroke::new(2., COLOR_SURROGATE_FRONT()),
                        egui::StrokeKind::Middle,
                    );
                } else if markers.contains_key(&row) {
                    let dx = egui::vec2(8., 0.);
                    let dy = egui::vec2(0., 8.);
                    painter.add(egui::Shape::convex_polygon(
                        vec![pos - dy, pos + dx, pos + dy, pos - dx],
                        COLOR_REPRESENTATIVE(),
                        egui::Stroke::NONE,
                    ));
                }
            }
        }

        if let Some(pos) = highlight_call {
            if representatives.is_none() {
                painter.circle_filled(pos, 8.0, COLOR_HIGHLIGHT_PT());
            }
            painter.circle_stroke(pos, 9.5, egui::Stroke::new(1.5, TOOLBAR_BTN_FG()));
        }

        let details = |row: usize| {
            let mut rows = Vec::new();
            if let Some(role) = markers.get(&row) {
                rows.push(("Selection".to_owned(), (*role).to_owned()));
            }
            if representatives.is_none() || (view.front.is_some() && feas.is_feasible(row)) {
                if let Some(rank) = view.pareto_rank.get(row) {
                    rows.push(("Pareto Rank".to_owned(), rank.to_string()));
                }
            }
            rows
        };
        let mut clicked = None;
        show_hover_and_click_detail(
            ui,
            view,
            &candidates,
            hover_pos,
            click_pos,
            "pareto3d_hover_tooltip",
            &mut self.detail_modal,
            |row| {
                let mut rows = vec![
                    axis_row(x_name, x_col, row),
                    axis_row(y_name, y_col, row),
                    axis_row(z_name, z_col, row),
                ];
                rows.extend(details(row));
                push_feasible_row(&mut rows, feas, row);
                rows
            },
            |row| {
                if representatives.is_some() {
                    clicked = view.trial_ids.get(row).copied();
                }
                details(row)
            },
        );
        if let Some(id) = clicked {
            selection.highlight(ui, id);
        }

        // Draws the detail modal.
        if self.detail_modal.is_open() {
            self.detail_modal.show(
                ui,
                view,
                &ctx.meta.param_names,
                obj_names,
                &app_state.artifact_map,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::chart_colors::{COLOR_NON_PARETO, COLOR_PARETO};

    #[test]
    fn displayed_input_ranges_follow_provenance() {
        crate::ui::widgets::scatter_3d::range_input_tests::check(|widgets, ui, app| {
            widgets
                .pareto_3d
                .show(ui, app, &mut Default::default(), None);
            widgets.pareto_3d.range_computations
        });
    }

    #[test]
    fn pareto_3d_chart_default_objectives() {
        let chart = Pareto3dChart::default();
        assert_eq!(chart.x_objective, 0);
        assert_eq!(chart.y_objective, 1);
        assert_eq!(chart.z_objective, 2);
        assert_ne!(chart.camera.rotation, [0.0, 0.0, 0.0, 1.0]);
        assert!(
            chart.show_infeasible,
            "show_infeasible must default to true"
        );
    }

    #[test]
    fn tc_cav_pareto_front_returns_pareto_color() {
        let (color, radius) = determine_point_color_3d(0, 255);
        assert_eq!(color, COLOR_PARETO());
        assert!((radius - 5.0).abs() < f32::EPSILON);
        let (color, _radius) = determine_point_color_3d(1, 255);
        assert_eq!(color, COLOR_NON_PARETO());
        let (color, _) = determine_point_color_3d(0, 60);
        assert_eq!(color.a(), 60);
    }
}
