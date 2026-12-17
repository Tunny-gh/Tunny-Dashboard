use std::collections::HashMap;

use super::pdp_chart::{classify_observed, ObservedKind};
use crate::io::artifacts::ArtifactEntry;
use crate::state::filter::{includes_trial, TrialFilter};
use crate::state::types::{Direction, StudyContext, StudyView};
use crate::theme::chart_colors::COLOR_UNSELECTED_POINT;
use crate::ui::widgets::common::log_scale::LogAxes;
use crate::ui::widgets::common::plot_legend::AutoLegend;
use crate::ui::widgets::common::plot_nav::{apply_trial_navigation, UnifiedNav};
use crate::ui::widgets::common::range_math::value_range;
use crate::ui::widgets::region_selection::RegionSelection;
use crate::ui::widgets::trial_detail_modal::{
    axis_row, push_feasible_row, resolve_click_hover, show_hover_tooltip, TrialDetailModal,
    TrialDetailTarget,
};

/// Observed parameter vs. objective values, highlighting the feasible best or Pareto front.
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SliceChart {
    pub(crate) log_axes: LogAxes,
    pub selected_param_idx: usize,
    pub selected_obj_idx: usize,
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
        filter: TrialFilter<'_>,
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
        });

        let param_name = &param_names[self.selected_param_idx];
        let obj_idx = self.selected_obj_idx;

        let is_single = directions.len() == 1;
        let minimize = is_single && matches!(directions.first(), Some(Direction::Minimize));
        let candidates = compute_hit_candidates(view, param_name, obj_names, obj_idx);
        let axes = self.log_axes.controls(ui, candidates.iter().map(|p| p.2));
        let mut hit_candidates = Vec::with_capacity(candidates.len());
        let points = plot_points(view, candidates, is_single, minimize, filter);
        let feas = view.feasibility();
        let (highlight_label, normal_label) = match (is_single, feas.has_constraints()) {
            (true, true) => ("Best (feasible)", "Feasible"),
            (false, true) => ("Pareto (feasible)", "Non-Pareto (feasible)"),
            (true, false) => ("Best", "Trials"),
            (false, false) => ("Pareto", "Non-Pareto"),
        };

        let plot_name = "slice_chart_plot";
        let plot = egui_plot::Plot::new(plot_name)
            .trial_nav(ui, axes)
            .x_axis_label(param_name)
            .y_axis_label(&obj_names[obj_idx]);

        let memory =
            egui_plot::PlotMemory::load(ui.ctx(), ui.make_persistent_id(egui::Id::new(plot_name)));
        let response = plot.show_with_auto_legend(ui, |plot_ui| {
            apply_trial_navigation(plot_ui, axes);
            for (name, color, radius, group) in [
                (
                    "Unselected Trials",
                    COLOR_UNSELECTED_POINT(),
                    1.5,
                    points.dimmed,
                ),
                (
                    ObservedKind::Unverified.label(),
                    ObservedKind::Unverified.color(),
                    2.0,
                    points.unverified,
                ),
                (
                    ObservedKind::Infeasible.label(),
                    ObservedKind::Infeasible.color(),
                    2.0,
                    points.infeasible,
                ),
                (
                    normal_label,
                    ObservedKind::NonPareto.color(),
                    1.5,
                    points.normal,
                ),
                (
                    highlight_label,
                    ObservedKind::Pareto.color(),
                    3.0,
                    points.highlighted,
                ),
            ] {
                if group.is_empty() {
                    continue;
                }
                let visible = !memory
                    .as_ref()
                    .is_some_and(|m| m.hidden_items.contains(&egui::Id::new(name)));
                let pts: egui_plot::PlotPoints = group
                    .into_iter()
                    .map(|(id, row, raw)| {
                        let point = axes.point(raw);
                        if visible {
                            hit_candidates.push((id, row, point));
                        }
                        point
                    })
                    .collect();
                plot_ui.points(
                    egui_plot::Points::new(name, pts)
                        .color(color)
                        .radius(radius),
                );
            }
            // Hit-test the topmost series first when trials coincide.
            hit_candidates.reverse();
            resolve_click_hover(plot_ui, &hit_candidates)
        });
        let (clicked_detail, hovered_detail) = response.inner;
        region.interact(ui, &response, hit_candidates);

        // If there's a hovered point, show a summary tooltip at the pointer position.
        if let Some((_, row)) = hovered_detail {
            let trial_number = view.df.get_trial_number(row).unwrap_or(row as u32);
            let obj_label = &obj_names[obj_idx];
            let mut rows = vec![
                axis_row(param_name, view.numeric_column(param_name), row),
                axis_row(obj_label, view.numeric_column(obj_label), row),
            ];
            rows.extend(rank_context(view, row));
            push_feasible_row(&mut rows, feas, row);
            show_hover_tooltip(ui, "slice_hover_tooltip", trial_number, &rows);
        }

        if let Some((trial_id, row)) = clicked_detail {
            self.detail_modal.open(TrialDetailTarget {
                trial_id,
                row_index: row,
                context: rank_context(view, row),
            });
        }

        self.detail_modal
            .show(ui, view, param_names, obj_names, artifact_map);
    }
}

fn rank_context(view: &StudyView, row: usize) -> Vec<(String, String)> {
    if !view.feasibility().is_feasible(row) {
        return Vec::new();
    }
    let rank = view.pareto_rank.get(row).copied().unwrap_or(0);
    vec![("Pareto Rank".to_string(), rank.to_string())]
}

