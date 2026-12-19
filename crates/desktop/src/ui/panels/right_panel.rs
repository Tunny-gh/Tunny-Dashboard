use crate::state::app_state::AppState;
use crate::state::layout_state::{ChartId, DragPayload, PanelItem};
use crate::ui::chart::availability::unavailable_reason;
use crate::ui::widget_outline::{fading_outline, WIDGET_CORNER_RADIUS};

/// Icon tile width (also the caption's wrap width).
/// Reserves enough width for the caption to wrap across multiple lines so long widget
/// names aren't cut off mid-word.
const TILE_W: f32 = 78.0;
/// The icon tile's base height (assumes icon + a 2-line caption).
/// Truncated to 2 lines' worth to keep margins tight. Grows for names of 3+ lines.
const TILE_H: f32 = 50.0;
/// The SVG icon's rendering size.
const ICON_SIZE: f32 = 24.0;

/// Returns the SVG icon corresponding to each PanelItem.
/// Icons are authored as solid white and are multiply-tinted per group's pastel color at draw time.
fn item_icon(item: &PanelItem) -> egui::ImageSource<'static> {
    match item {
        PanelItem::TrialTable => {
            egui::include_image!("../../../assets/widget_icons/trial_table.svg")
        }
        PanelItem::Chart(id) => chart_icon(id),
    }
}

