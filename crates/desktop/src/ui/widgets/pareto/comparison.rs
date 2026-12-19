use crate::state::app_state::AppState;
use crate::state::types::StudyContext;
use crate::theme::chart_colors::COLOR_CONVERGENCE_LINE;
use crate::theme::color_compute::{comparison_color, rgba_to_color32};

pub(super) struct FrontSeries<'a, const N: usize> {
    pub name: &'a str,
    pub color: egui::Color32,
    pub points: Vec<(usize, [f64; N])>,
}

impl<'a, const N: usize> FrontSeries<'a, N> {
    fn new(study: &'a StudyContext, color: egui::Color32, axes: [&str; N]) -> Self {
        let columns = axes.map(|name| study.view.numeric_column(name).unwrap_or_default());
        let points = study
            .pareto_indices()
            .iter()
            .filter_map(|&row| {
                let row = row as usize;
                let point = columns.map(|column| column.get(row).copied().unwrap_or(f64::NAN));
                point.iter().all(|v| v.is_finite()).then_some((row, point))
            })
            .collect();
        Self {
            name: &study.meta.name,
            color,
            points,
        }
    }
}

pub(super) struct ParetoComparison<'a, const N: usize> {
    pub base: FrontSeries<'a, N>,
    pub others: Vec<FrontSeries<'a, N>>,
}

impl<'a, const N: usize> ParetoComparison<'a, N> {
    pub fn series(&self) -> impl Iterator<Item = &FrontSeries<'a, N>> {
        std::iter::once(&self.base).chain(&self.others)
    }
}

