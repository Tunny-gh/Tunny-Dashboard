use std::sync::Arc;

use crate::state::app_state::AppState;
use crate::state::filter::includes_trial;
use crate::state::messages::SurrogateMultiOptUiResult;
use crate::theme::chart_colors::{
    COLOR_HIGHLIGHT_PT, COLOR_INFEASIBLE, COLOR_NON_PARETO, COLOR_PARETO, COLOR_REPRESENTATIVE,
    COLOR_SURROGATE_FRONT, COLOR_UNSELECTED_POINT,
};
use crate::ui::widgets::common::log_scale::LogAxes;
use crate::ui::widgets::common::plot_legend::AutoLegend;
use crate::ui::widgets::common::plot_nav::{apply_trial_navigation, UnifiedNav};
use crate::ui::widgets::common::plot_rendering::PlotRendering;
use crate::ui::widgets::region_selection::RegionSelection;
use crate::ui::widgets::trial_detail_modal::{
    axis_row, hit_test_nearest, push_feasible_row, resolve_trial_click, TrialDetailModal,
    TrialDetailTarget, HIT_THRESHOLD,
};

use super::comparison::comparison_fronts;

pub(crate) enum Overlay<'a> {
    Analysis(Option<&'a SurrogateMultiOptUiResult>),
    Representatives(&'a [usize]),
}

/// 2D Pareto scatter widget (egui_plot based)
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ParetoScatter2D {
    pub(crate) log_axes: LogAxes,
    pub x_axis: String,
    pub y_axis: String,
    /// Trial detail modal opened by clicking a point.
    #[serde(skip)]
    pub detail_modal: TrialDetailModal,
    /// Whether to overlay the surrogate-predicted front points.
    pub show_surrogate_front: bool,
    #[serde(skip)]
    pub(crate) software_resize_preview: bool,
    /// Cache of column-extracted points (independent of selection/highlight - M-17).
    #[serde(skip)]
    point_cache: Option<PointCache>,
}

/// Cache of points extracted from the objective columns (independent of the selection
/// filter and highlight).
///
/// The old implementation rebuilt the point vectors every frame by iterating over all
/// trials to perform "column lookup + feasibility check + rank lookup + trial_id
/// lookup". Since these are determined solely by the identity of `view.df` and the
/// axes, we extract them once keyed on `(df pointer, x_idx, y_idx)` and apply the
/// selection/highlight classification lightly at draw time (combined with the M-16
/// HashSet).
struct PointCache {
    key: (usize, usize, usize),
    /// Feasible points: `(trial_id, row, [x, y])`. Ranks can arrive after the projection.
    feasible: Vec<(u32, usize, [f64; 2])>,
    /// Coordinates of infeasible points (always drawn gray, at the back).
    infeasible_pts: Vec<(u32, [f64; 2])>,
    unverified_pts: Vec<(u32, [f64; 2])>,
    /// All drawn points for click/brush hit-testing: `(trial_id, row index, [x, y])`.
    displayed_points: Vec<(u32, usize, [f64; 2])>,
}

impl Default for ParetoScatter2D {
    fn default() -> Self {
        Self {
            log_axes: LogAxes::default(),
            x_axis: "obj0".to_string(),
            y_axis: "obj1".to_string(),
            detail_modal: TrialDetailModal::new(),
            show_surrogate_front: true,
            software_resize_preview: false,
            point_cache: None,
        }
    }
}

/// Classification result expanding feasibility split, pareto_rank, and trial_id in row
/// order (shared by 2D/3D Pareto - D-6).
pub(crate) struct ClassifiedRow {
    pub trial_id: u32,
    pub row: usize,
    pub feasible: tdashboard_analysis::dataframe::FeasibilityState,
    /// pareto_rank (only meaningful when feasible; 0 for infeasible).
    pub rank: u32,
}

/// Classifies all trials of the view into (trial_id, row, feasible, pareto_rank) in row
/// order (D-6). Shared by the 2D/3D Pareto scatter plots for feasibility splitting,
/// rank lookup, and trial_id lookup. Drawing (coloring, highlighting, depth sorting) is
/// done on each widget's side.
pub(crate) fn classify_rows(view: &crate::state::types::StudyView) -> Vec<ClassifiedRow> {
    let n = view.row_count();
    let feas = view.feasibility();
    (0..n)
        .map(|i| {
            let trial_id = view.trial_ids.get(i).copied().unwrap_or(i as u32);
            let feasible = feas.state(i);
            let rank = view.pareto_rank.get(i).copied().unwrap_or(0);
            ClassifiedRow {
                trial_id,
                row: i,
                feasible,
                rank,
            }
        })
        .collect()
}

/// Builds a `PointCache` from the objective columns (independent of selection/highlight).
fn build_point_cache(
    view: &crate::state::types::StudyView,
    x_col: Option<&[f64]>,
    y_col: Option<&[f64]>,
    key: (usize, usize, usize),
) -> PointCache {
    let n = view.row_count();
    let coord = |i: usize| {
        let x = x_col.map_or_else(
            || view.df.get_trial_number(i).unwrap_or(i as u32) as f64,
            |col| col[i],
        );
        let y = y_col.and_then(|c| c.get(i)).copied().unwrap_or(0.0);
        [x, y]
    };
    let mut feasible: Vec<(u32, usize, [f64; 2])> = Vec::new();
    let mut infeasible_pts: Vec<(u32, [f64; 2])> = Vec::new();
    let mut unverified_pts = Vec::new();
    let mut displayed_points: Vec<(u32, usize, [f64; 2])> = Vec::with_capacity(n);
    // Feasibility splitting and rank lookup are shared with 3D (D-6).
    for r in classify_rows(view) {
        let pt = coord(r.row);
        displayed_points.push((r.trial_id, r.row, pt));
        if r.feasible == tdashboard_analysis::dataframe::FeasibilityState::Unverified {
            unverified_pts.push((r.trial_id, pt));
            continue;
        }
        if r.feasible == tdashboard_analysis::dataframe::FeasibilityState::Infeasible {
            infeasible_pts.push((r.trial_id, pt));
            continue;
        }
        feasible.push((r.trial_id, r.row, pt));
    }
    PointCache {
        key,
        feasible,
        infeasible_pts,
        unverified_pts,
        displayed_points,
    }
}

/// A pure function that resolves the front point series of `SurrogateMultiOptUiResult`
/// from objective axis names. Returns an empty Vec if either axis name is not present
/// in the result.
pub fn surrogate_front_points(
    result: &SurrogateMultiOptUiResult,
    x_axis: &str,
    y_axis: &str,
) -> Vec<[f64; 2]> {
    let x_idx = result.objective_names.iter().position(|n| n == x_axis);
    let y_idx = result.objective_names.iter().position(|n| n == y_axis);
    match (x_idx, y_idx) {
        (Some(xi), Some(yi)) => result
            .front
            .iter()
            .filter_map(|pt| {
                let x = pt.values.get(xi).copied()?;
                let y = pt.values.get(yi).copied()?;
                Some([x, y])
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn axis_picker(
    ui: &mut egui::Ui,
    label: &str,
    axis: &mut String,
    other: &mut String,
    names: &[String],
    distinct: bool,
) {
    ui.label(label);
    egui::ComboBox::from_id_salt(label)
        .selected_text(axis.as_str())
        .show_ui(ui, |ui| {
            for name in names {
                if ui.selectable_label(axis == name, name).clicked() {
                    if distinct && name == other {
                        std::mem::swap(axis, other);
                    } else {
                        axis.clone_from(name);
                    }
                }
            }
        });
}

impl ParetoScatter2D {
    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        app_state: &AppState,
        selection: &mut crate::state::filter::TrialSelection,
        overlay: Overlay<'_>,
        region: &mut RegionSelection,
    ) {
        let Some(ctx) = &app_state.current_study else {
            ui.centered_and_justified(|ui| {
                ui.label("Select a study");
            });
            return;
        };

        let obj_names = &ctx.meta.objective_names;
        let single = obj_names.len() == 1;
        let (surrogate_front, representatives) = match overlay {
            Overlay::Analysis(front) => (front, None),
            Overlay::Representatives(rows) => (None, Some(rows)),
        };
        let selected = selection.selected.clone();
        let highlighted = selection.highlighted_trial;

        // The default axis names ("obj0"/"obj1") won't match the loaded objective
        // function names, so if the current selection isn't among the objective
        // function names, snap it to the actual name (same behavior as the MCDM scatter).
        if !obj_names.iter().any(|n| n == &self.x_axis) {
            if let Some(first) = obj_names.first() {
                self.x_axis = first.clone();
            }
        }
        if !obj_names.contains(&self.y_axis)
            || (representatives.is_some() && self.y_axis == self.x_axis)
        {
            if let Some(name) = obj_names
                .iter()
                .find(|name| **name != self.x_axis)
                .or_else(|| obj_names.first())
            {
                self.y_axis = name.clone();
            }
        }

        let view = &ctx.view;
        let column_index = |name: &String| obj_names.iter().position(|n| n == name);
        let mut inline_axes = None;
        let mut comparison = ui
            .horizontal_wrapped(|ui| {
                if single {
                    return None;
                }
                axis_picker(
                    ui,
                    "X Axis:",
                    &mut self.x_axis,
                    &mut self.y_axis,
                    obj_names,
                    representatives.is_some(),
                );
                axis_picker(
                    ui,
                    "Y Axis:",
                    &mut self.y_axis,
                    &mut self.x_axis,
                    obj_names,
                    representatives.is_some(),
                );
                if representatives.is_some() {
                    let column = |name| {
                        column_index(name)
                            .and_then(|i| view.df.objective_column_at(i))
                            .unwrap_or_default()
                    };
                    let points = column(&self.x_axis)
                        .iter()
                        .zip(column(&self.y_axis))
                        .map(|(&x, &y)| [x, y]);
                    inline_axes = Some(self.log_axes.controls_inline(ui, points));
                    return None;
                }
                let comparison =
                    comparison_fronts(ui, app_state, ctx, [&self.x_axis, &self.y_axis]);
                if comparison.is_none() && surrogate_front.is_some() {
                    ui.checkbox(&mut self.show_surrogate_front, "Surrogate front");
                }
                comparison
            })
            .inner;

        let front_only = representatives.is_none() && selection.pareto_only();
        let visible = |id| !front_only || includes_trial(selected.as_deref(), id);
        if let Some(series) = &mut comparison {
            series
                .base
                .points
                .retain(|&(row, _)| visible(view.trial_ids[row]));
        }
        let x_idx = column_index(&self.x_axis).unwrap_or(0);
        let y_idx = column_index(&self.y_axis).unwrap_or(1);
        let x_col = if single {
            None
        } else {
            view.df.objective_column_at(x_idx)
        };
        let y_col = view.df.objective_column_at(y_idx);
        let feas = view.feasibility();
        let show_ranks = !single && (representatives.is_none() || view.front.is_some());

        // Column extraction and feasibility determination are decided solely by the
        // identity of df and the axes, so we cache them to avoid rebuilding every frame
        // (M-17). Classification by selection/highlight is applied lightly below.
        let comparison_points;
        let (cache, displayed_points) = if let Some(comparison) = &comparison {
            comparison_points = comparison
                .base
                .points
                .iter()
                .filter_map(|&(row, pt)| Some((*view.trial_ids.get(row)?, row, pt)))
                .collect::<Vec<_>>();
            (None, comparison_points.as_slice())
        } else {
            let cache_key = (Arc::as_ptr(&view.df) as usize, x_idx, y_idx);
            if self.point_cache.as_ref().map(|c| c.key) != Some(cache_key) {
                self.point_cache = Some(build_point_cache(view, x_col, y_col, cache_key));
            }
            let cache = self.point_cache.as_ref().expect("point cache built above");
            let points = if front_only {
                comparison_points = cache
                    .displayed_points
                    .iter()
                    .copied()
                    .filter(|p| visible(p.0))
                    .collect();
                comparison_points.as_slice()
            } else {
                cache.displayed_points.as_slice()
            };
            (Some(cache), points)
        };

        // Classify into Pareto front (rank==0) and non-Pareto.
        // When the selection filter is active, unselected points are grouped in gray
        // regardless of Pareto/non-Pareto (keeping hue would be confusing with selected
        // points). The selected set is built as a HashSet only once, avoiding a linear
        // scan per point (M-16).
        let mut pareto_pts: Vec<[f64; 2]> = Vec::new();
        let mut non_pareto_pts: Vec<[f64; 2]> = Vec::new();
        let mut unselected_pts: Vec<[f64; 2]> = Vec::new();
        let mut highlight_pt: Option<[f64; 2]> = None;
        let mut unverified = Vec::new();
        let mut infeasible = Vec::new();
        if let Some(cache) = cache {
            for (source, dest) in [
                (&cache.unverified_pts, &mut unverified),
                (&cache.infeasible_pts, &mut infeasible),
            ] {
                for &(trial_id, point) in source {
                    if !visible(trial_id) {
                        continue;
                    }
                    if includes_trial(selected.as_deref(), trial_id) {
                        dest.push(point);
                    } else {
                        unselected_pts.push(point);
                    }
                }
            }
            for &(trial_id, row, pt) in &cache.feasible {
                if !visible(trial_id) {
                    continue;
                }
                if highlighted == Some(trial_id) {
                    highlight_pt = Some(pt);
                } else if !includes_trial(selected.as_deref(), trial_id) {
                    unselected_pts.push(pt);
                } else if show_ranks && view.pareto_rank.get(row) == Some(&0) {
                    pareto_pts.push(pt);
                } else {
                    non_pareto_pts.push(pt);
                }
            }
        } else {
            highlight_pt = displayed_points
                .iter()
                .find(|(trial_id, _, _)| highlighted == Some(*trial_id))
                .map(|&(_, _, point)| point);
        }

        // Precompute the surrogate front points (to avoid a borrow conflict inside the closure).
        let mut surrogate_pts: Vec<[f64; 2]> =
            if !front_only && comparison.is_none() && self.show_surrogate_front {
                surrogate_front
                    .map(|r| surrogate_front_points(r, &self.x_axis, &self.y_axis))
                    .unwrap_or_default()
            } else {
                Vec::new()
            };

        let axes = inline_axes.unwrap_or_else(|| {
            self.log_axes.controls(
                ui,
                displayed_points
                    .iter()
                    .map(|p| p.2)
                    .chain(
                        comparison
                            .iter()
                            .flat_map(|c| c.others.iter())
                            .flat_map(|s| s.points.iter().map(|p| p.1)),
                    )
                    .chain(surrogate_pts.iter().copied()),
            )
        });
        let displayed_points = axes.candidates(displayed_points);
        for points in [
            &mut unverified,
            &mut infeasible,
            &mut unselected_pts,
            &mut non_pareto_pts,
            &mut pareto_pts,
            &mut surrogate_pts,
        ] {
            for point in points {
                *point = axes.point(*point);
            }
        }
        let highlight_pt = highlight_pt.map(|point| axes.point(point));
        let mut additions = Vec::new();
        let mut pins = Vec::new();
        if let Some(rows) = representatives {
            additions.extend(
                rows.iter()
                    .filter_map(|&row| displayed_points.get(row).map(|p| p.2)),
            );
            pins.extend(
                displayed_points
                    .iter()
                    .filter(|p| app_state.pinned_trials.contains(&p.0))
                    .map(|p| p.2),
            );
        }
        let role = |id, row| {
            let rows = representatives?;
            if app_state.pinned_trials.contains(&id) {
                Some("Pinned")
            } else if rows.contains(&row) {
                Some("New representatives")
            } else {
                None
            }
        };
        let mut clicked_detail = None;
        let mut hovered_detail = None;
        let plot_name = "pareto_2d_plot";
        let plot_response = egui_plot::Plot::new(plot_name)
            .trial_nav(ui, axes)
            .x_axis_label(if single { "Trial Number" } else { &self.x_axis })
            .y_axis_label(&self.y_axis)
            .show_with_auto_legend(ui, |plot_ui| {
                apply_trial_navigation(plot_ui, axes);
                let resp = plot_ui.response();
                clicked_detail = resolve_trial_click(plot_ui, &displayed_points);
                if !resp.dragged() {
                    hovered_detail = resp.hover_pos().and_then(|pos| {
                        hit_test_nearest(plot_ui, &displayed_points, pos, HIT_THRESHOLD)
                    });
                }

                {
                    if !unverified.is_empty() {
                        plot_ui.points_with_preview(
                            self.software_resize_preview,
                            egui_plot::Points::new("Feasibility unverified", unverified)
                                .color(crate::theme::chart_colors::COLOR_UNVERIFIED())
                                .radius(3.0),
                        );
                    }
                    if !infeasible.is_empty() {
                        plot_ui.points_with_preview(
                            self.software_resize_preview,
                            egui_plot::Points::new("Infeasible", infeasible)
                                .color(COLOR_INFEASIBLE())
                                .radius(2.5),
                        );
                    }
                }
                // Outside the selection filter (gray, background, Pareto/non-Pareto combined)
                if !unselected_pts.is_empty() {
                    plot_ui.points_with_preview(
                        self.software_resize_preview,
                        egui_plot::Points::new("Others (unselected)", unselected_pts)
                            .color(COLOR_UNSELECTED_POINT())
                            .radius(2.5),
                    );
                }
                // Non-Pareto (blue points)
                if !non_pareto_pts.is_empty() {
                    plot_ui.points_with_preview(
                        self.software_resize_preview,
                        egui_plot::Points::new(
                            if show_ranks { "Others" } else { "Feasible" },
                            non_pareto_pts,
                        )
                        .color(COLOR_NON_PARETO())
                        .radius(2.5),
                    );
                }
                if !pareto_pts.is_empty() {
                    plot_ui.points(
                        egui_plot::Points::new("Pareto Front", pareto_pts)
                            .color(COLOR_PARETO())
                            .radius(4.0),
                    );
                }
                if let Some(comparison) = &comparison {
                    for series in comparison
                        .series()
                        .filter(|series| !series.points.is_empty())
                    {
                        let points = series
                            .points
                            .iter()
                            .map(|&(_, pt)| axes.point(pt))
                            .collect::<Vec<_>>();
                        plot_ui.points(
                            egui_plot::Points::new(series.name, points)
                                .color(series.color)
                                .radius(4.0),
                        );
                    }
                }
                // Surrogate predicted front (gold diamonds)
                if !surrogate_pts.is_empty() {
                    plot_ui.points(
                        egui_plot::Points::new("Surrogate Pareto Front", surrogate_pts)
                            .shape(egui_plot::MarkerShape::Diamond)
                            .radius(4.5)
                            .color(COLOR_SURROGATE_FRONT()),
                    );
                }
                if !additions.is_empty() {
                    plot_ui.points(
                        egui_plot::Points::new("New representatives", additions)
                            .shape(egui_plot::MarkerShape::Diamond)
                            .color(COLOR_REPRESENTATIVE())
                            .radius(7.0),
                    );
                }
                if !pins.is_empty() {
                    plot_ui.points(
                        egui_plot::Points::new("Pinned", pins)
                            .shape(egui_plot::MarkerShape::Square)
                            .color(COLOR_SURROGATE_FRONT())
                            .radius(7.5)
                            .filled(false),
                    );
                }
                // Highlighted point
                if let Some(pt) = highlight_pt {
                    plot_ui.points(
                        egui_plot::Points::new("Highlighted", vec![pt])
                            .color(COLOR_HIGHLIGHT_PT())
                            .radius(if representatives.is_some() { 10.0 } else { 8.0 })
                            .filled(representatives.is_none()),
                    );
                }
            });

        region.interact_visible(
            ui,
            &plot_response,
            Some(plot_name),
            displayed_points.iter().copied(),
            |trial, row, hidden| {
                use tdashboard_analysis::dataframe::FeasibilityState;
                let visible = |name| !hidden.hidden_items.contains(&egui::Id::new(name));
                if let Some(comparison) = &comparison {
                    return visible(comparison.base.name)
                        || (highlighted == Some(trial) && visible("Highlighted"));
                }
                if role(trial, row).is_some_and(visible) {
                    return true;
                }
                let state = feas.state(row);
                let name = if state == FeasibilityState::Feasible && highlighted == Some(trial) {
                    "Highlighted"
                } else if !includes_trial(selected.as_deref(), trial) {
                    "Others (unselected)"
                } else {
                    match state {
                        FeasibilityState::Infeasible => "Infeasible",
                        FeasibilityState::Unverified => "Feasibility unverified",
                        FeasibilityState::Feasible
                            if show_ranks && view.pareto_rank.get(row) == Some(&0) =>
                        {
                            "Pareto Front"
                        }
                        FeasibilityState::Feasible if !show_ranks => "Feasible",
                        FeasibilityState::Feasible => "Others",
                    }
                };
                visible(name)
            },
        );

        let context = |id, row: usize| {
            let mut info = Vec::new();
            if let Some(name) = role(id, row) {
                info.push(("Selection".to_owned(), name.to_owned()));
            }
            if let Some(rank) = view
                .pareto_rank
                .get(row)
                .filter(|_| show_ranks && feas.is_feasible(row))
            {
                info.push(("Pareto Rank".to_owned(), rank.to_string()));
            }
            info
        };
        if let Some((id, row)) = hovered_detail {
            let trial_number = view.df.get_trial_number(row).unwrap_or(row as u32);
            let mut rows = context(id, row);
            if !single {
                rows.push(axis_row(&self.x_axis, x_col, row));
            }
            rows.push(axis_row(&self.y_axis, y_col, row));
            push_feasible_row(&mut rows, feas, row);
            crate::ui::widgets::trial_detail_modal::show_hover_tooltip(
                ui,
                "pareto2d_hover_tooltip",
                trial_number,
                &rows,
            );
        }

        if let Some((trial_id, row)) = clicked_detail {
            if representatives.is_some() {
                selection.highlight(ui, trial_id);
            }
            self.detail_modal.open(TrialDetailTarget {
                trial_id,
                row_index: row,
                context: context(trial_id, row),
            });
        }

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

    #[test]
    fn pareto_scatter_2d_default() {
        let widget = ParetoScatter2D::default();
        assert_eq!(widget.x_axis, "obj0");
        assert_eq!(widget.y_axis, "obj1");
        assert!(widget.show_surrogate_front);
    }

    // ── unit tests for surrogate_front_points ───────────────────────

    fn make_ui_result() -> crate::state::messages::SurrogateMultiOptUiResult {
        use tdashboard_analysis::surrogate_opt::ParetoFrontPoint;
        crate::state::messages::SurrogateMultiOptUiResult {
            param_names: vec!["x".to_string()],
            objective_names: vec!["f0".to_string(), "f1".to_string()],
            front: vec![
                ParetoFrontPoint {
                    params: vec![0.1],
                    values: vec![1.0, 4.0],
                },
                ParetoFrontPoint {
                    params: vec![0.2],
                    values: vec![2.0, 3.0],
                },
            ],
            r_squared: vec![0.9, 0.85],
        }
    }

    #[test]
    fn surrogate_front_points_normal_order() {
        let result = make_ui_result();
        let pts = surrogate_front_points(&result, "f0", "f1");
        assert_eq!(pts.len(), 2);
        assert_eq!(pts[0], [1.0, 4.0]);
        assert_eq!(pts[1], [2.0, 3.0]);
        let pts = surrogate_front_points(&result, "f1", "f0");
        assert_eq!(pts.len(), 2);
        assert_eq!(pts[0], [4.0, 1.0]);
        assert_eq!(pts[1], [3.0, 2.0]);
        // Nonexistent axis name → empty
        let pts = surrogate_front_points(&result, "f0", "unknown");
        assert!(pts.is_empty());
    }
}