fn chart_icon(id: &ChartId) -> egui::ImageSource<'static> {
    match id {
        ChartId::OptimizationHistory => {
            egui::include_image!("../../../assets/widget_icons/optimization_history.svg")
        }
        ChartId::ConstraintHistory => {
            egui::include_image!("../../../assets/widget_icons/constraint_history.svg")
        }
        ChartId::BrokenConstraints => {
            egui::include_image!("../../../assets/widget_icons/broken_constraints.svg")
        }
        ChartId::ConvergenceIndicators => {
            egui::include_image!("../../../assets/widget_icons/convergence_indicators.svg")
        }
        ChartId::ParetoScatter2D => {
            egui::include_image!("../../../assets/widget_icons/pareto_scatter_2d.svg")
        }
        ChartId::ParetoScatter3D => {
            egui::include_image!("../../../assets/widget_icons/pareto_scatter_3d.svg")
        }
        ChartId::ParallelCoordinates => {
            egui::include_image!("../../../assets/widget_icons/parallel_coordinates.svg")
        }
        ChartId::ImportanceChart => {
            egui::include_image!("../../../assets/widget_icons/importance_chart.svg")
        }
        ChartId::SensitivityHeatmap => {
            egui::include_image!("../../../assets/widget_icons/sensitivity_heatmap.svg")
        }
        ChartId::ScatterMatrix => {
            egui::include_image!("../../../assets/widget_icons/scatter_matrix.svg")
        }
        ChartId::SliceChart => {
            egui::include_image!("../../../assets/widget_icons/slice_chart.svg")
        }
        ChartId::ObservedContour => {
            egui::include_image!("../../../assets/widget_icons/observed_contour.svg")
        }
        ChartId::PdpChart => egui::include_image!("../../../assets/widget_icons/pdp_chart.svg"),
        ChartId::PdpChart2D => {
            egui::include_image!("../../../assets/widget_icons/pdp_chart_2d.svg")
        }
        ChartId::SurrogateOpt => {
            egui::include_image!("../../../assets/widget_icons/surrogate_opt.svg")
        }
        ChartId::Robustness => {
            egui::include_image!("../../../assets/widget_icons/robustness.svg")
        }
        ChartId::ClusterScatter => {
            egui::include_image!("../../../assets/widget_icons/cluster_scatter.svg")
        }
        ChartId::ClusterScatter3D => {
            egui::include_image!("../../../assets/widget_icons/cluster_scatter_3d.svg")
        }
        ChartId::McdmScatterChart => {
            egui::include_image!("../../../assets/widget_icons/mcdm_scatter_chart.svg")
        }
        ChartId::McdmScatterChart3D => {
            egui::include_image!("../../../assets/widget_icons/mcdm_scatter_chart_3d.svg")
        }
        ChartId::Histogram => {
            egui::include_image!("../../../assets/widget_icons/histogram.svg")
        }
        ChartId::BoxPlot => {
            egui::include_image!("../../../assets/widget_icons/box_plot.svg")
        }
        ChartId::ViolinPlot => {
            egui::include_image!("../../../assets/widget_icons/violin_plot.svg")
        }
        ChartId::CorrelationMatrix => {
            egui::include_image!("../../../assets/widget_icons/correlation_matrix.svg")
        }
        ChartId::ArtifactGallery => {
            egui::include_image!("../../../assets/widget_icons/artifact_gallery.svg")
        }
        ChartId::ArtifactAnimation => {
            egui::include_image!("../../../assets/widget_icons/artifact_animation.svg")
        }
        ChartId::RadarComparison => {
            egui::include_image!("../../../assets/widget_icons/radar_comparison.svg")
        }
        ChartId::RepresentativeSelection3D => {
            egui::include_image!("../../../assets/widget_icons/representative_selection_3d.svg")
        }
        ChartId::RepresentativeSelection2D => {
            egui::include_image!("../../../assets/widget_icons/representative_selection.svg")
        }
        ChartId::ComparisonTable => {
            egui::include_image!("../../../assets/widget_icons/comparison_table.svg")
        }
        ChartId::PcaBiplot => {
            egui::include_image!("../../../assets/widget_icons/pca_biplot.svg")
        }
        ChartId::SomMap => {
            egui::include_image!("../../../assets/widget_icons/som_map.svg")
        }
        ChartId::Dendrogram => {
            egui::include_image!("../../../assets/widget_icons/dendrogram.svg")
        }
        ChartId::ResponseSurface3D => {
            egui::include_image!("../../../assets/widget_icons/response_surface.svg")
        }
        ChartId::IntermediateValues => {
            egui::include_image!("../../../assets/widget_icons/intermediate_values.svg")
        }
        ChartId::Timeline => {
            egui::include_image!("../../../assets/widget_icons/timeline.svg")
        }
        ChartId::EdfPlot => {
            egui::include_image!("../../../assets/widget_icons/edf_plot.svg")
        }
        ChartId::RankPlot2D | ChartId::RankPlot3D => {
            egui::include_image!("../../../assets/widget_icons/rank_plot.svg")
        }
        // Compare Surrogates handles the same set of models as surrogate optimization, so the existing icon is reused.
        ChartId::SurrogateCompare => {
            egui::include_image!("../../../assets/widget_icons/surrogate_opt.svg")
        }
    }
}

fn tile_contents(
    ui: &mut egui::Ui,
    item: &PanelItem,
    icon_tint: egui::Color32,
    text_color: egui::Color32,
) {
    ui.allocate_ui_with_layout(
        egui::vec2(TILE_W, TILE_H),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            ui.set_min_size(egui::vec2(TILE_W, TILE_H));
            // The caption wraps at the TILE_W width (never cut mid-word).
            ui.set_max_width(TILE_W);
            ui.spacing_mut().item_spacing.y = 1.0;
            let (icon_rect, _) =
                ui.allocate_exact_size(egui::Vec2::splat(ICON_SIZE), egui::Sense::hover());
            // Reserve layout space without loading SVG textures outside the scroll viewport.
            if ui.is_rect_visible(icon_rect) {
                egui::Image::new(item_icon(item))
                    .tint(icon_tint)
                    .paint_at(ui, icon_rect);
            }
            ui.add(
                egui::Label::new(
                    egui::RichText::new(item.label())
                        .size(9.0)
                        .color(text_color),
                )
                .wrap(),
            );
        },
    );
}