pub(super) fn comparison_fronts<'a, const N: usize>(
    ui: &mut egui::Ui,
    state: &'a AppState,
    base: &'a StudyContext,
    axes: [&str; N],
) -> Option<ParetoComparison<'a, N>> {
    let mut incompatible = Vec::new();
    let mut others = Vec::new();
    for (index, study) in state.comparison_studies.iter().enumerate() {
        if study.meta.study_id == base.meta.study_id {
            continue;
        }
        if !base.meta.has_same_objectives(&study.meta) {
            incompatible.push(study.meta.name.as_str());
            continue;
        }
        let color = comparison_color(&state.comparison_colors, index);
        others.push(FrontSeries::new(study, rgba_to_color32(color), axes));
    }
    if !incompatible.is_empty() {
        ui.label(format!(
            "Different objectives or directions: {}",
            incompatible.join(", ")
        ));
    }
    if others.is_empty() {
        return None;
    }
    let comparison = ParetoComparison {
        base: FrontSeries::new(base, COLOR_CONVERGENCE_LINE(), axes),
        others,
    };
    let empty: Vec<_> = comparison
        .series()
        .filter(|series| series.points.is_empty())
        .map(|series| series.name)
        .collect();
    if !empty.is_empty() {
        ui.label(format!("No plottable Pareto front: {}", empty.join(", ")));
    }
    Some(comparison)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::types::{Direction, StudyMeta, TrialRow};
    use crate::theme::color_compute::comparison_color_at;
    use crate::ui::widget_states::WidgetStates;
    use egui::epaint::Shape;

    fn study(id: u32, name: &str, objectives: [&str; 3], values: [f64; 3]) -> StudyContext {
        let mut study = StudyContext::from_rows_for_test(
            StudyMeta {
                study_id: id,
                name: name.into(),
                directions: vec![Direction::Minimize; 3],
                completed_trials: 2,
                param_names: vec![],
                objective_names: objectives.map(str::to_owned).to_vec(),
                param_bounds: Default::default(),
            },
            vec![
                TrialRow {
                    objectives: values.to_vec(),
                    ..Default::default()
                },
                TrialRow {
                    trial_id: 1,
                    objectives: vec![1000.0; 3],
                    pareto_rank: 1,
                    ..Default::default()
                },
            ],
        );
        study.pareto_indices =
            tdashboard_analysis::pareto::compute_pareto_ranks(&study.view.df, &[true; 3])
                .pareto_indices;
        study
    }

    fn collect(shape: &Shape, text: &mut Vec<String>, colors: &mut Vec<egui::Color32>) {
        match shape {
            Shape::Text(label) => text.push(label.galley.text().into()),
            Shape::Circle(circle) => colors.push(circle.fill),
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, text, colors)),
            _ => {}
        }
    }

    #[test]
    fn pareto_2d_draws_selected_objectives_on_both_axes() {
        use crate::state::layout_state::{ChartId, PanelItem};
        use crate::ui::canvas::chart_cell::render_panel_item_body;

        let mut state = AppState {
            current_study: Some(study(
                1,
                "Baseline",
                ["Cost", "Weight", "Time"],
                [1.0, 2.0, 3.0],
            )),
            ..AppState::default()
        };
        let mut widgets = WidgetStates::default();
        let ctx = egui::Context::default();
        let (tx, _rx) = std::sync::mpsc::sync_channel(1);
        let item = PanelItem::Chart(ChartId::ParetoScatter2D);
        for [x, y] in [["Cost", "Weight"], ["Time", "Cost"]] {
            widgets.pareto_2d.x_axis = x.into();
            widgets.pareto_2d.y_axis = y.into();
            let output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(640.0, 480.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    render_panel_item_body(
                        ui,
                        &mut state,
                        &mut widgets,
                        &item,
                        1,
                        &mut Default::default(),
                        &tx,
                    );
                },
            );
            for (name, angle) in [(x, 0.0), (y, -std::f32::consts::FRAC_PI_2)] {
                assert!(
                    output.shapes.iter().any(|clipped| {
                        let Shape::Text(text) = &clipped.shape else {
                            return false;
                        };
                        text.galley.text() == name
                            && text.angle == angle
                            && (angle != 0.0 || text.pos.y > 240.0)
                            && clipped.clip_rect.contains_rect(text.visual_bounding_rect())
                    }),
                    "Missing visible axis title {name}"
                );
            }
        }
    }

    #[test]
    fn both_charts_draw_only_compatible_study_fronts() {
        let base = study(1, "Baseline", ["x", "y", "z"], [1.0, 2.0, 3.0]);
        let other = study(2, "Alternative", ["z", "x", "y"], [30.0, 10.0, 20.0]);
        let mut incompatible = study(3, "Different goal", ["x", "y", "z"], [5.0; 3]);
        incompatible.meta.directions[2] = Direction::Maximize;
        let assigned_color = [17, 33, 207, 255];
        let mut state = AppState {
            current_study: Some(base.clone()),
            comparison_studies: vec![base, other, incompatible],
            comparison_colors: vec![comparison_color_at(0), assigned_color],
            ..AppState::default()
        };
        let mut widgets = WidgetStates::default();
        for three_d in [false, true] {
            if three_d {
                state.comparison_colors.truncate(1);
            }
            let ctx = egui::Context::default();
            let mut text = Vec::new();
            let mut colors = Vec::new();
            for _ in 0..2 {
                let output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1000.0, 800.0),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        if three_d {
                            widgets
                                .pareto_3d
                                .show(ui, &state, &mut Default::default(), None);
                        } else {
                            widgets.pareto_2d.show(
                                ui,
                                &state,
                                &mut Default::default(),
                                crate::ui::widgets::pareto_2d::Overlay::Analysis(None),
                                &mut Default::default(),
                            );
                        }
                    },
                );
                text.clear();
                colors.clear();
                for shape in output.shapes {
                    collect(&shape.shape, &mut text, &mut colors);
                }
            }
            assert!(text.iter().any(|text| text == "Baseline"));
            assert!(text.iter().any(|text| text == "Alternative"));
            assert!(text.iter().any(|text| text.contains("Different goal")));
            let alternative_color = rgba_to_color32(if three_d {
                comparison_color_at(1)
            } else {
                assigned_color
            });
            assert!(colors.contains(&COLOR_CONVERGENCE_LINE()));
            assert!(colors.contains(&alternative_color));
            assert!(!colors.contains(&rgba_to_color32(comparison_color_at(2))));
            assert!(!colors.contains(&crate::theme::chart_colors::COLOR_NON_PARETO()));
            if three_d {
                for label in ["x (10.000)", "y (20.000)", "z (30.000)"] {
                    assert!(text.iter().any(|text| text == label), "{text:?}");
                }
            }
        }
    }
}