type Candidate = (u32, usize, [f64; 2]);

fn compute_hit_candidates(
    view: &StudyView,
    param_name: &str,
    obj_names: &[String],
    obj_idx: usize,
) -> Vec<Candidate> {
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
            Some((trial_id, i, [x, y]))
        })
        .collect()
}

#[derive(Default)]
struct SlicePoints {
    highlighted: Vec<Candidate>,
    normal: Vec<Candidate>,
    infeasible: Vec<Candidate>,
    unverified: Vec<Candidate>,
    dimmed: Vec<Candidate>,
}

fn plot_points(
    view: &StudyView,
    candidates: Vec<Candidate>,
    single_objective: bool,
    minimize: bool,
    filter: TrialFilter<'_>,
) -> SlicePoints {
    let feas = view.feasibility();
    let best = if single_objective {
        value_range(
            candidates
                .iter()
                .filter(|(_, row, _)| feas.is_feasible(*row))
                .map(|(_, _, [_, y])| *y),
        )
        .map(|(min, max)| if minimize { min } else { max })
    } else {
        None
    };
    let mut points = SlicePoints::default();
    for candidate @ (trial, row, [_, y]) in candidates {
        if !includes_trial(filter, trial) {
            points.dimmed.push(candidate);
            continue;
        }
        let rank = if single_objective {
            u32::from(Some(y) != best)
        } else {
            view.pareto_rank.get(row).copied().unwrap_or(0)
        };
        match classify_observed(feas.state(row), rank) {
            ObservedKind::Pareto => points.highlighted.push(candidate),
            ObservedKind::NonPareto => points.normal.push(candidate),
            ObservedKind::Infeasible => points.infeasible.push(candidate),
            ObservedKind::Unverified => points.unverified.push(candidate),
        }
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Arc;
    use tdashboard_analysis::dataframe::{DataFrame, TrialRow as CoreRow};

    fn make_view(param_vals: &[f64], obj_vals: &[f64], pareto_ranks: Vec<u32>) -> StudyView {
        make_constrained_view(param_vals, obj_vals, pareto_ranks, &[])
    }

    fn make_constrained_view(
        param_vals: &[f64],
        obj_vals: &[f64],
        pareto_ranks: Vec<u32>,
        constraints: &[f64],
    ) -> StudyView {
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
                constraint_values: constraints.get(i).copied().into_iter().collect(),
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

    fn compute_plot_points(
        view: &StudyView,
        param: &str,
        objectives: &[String],
        index: usize,
        single: bool,
        minimize: bool,
    ) -> (Vec<[f64; 2]>, Vec<[f64; 2]>) {
        let candidates = compute_hit_candidates(view, param, objectives, index);
        let points = plot_points(view, candidates, single, minimize, None);
        let coords = |group: Vec<Candidate>| group.into_iter().map(|p| p.2).collect();
        (coords(points.highlighted), coords(points.normal))
    }

    #[test]
    fn only_feasible_values_compete_for_best_or_pareto() {
        let view = make_constrained_view(
            &[1., 2., 3., 4.],
            &[1., 2., 3., 4.],
            vec![0, 1, 0, 0],
            &[1., 0., -1., f64::NAN],
        );
        let candidates = compute_hit_candidates(&view, "x", &["obj0".into()], 0);
        for (single, minimize, expected) in [(true, true, 1), (true, false, 2), (false, false, 2)] {
            let points = plot_points(&view, candidates.clone(), single, minimize, None);
            assert_eq!(points.highlighted, [candidates[expected]]);
            assert_eq!(points.infeasible, [candidates[0]]);
            assert_eq!(points.unverified, [candidates[3]]);
        }
        assert!(rank_context(&view, 0).is_empty());
        assert!(rank_context(&view, 3).is_empty());
        let selected = [0, 2].into_iter().collect();
        let points = plot_points(&view, candidates.clone(), true, true, Some(&selected));
        assert_eq!(points.dimmed, [candidates[1], candidates[3]]);
        assert_eq!(points.normal, [candidates[2]]);
        assert!(points.highlighted.is_empty());
    }

    #[test]
    fn no_feasible_trials_show_only_constraint_series_in_the_legend() {
        let study = StudyContext {
            meta: crate::state::types::StudyMeta {
                study_id: 1,
                name: "slice".into(),
                directions: vec![Direction::Minimize],
                completed_trials: 2,
                param_names: vec!["x".into()],
                objective_names: vec!["obj0".into()],
                param_bounds: Default::default(),
            },
            view: make_constrained_view(&[1., 2.], &[1., 2.], vec![0, 0], &[1., f64::NAN]),
            pareto_indices: vec![],
        };
        let ctx = egui::Context::default();
        let mut chart = SliceChart::default();
        let output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(900., 600.),
                )),
                ..Default::default()
            },
            |ui| {
                chart.show(
                    ui,
                    &study,
                    &HashMap::new(),
                    None,
                    &mut RegionSelection::default(),
                )
            },
        );
        let labels: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text) => Some(text.galley.text()),
                _ => None,
            })
            .collect();
        assert!(labels.contains(&"Infeasible"));
        assert!(labels.contains(&"Feasibility unverified"));
        assert!(!labels.iter().any(|label| label.starts_with("Best")));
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