fn widget_tile(
    ui: &mut egui::Ui,
    item: &PanelItem,
    icon_color: egui::Color32,
    unavailable: Option<&str>,
) {
    let frame = egui::Frame::default().corner_radius(WIDGET_CORNER_RADIUS);
    if let Some(reason) = unavailable {
        let foreground = crate::theme::WIDGET_TILE_DISABLED_FG();
        let tile = frame
            .fill(crate::theme::WIDGET_TILE_DISABLED_BG())
            .stroke(egui::Stroke::new(
                1.0,
                crate::theme::WIDGET_TILE_DISABLED_BORDER(),
            ))
            .inner_margin(1)
            .show(ui, |ui| tile_contents(ui, item, foreground, foreground));
        tile.response
            .on_hover_cursor(egui::CursorIcon::NotAllowed)
            .on_hover_text(reason);
        return;
    }

    let drag_id = egui::Id::new("right_panel_item").with(item.label());
    let frame = frame
        .fill(crate::theme::WIDGET_BG())
        .stroke(egui::Stroke::new(1.0, crate::theme::WIDGET_TILE_BORDER()))
        .inner_margin(1);

    let resp = ui
        .dnd_drag_source(drag_id, DragPayload::NewWidget(item.clone()), |ui| {
            let mut tile = frame.begin(ui);
            tile_contents(
                &mut tile.content_ui,
                item,
                icon_color,
                crate::theme::TEXT_SECONDARY(),
            );
            // egui hit-tests drag sources using the previous pass's widget rects.
            // Use the tile we just laid out so the outline keeps up with scrolling.
            let rect = tile.frame.widget_rect(tile.content_ui.min_rect());
            let hovered = ui.is_enabled()
                && match ui.ctx().dragged_id() {
                    Some(id) => id == drag_id,
                    None => ui.rect_contains_pointer(rect),
                };
            if hovered {
                let accent = crate::theme::ACCENT_BLUE();
                // Keep the tile bounds and content position stable as the stroke grows.
                tile.frame.stroke = egui::Stroke::new(2.0, accent);
                tile.frame.inner_margin = egui::Margin::ZERO;
                ui.painter().add(egui::Shape::mesh(fading_outline(
                    rect,
                    f32::from(WIDGET_CORNER_RADIUS),
                    3.0,
                    accent,
                )));
            }
            tile.end(ui);
        })
        .response;
    resp.on_hover_text(item.label());
}

/// Draws the right panel (the widget list).
/// The panel's open/close is auto-controlled by hover, so no toggle button is needed.
pub fn show_right_panel(ui: &mut egui::Ui, app_state: &AppState) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.heading("Widgets");
        ui.add_space(4.0);

        // Per-group pastel color (the icon's tint color).
        // See GROUP_* in theme::ui_colors for the actual color values.
        type GroupColor = fn() -> egui::Color32;
        let groups: &[(&str, GroupColor, &[PanelItem])] = &[
            (
                "Convergence",
                crate::theme::GROUP_CONVERGENCE,
                &[
                    PanelItem::Chart(ChartId::OptimizationHistory),
                    PanelItem::Chart(ChartId::ConstraintHistory),
                    PanelItem::Chart(ChartId::BrokenConstraints),
                    PanelItem::Chart(ChartId::ConvergenceIndicators),
                    PanelItem::Chart(ChartId::IntermediateValues),
                    PanelItem::Chart(ChartId::Timeline),
                    PanelItem::Chart(ChartId::EdfPlot),
                ],
            ),
            (
                "Pareto / Multi-Objective",
                crate::theme::GROUP_PARETO,
                &[
                    PanelItem::Chart(ChartId::ParetoScatter2D),
                    PanelItem::Chart(ChartId::ParetoScatter3D),
                    PanelItem::Chart(ChartId::ParallelCoordinates),
                ],
            ),
            (
                "Variable Analysis",
                crate::theme::GROUP_VARIABLE_ANALYSIS,
                &[
                    PanelItem::Chart(ChartId::ImportanceChart),
                    PanelItem::Chart(ChartId::SensitivityHeatmap),
                    PanelItem::Chart(ChartId::ScatterMatrix),
                    PanelItem::Chart(ChartId::SliceChart),
                    PanelItem::Chart(ChartId::ObservedContour),
                    PanelItem::Chart(ChartId::RankPlot2D),
                    PanelItem::Chart(ChartId::RankPlot3D),
                ],
            ),
            (
                "Statistics",
                crate::theme::GROUP_STATISTICS,
                &[
                    PanelItem::Chart(ChartId::Histogram),
                    PanelItem::Chart(ChartId::BoxPlot),
                    PanelItem::Chart(ChartId::ViolinPlot),
                    PanelItem::Chart(ChartId::CorrelationMatrix),
                ],
            ),
            // PDP trains a surrogate and marginalizes other variables to predict (with
            // extrapolation). The group name explicitly marks it as model-based so it
            // isn't mistaken for data-derived analysis.
            (
                "Response Surface (model-based)",
                crate::theme::GROUP_RESPONSE_SURFACE,
                &[
                    PanelItem::Chart(ChartId::PdpChart),
                    PanelItem::Chart(ChartId::PdpChart2D),
                    PanelItem::Chart(ChartId::ResponseSurface3D),
                    PanelItem::Chart(ChartId::SurrogateCompare),
                ],
            ),
            (
                "Optimization",
                crate::theme::GROUP_OPTIMIZATION,
                &[
                    PanelItem::Chart(ChartId::SurrogateOpt),
                    PanelItem::Chart(ChartId::Robustness),
                ],
            ),
            (
                "Clustering",
                crate::theme::GROUP_CLUSTERING,
                &[
                    PanelItem::Chart(ChartId::ClusterScatter),
                    PanelItem::Chart(ChartId::ClusterScatter3D),
                    PanelItem::Chart(ChartId::PcaBiplot),
                    PanelItem::Chart(ChartId::SomMap),
                    PanelItem::Chart(ChartId::Dendrogram),
                ],
            ),
            (
                "Selection & Comparison",
                crate::theme::GROUP_SELECTION_COMPARISON,
                &[
                    PanelItem::Chart(ChartId::RepresentativeSelection2D),
                    PanelItem::Chart(ChartId::RepresentativeSelection3D),
                    PanelItem::Chart(ChartId::McdmScatterChart),
                    PanelItem::Chart(ChartId::McdmScatterChart3D),
                    PanelItem::Chart(ChartId::RadarComparison),
                    PanelItem::Chart(ChartId::ComparisonTable),
                ],
            ),
            (
                "Artifacts / Data",
                crate::theme::GROUP_ARTIFACTS,
                &[
                    PanelItem::Chart(ChartId::ArtifactGallery),
                    PanelItem::Chart(ChartId::ArtifactAnimation),
                    PanelItem::TrialTable,
                ],
            ),
        ];

        for (group_label, group_color, items) in groups {
            let icon_color = group_color();
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(*group_label)
                    .small()
                    .color(crate::theme::TEXT_SECONDARY()),
            );
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 3.0);
                for item in *items {
                    let unavailable = unavailable_reason(ui.ctx(), app_state, item);
                    widget_tile(ui, item, icon_color, unavailable);
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::types::{Direction, StudyContext, StudyMeta, TrialRow};

    #[test]
    fn hover_outline_tracks_the_visible_tile_in_the_current_frame() {
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        let pointer = egui::pos2(20.0, 50.0);
        let render = |y_offset, events| {
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(320.0, 240.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.add_space(30.0);
                    egui::ScrollArea::vertical()
                        .max_height(65.0)
                        .vertical_scroll_offset(y_offset)
                        .show(ui, |ui| {
                            for id in [ChartId::EdfPlot, ChartId::Timeline] {
                                widget_tile(
                                    ui,
                                    &PanelItem::Chart(id),
                                    crate::theme::GROUP_CONVERGENCE(),
                                    None,
                                );
                            }
                        });
                },
            )
        };
        let outlines = |output: egui::FullOutput| -> Vec<egui::Rect> {
            output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect) if rect.stroke.color == crate::theme::ACCENT_BLUE() => {
                        Some(rect.rect)
                    }
                    _ => None,
                })
                .collect()
        };
        let first = outlines(render(0.0, vec![egui::Event::PointerMoved(pointer)]));
        let steady = outlines(render(0.0, vec![]));
        let scrolled = outlines(render(45.0, vec![]));
        let settled = outlines(render(45.0, vec![]));
        let clipped = outlines(render(
            45.0,
            vec![egui::Event::PointerMoved(egui::pos2(20.0, 16.0))],
        ));
        assert_eq!(first.len(), 1);
        assert!(first[0].contains(pointer));
        assert_eq!(first, steady);
        assert_eq!(scrolled.len(), 1);
        assert!(scrolled[0].contains(pointer));
        assert_eq!(scrolled, settled);
        assert_ne!(scrolled, first);
        assert!(clipped.is_empty());
    }

    #[test]
    fn pareto_3d_tile_becomes_draggable_when_the_study_has_three_objectives() {
        let ctx = egui::Context::default();
        let item = PanelItem::Chart(ChartId::ParetoScatter3D);
        let mut state = AppState::default();
        let origin = egui::pos2(20.0, 20.0);
        let press = |pressed| egui::Event::PointerButton {
            pos: origin,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let render = |state: &AppState, events| {
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(320.0, 240.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let reason = unavailable_reason(ui.ctx(), state, &item);
                    widget_tile(ui, &item, crate::theme::GROUP_PARETO(), reason);
                },
            )
        };
        for n in [1, 2, 3] {
            state.current_study = Some(StudyContext::from_rows_for_test(
                StudyMeta {
                    study_id: n as u32,
                    name: format!("Study {n}"),
                    directions: vec![Direction::Minimize; n],
                    objective_names: (0..n).map(|i| format!("Objective {i}")).collect(),
                    completed_trials: 1,
                    param_names: vec![],
                    param_bounds: Default::default(),
                },
                vec![TrialRow {
                    objectives: vec![1.0; n],
                    ..Default::default()
                }],
            ));
            for chart in [
                ChartId::McdmScatterChart3D,
                ChartId::RepresentativeSelection3D,
            ] {
                assert_eq!(
                    unavailable_reason(&ctx, &state, &PanelItem::Chart(chart)).is_none(),
                    n >= 3
                );
            }
            let output = render(
                &state,
                vec![press(false), egui::Event::PointerMoved(origin)],
            );
            let caption_color = output.shapes.iter().find_map(|shape| {
                let egui::Shape::Text(text) = &shape.shape else {
                    return None;
                };
                (text.galley.text() == item.label()).then(|| {
                    text.override_text_color
                        .unwrap_or(text.galley.job.sections[0].format.color)
                })
            });
            let expected_color = if n < 3 {
                crate::theme::WIDGET_TILE_DISABLED_FG()
            } else {
                crate::theme::TEXT_SECONDARY()
            };
            assert_eq!(caption_color, Some(expected_color));
            let expected_background = if n < 3 {
                crate::theme::WIDGET_TILE_DISABLED_BG()
            } else {
                crate::theme::WIDGET_BG()
            };
            assert!(output.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Rect(rect)
                    if rect.rect.width() >= TILE_W && rect.fill == expected_background)
            }));
            assert_eq!(
                unavailable_reason(&ctx, &state, &item),
                (n < 3).then_some("Requires at least 3 objectives.")
            );
            render(&state, vec![press(true)]);
            render(
                &state,
                vec![egui::Event::PointerMoved(origin + egui::vec2(28.0, 0.0))],
            );
            assert_eq!(
                egui::DragAndDrop::payload::<DragPayload>(&ctx).is_some(),
                n == 3
            );
        }
    }
}
