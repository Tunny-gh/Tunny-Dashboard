use super::*;

fn color_test_view(values: &[[f64; 3]]) -> crate::state::app_state::StudyView {
    color_test_view_with_constraints(values, &[])
}

fn color_test_view_with_constraints(
    values: &[[f64; 3]],
    constraints: &[f64],
) -> crate::state::app_state::StudyView {
    use tdashboard_analysis::dataframe::{DataFrame, TrialRow};
    let rows: Vec<_> = values
        .iter()
        .enumerate()
        .map(|(i, values)| TrialRow {
            trial_id: i as u32,
            trial_number: i as u32,
            param_display: Default::default(),
            distribution_metadata: Default::default(),
            param_category_label: Default::default(),
            objective_values: values.to_vec(),
            user_attrs_numeric: Default::default(),
            user_attrs_string: Default::default(),
            user_attrs_json: Default::default(),
            constraint_values: constraints.get(i).copied().into_iter().collect(),
        })
        .collect();
    crate::state::app_state::StudyView::new(
        std::sync::Arc::new(DataFrame::from_trials(
            &rows,
            &[],
            &["x".into(), "y".into(), "color".into()],
            &[],
            &[],
            usize::from(!constraints.is_empty()),
        )),
        vec![0; rows.len()],
    )
}

fn render_color_lines(
    chart: &mut ParallelCoordsChart,
    view: &crate::state::app_state::StudyView,
) -> Vec<egui::Color32> {
    render_line_strokes(chart, view)
        .into_iter()
        .map(|stroke| stroke.color)
        .collect()
}

fn render_line_strokes(
    chart: &mut ParallelCoordsChart,
    view: &crate::state::app_state::StudyView,
) -> Vec<egui::Stroke> {
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |ui| {
        ui.set_min_size(egui::vec2(900.0, 450.0));
        chart.show(
            ui,
            view,
            &[],
            &["x".into(), "y".into(), "color".into()],
            &crate::theme::colormap::ColorMap::viridis(),
            &Default::default(),
        );
    });
    let axis_x: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::LineSegment { points, stroke }
                if stroke.color == COLOR_PARALLEL_AXIS() =>
            {
                Some(points[0].x)
            }
            _ => None,
        })
        .collect();
    output
        .shapes
        .iter()
        .filter_map(|shape| {
            let egui::Shape::Path(path) = &shape.shape else {
                return None;
            };
            let egui::epaint::ColorMode::Solid(color) = path.stroke.color else {
                return None;
            };
            path.points
                .iter()
                .all(|point| axis_x.contains(&point.x))
                .then(|| {
                    std::iter::repeat_n(
                        egui::Stroke::new(path.stroke.width, color),
                        path.points.len().saturating_sub(1),
                    )
                })
        })
        .flatten()
        .collect()
}

#[test]
fn canvas_preview_reduces_painted_lines_until_the_gesture_ends() {
    let values: Vec<_> = (0..1_200)
        .map(|row| [f64::from(row), f64::from(row % 4), 1.0])
        .collect();
    let view = color_test_view(&values);
    let mut chart = ParallelCoordsChart {
        canvas_preview: true,
        ..Default::default()
    };
    let preview = render_line_strokes(&mut chart, &view).len();
    assert!((1..=MAX_CANVAS_PREVIEW_POLYLINES * 2).contains(&preview));

    chart.canvas_preview = false;
    assert_eq!(
        render_line_strokes(&mut chart, &view).len(),
        values.len() * 2
    );
}

#[test]
fn pcp_line_width_follows_all_brushes_including_empty_selection() {
    let view = color_test_view(&[
        [0.0, 0.0, 0.0],
        [4.0, 8.0, 40.0],
        [6.0, 2.0, 60.0],
        [10.0, 10.0, 100.0],
    ]);
    for width in [0.5, 1.5, 3.0] {
        let mut chart = ParallelCoordsChart {
            line_width: width,
            ..Default::default()
        };
        let widths = |chart: &mut ParallelCoordsChart| {
            render_line_strokes(chart, &view)
                .iter()
                .map(|s| s.width)
                .collect::<Vec<_>>()
        };
        assert_eq!(widths(&mut chart), vec![width; 8]);
        chart.brush_ranges.insert("x".into(), None);
        assert_eq!(widths(&mut chart), vec![width; 8]);
        chart.brush_ranges.insert("x".into(), Some((0.3, 0.7)));
        assert_eq!(widths(&mut chart), [vec![0.8; 4], vec![width; 4]].concat());
        chart.brush_ranges.insert("y".into(), Some((0.0, 0.5)));
        assert_eq!(widths(&mut chart), [vec![0.8; 6], vec![width; 2]].concat());
        chart.brush_ranges.insert("x".into(), Some((0.3, 0.5)));
        assert_eq!(widths(&mut chart), vec![0.8; 8]);
        chart.brush_ranges.clear();
        assert_eq!(widths(&mut chart), vec![width; 8]);
    }
}

#[test]
fn pcp_line_width_preserves_feasibility_and_missing_color_rules() {
    let view = color_test_view_with_constraints(
        &[
            [0.0, 0.0, 0.0],
            [1.0, 1.0, f64::NAN],
            [1.0, 1.0, 2.0],
            [1.0, 1.0, 3.0],
        ],
        &[-1.0, -1.0, 1.0, f64::NAN],
    );
    let mut chart = ParallelCoordsChart::default();
    chart.axis_visibility.insert("color".into(), false);
    let baseline = render_color_lines(&mut chart, &view);
    chart.line_width = 2.4;
    assert_eq!(
        render_line_strokes(&mut chart, &view),
        baseline
            .iter()
            .map(|c| egui::Stroke::new(2.4, *c))
            .collect::<Vec<_>>()
    );
    chart.brush_ranges.insert("x".into(), Some((0.9, 1.0)));
    let selected = render_line_strokes(&mut chart, &view);
    assert_eq!(
        selected[0],
        egui::Stroke::new(0.8, COLOR_PARALLEL_LINE_UNSELECTED())
    );
    assert_eq!(
        &selected[1..],
        &baseline[1..]
            .iter()
            .map(|c| egui::Stroke::new(2.4, *c))
            .collect::<Vec<_>>()
    );
    chart.show_infeasible = false;
    assert_eq!(
        render_line_strokes(&mut chart, &view),
        vec![selected[0], selected[1], selected[3]]
    );
}

#[test]
fn pcp_line_width_session_round_trip_is_per_chart() {
    use crate::{io::session, state::layout_state::LayoutState, ui::widget_states::WidgetStates};
    let mut widgets = std::collections::HashMap::new();
    for (id, width) in [(1, 0.5), (2, 2.3), (3, 3.0)] {
        let mut state = WidgetStates::default();
        state.parallel_coords.line_width = width;
        widgets.insert(id, state);
    }
    let json = session::to_json(
        &LayoutState::default(),
        &widgets,
        &session::ViewSettings::default(),
    )
    .unwrap();
    let restored = session::from_json(&json).unwrap();
    for (id, state) in widgets {
        assert_eq!(
            restored.widgets[&id].parallel_coords.line_width,
            state.parallel_coords.line_width
        );
    }
}

#[test]
fn pcp_line_width_defaults_and_validates_persisted_numbers() {
    assert_eq!(ParallelCoordsChart::default().line_width, 0.8);
    assert_eq!(
        serde_json::from_str::<ParallelCoordsChart>("{}")
            .unwrap()
            .line_width,
        0.8
    );
    for (value, expected) in [
        ("null", 0.8),
        ("-10", 0.5),
        ("0", 0.5),
        ("10", 3.0),
        ("1.7", 1.7),
    ] {
        let chart: ParallelCoordsChart =
            serde_json::from_str(&format!(r#"{{"line_width":{value}}}"#)).unwrap();
        assert_eq!(chart.line_width, expected);
    }
    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(normalize_line_width(value), 0.8);
    }
}

#[test]
fn pcp_line_width_control_fits_narrow_widgets_and_accepts_keyboard_input() {
    for width in [200.0, 250.0, 350.0] {
        let ctx = egui::Context::default();
        let mut chart = ParallelCoordsChart::default();
        for pressed in [false, true] {
            let output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 450.0),
                    )),
                    events: if pressed {
                        vec![egui::Event::Key {
                            key: egui::Key::ArrowRight,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: egui::Modifiers::NONE,
                        }]
                    } else {
                        vec![]
                    },
                    ..Default::default()
                },
                |ui| {
                    let clip = ui.clip_rect();
                    let response = chart.line_width_control(ui);
                    assert!(
                        clip.contains_rect(response.rect),
                        "{width}: {:?} outside {clip:?}",
                        response.rect
                    );
                    response.request_focus();
                },
            );
            assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == "Line width")));
        }
        assert!((chart.line_width - 0.9).abs() < 1e-6);
    }
}

fn mapped_color(t: f32) -> egui::Color32 {
    let [r, g, b, _] = rgba_key(crate::theme::colormap::ColorMap::viridis().interpolate(t));
    rgba_to_color32([r, g, b, 120])
}

#[test]
fn pcp_colors_follow_brush_and_color_axis_updates_and_reset() {
    let view = color_test_view(&[
        [0.0, 0.0, 0.0],
        [4.0, 8.0, 40.0],
        [6.0, 2.0, 60.0],
        [10.0, 10.0, 100.0],
    ]);
    let mut chart = ParallelCoordsChart::default();
    let baseline = render_color_lines(&mut chart, &view);
    assert_eq!(
        baseline,
        [0.0, 0.4, 0.6, 1.0]
            .map(mapped_color)
            .into_iter()
            .flat_map(|c| [c; 2])
            .collect::<Vec<_>>()
    );
    let axis_ranges = chart.col_ranges_cache.clone();
    chart.brush_ranges.insert("x".into(), Some((0.3, 0.7)));
    assert_eq!(
        render_color_lines(&mut chart, &view),
        [
            vec![COLOR_PARALLEL_LINE_UNSELECTED(); 4],
            vec![mapped_color(0.0); 2],
            vec![mapped_color(1.0); 2]
        ]
        .concat()
    );
    chart.color_axis = Some("y".into());
    assert_eq!(
        render_color_lines(&mut chart, &view),
        [
            vec![COLOR_PARALLEL_LINE_UNSELECTED(); 4],
            vec![mapped_color(1.0); 2],
            vec![mapped_color(0.0); 2]
        ]
        .concat()
    );
    chart.brush_ranges.insert("y".into(), Some((0.0, 0.5)));
    assert_eq!(
        render_color_lines(&mut chart, &view),
        [
            vec![COLOR_PARALLEL_LINE_UNSELECTED(); 6],
            vec![mapped_color(0.5); 2]
        ]
        .concat()
    );
    chart.brush_ranges.insert("x".into(), Some((0.3, 0.5)));
    assert_eq!(
        render_color_lines(&mut chart, &view),
        vec![COLOR_PARALLEL_LINE_UNSELECTED(); 8]
    );
    chart.brush_ranges.clear();
    chart.color_axis = None;
    assert_eq!(render_color_lines(&mut chart, &view), baseline);
    assert_eq!(chart.col_ranges_cache, axis_ranges);
}

#[test]
fn pcp_selected_color_range_requires_finite_feasible_values() {
    use tdashboard_analysis::dataframe::Feasibility;
    let col = [
        0.0,
        40.0,
        60.0,
        100.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        -100.0,
        200.0,
    ];
    let feasibility = [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0, f64::NAN];
    let feas = Feasibility::from_column(Some(&feasibility));
    let targets: Vec<_> = (0..col.len()).map(|i| (i, i != 0 && i != 3)).collect();
    assert_eq!(
        layout::selected_color_range(&col, feas, &targets),
        Some((40.0, 60.0))
    );
    assert_eq!(
        layout::selected_color_range(&col, feas, &targets[4..]),
        None
    );
    assert_eq!(layout::selected_color_range(&col, feas, &[]), None);
    assert_eq!(layout::selected_color_range(&[], feas, &targets), None);
    for targets in [vec![(1, true)], vec![(1, true), (2, true)]] {
        let range = layout::selected_color_range(&[0.0, 40.0, 40.0], feas, &targets).unwrap();
        assert_eq!(range, (40.0, 40.0));
        assert_eq!(normalize_value(40.0, range.0, range.1), 0.5);
    }
}

#[test]
fn pcp_selected_colors_include_rows_outside_downsample() {
    let count = MAX_PCP_POLYLINES * 2;
    let sampled =
        downsample_indices_to_cap(&(0..count as u32).collect::<Vec<_>>(), MAX_PCP_POLYLINES);
    let omitted = (0..count)
        .find(|i| !sampled.contains(&(*i as u32)))
        .unwrap();
    let mut values = vec![[0.0, 0.0, 0.0]; count];
    values[omitted] = [1.0, 0.0, 40.0];
    values[count - 1] = [1.0, 0.0, 60.0];
    let view = color_test_view(&values);
    let mut chart = ParallelCoordsChart::default();
    chart.brush_ranges.insert("x".into(), Some((0.9, 1.0)));
    let colors = render_color_lines(&mut chart, &view);
    assert_eq!(
        &colors[colors.len() - 4..],
        &[
            mapped_color(0.0),
            mapped_color(0.0),
            mapped_color(1.0),
            mapped_color(1.0)
        ]
    );
    assert!(colors[..colors.len() - 4]
        .iter()
        .all(|c| *c == COLOR_PARALLEL_LINE_UNSELECTED()));
}

#[test]
fn pcp_selection_preserves_missing_and_feasibility_rendering() {
    let view = color_test_view_with_constraints(
        &[
            [0.0, 0.0, 0.0],
            [1.0, 1.0, f64::NAN],
            [1.0, 1.0, -100.0],
            [1.0, 1.0, 200.0],
        ],
        &[-1.0, -1.0, 1.0, f64::NAN],
    );
    let mut chart = ParallelCoordsChart::default();
    // Keep the missing color value off the coordinate axes, as supported by PCP.
    chart.axis_visibility.insert("color".into(), false);
    let before = render_color_lines(&mut chart, &view);
    chart.brush_ranges.insert("x".into(), Some((0.9, 1.0)));
    let selected = render_color_lines(&mut chart, &view);
    assert_eq!(selected[0], COLOR_PARALLEL_LINE_UNSELECTED());
    assert_eq!(&selected[1..], &before[1..]);
    assert_eq!(selected[2], COLOR_INFEASIBLE());
    assert_eq!(selected[3], crate::theme::chart_colors::COLOR_UNVERIFIED());
    chart.show_infeasible = false;
    assert_eq!(
        render_color_lines(&mut chart, &view),
        vec![selected[0], selected[1], selected[3]]
    );
}

struct RenderedPcp {
    labels: Vec<(egui::Rect, egui::epaint::TextShape)>,
    axes: Vec<[egui::Pos2; 2]>,
    fresh: Vec<std::sync::Arc<egui::Galley>>,
    output: egui::FullOutput,
}

fn render_pcp(
    ctx: &egui::Context,
    chart: &mut ParallelCoordsChart,
    names: &[String],
    size: egui::Vec2,
    events: Vec<egui::Event>,
    scale: f32,
) -> RenderedPcp {
    use std::{collections::HashMap, sync::Arc};
    use tdashboard_analysis::dataframe::{DataFrame, TrialRow};
    let rows: Vec<_> = (0..3)
        .map(|i| TrialRow {
            trial_id: i,
            trial_number: i,
            param_display: HashMap::new(),
            distribution_metadata: Default::default(),
            param_category_label: HashMap::new(),
            objective_values: vec![i as f64; names.len()],
            user_attrs_numeric: HashMap::new(),
            user_attrs_string: HashMap::new(),
            user_attrs_json: HashMap::new(),
            constraint_values: vec![],
        })
        .collect();
    let view = crate::state::app_state::StudyView::new(
        Arc::new(DataFrame::from_trials(&rows, &[], names, &[], &[], 0)),
        vec![0; 3],
    );
    let transform = egui::emath::TSTransform::new(egui::vec2(30.0, 20.0), scale);
    let mut fresh = Vec::new();
    let output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(2000.0, 1500.0),
            )),
            events,
            max_texture_side: Some(1024),
            ..Default::default()
        },
        |root| {
            let ctx = root.ctx();
            // Allocate and clip the fixed child just as the canvas item does.
            let area = egui::Area::new(egui::Id::new("pcp_test_canvas"))
                .fixed_pos(egui::pos2(20.0, 20.0))
                .constrain(false)
                .fade_in(false)
                .show(ctx, |ui| {
                    let rect = egui::Rect::from_min_size(egui::pos2(20.0, 20.0), size);
                    ui.set_clip_rect(rect);
                    ui.allocate_rect(rect, egui::Sense::click());
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                    chart.show(
                        &mut child,
                        &view,
                        &[],
                        names,
                        &crate::theme::colormap::ColorMap::viridis(),
                        &Default::default(),
                    );
                    fresh = names
                        .iter()
                        .map(|name| {
                            child.painter().layout_no_wrap(
                                name.clone(),
                                egui::FontId::proportional(10.0),
                                COLOR_CHART_TEXT(),
                            )
                        })
                        .collect();
                });
            ctx.set_transform_layer(area.response.layer_id, transform);
        },
    );
    fn collect(
        shape: &egui::Shape,
        clip: egui::Rect,
        labels: &mut Vec<(egui::Rect, egui::epaint::TextShape)>,
        axes: &mut Vec<[egui::Pos2; 2]>,
    ) {
        match shape {
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect(shape, clip, labels, axes);
                }
            }
            egui::Shape::Text(text) if text.galley.job.sections[0].format.font_id.size == 10.0 => {
                labels.push((clip, text.clone()));
            }
            egui::Shape::LineSegment { points, stroke }
                if stroke.color == COLOR_PARALLEL_AXIS() =>
            {
                axes.push(*points)
            }
            _ => {}
        }
    }
    let mut labels = Vec::new();
    let mut axes = Vec::new();
    for shape in &output.shapes {
        collect(&shape.shape, shape.clip_rect, &mut labels, &mut axes);
    }
    RenderedPcp {
        labels,
        axes,
        fresh,
        output,
    }
}

fn pcp_names(n: usize) -> Vec<String> {
    (0..n)
        .map(|i| format!("axis_{i}_long_parameter_name"))
        .collect()
}

fn assert_labels_fit(render: &RenderedPcp, count: usize) {
    assert_eq!(render.labels.len(), count);
    for (clip, label) in &render.labels {
        assert!(
            clip.contains_rect(label.visual_bounding_rect()),
            "{}: bounds {:?} outside {:?}",
            label.galley.job.text,
            label.visual_bounding_rect(),
            clip
        );
    }
}

fn assert_current_galleys(render: &RenderedPcp) {
    for (_, label) in &render.labels {
        let fresh = render
            .fresh
            .iter()
            .find(|g| g.job.text == label.galley.job.text)
            .unwrap();
        assert_eq!(label.galley.pixels_per_point, fresh.pixels_per_point);
        let uvs = |g: &egui::Galley| {
            g.rows
                .iter()
                .flat_map(|r| r.row.visuals.mesh.vertices.iter().map(|v| v.uv))
                .collect::<Vec<_>>()
        };
        assert!(
            uvs(&label.galley) == uvs(fresh),
            "stale atlas coordinates for {}",
            label.galley.job.text
        );
    }
}

fn check_label_clip(n: usize, width: f32) {
    let ctx = egui::Context::default();
    let mut chart = ParallelCoordsChart::default();
    let names = pcp_names(n);
    render_pcp(
        &ctx,
        &mut chart,
        &names,
        egui::vec2(width, 450.0),
        vec![],
        1.25,
    );
    let render = render_pcp(
        &ctx,
        &mut chart,
        &names,
        egui::vec2(width, 450.0),
        vec![],
        1.25,
    );
    assert_eq!(render.labels[0].1.angle != 0.0, n > 2);
    assert_labels_fit(&render, n);
}

#[test]
fn pcp_horizontal_labels_fit_clip() {
    check_label_clip(2, 900.0);
    check_label_clip(7, 650.0);
}

#[test]
fn pcp_pointer_movement_does_not_change_labels() {
    for n in [2, 7] {
        let ctx = egui::Context::default();
        let mut chart = ParallelCoordsChart::default();
        let names = pcp_names(n);
        let size = egui::vec2(900.0, 450.0);
        render_pcp(&ctx, &mut chart, &names, size, vec![], 1.25);
        let baseline = render_pcp(&ctx, &mut chart, &names, size, vec![], 1.25);
        for point in [
            egui::pos2(100.0, 100.0),
            egui::pos2(400.0, 300.0),
            egui::pos2(1100.0, 450.0),
        ] {
            let frame = render_pcp(
                &ctx,
                &mut chart,
                &names,
                size,
                vec![egui::Event::PointerMoved(point)],
                1.25,
            );
            assert!(
                frame.labels == baseline.labels,
                "pointer movement changed labels"
            );
            assert!(chart.brush_ranges.is_empty());
            let primitives = ctx.tessellate(frame.output.shapes, frame.output.pixels_per_point);
            assert!(!primitives.is_empty());
        }
    }
}

#[test]
fn pcp_galleys_refresh_after_atlas_reset_and_dpi_change() {
    for n in [2, 7] {
        let ctx = egui::Context::default();
        let mut chart = ParallelCoordsChart::default();
        let names = pcp_names(n);
        let size = egui::vec2(900.0, 450.0);
        render_pcp(&ctx, &mut chart, &names, size, vec![], 1.0);
        let before = render_pcp(&ctx, &mut chart, &names, size, vec![], 1.0);
        assert_current_galleys(&before);
        ctx.all_styles_mut(|style| {
            style.visuals.text_options.font_hinting = !style.visuals.text_options.font_hinting
        });
        let after = render_pcp(
            &ctx,
            &mut chart,
            &names,
            size,
            vec![egui::Event::PointerMoved(egui::pos2(300.0, 200.0))],
            1.0,
        );
        assert!(
            after
                .output
                .textures_delta
                .set
                .iter()
                .any(|(_, delta)| delta.pos.is_none()),
            "atlas was not recreated"
        );
        assert_current_galleys(&after);
        ctx.set_pixels_per_point(2.0);
        let dpi = render_pcp(&ctx, &mut chart, &names, size, vec![], 1.0);
        assert_current_galleys(&dpi);
        for theme in [egui::Theme::Light, egui::Theme::Dark] {
            ctx.set_theme(theme);
            let themed = render_pcp(&ctx, &mut chart, &names, size, vec![], 1.0);
            assert_current_galleys(&themed);
            assert_labels_fit(&themed, n);
        }
    }
}

#[test]
fn pcp_galleys_refresh_after_full_atlas() {
    let ctx = egui::Context::default();
    let mut chart = ParallelCoordsChart::default();
    let names = pcp_names(7);
    let size = egui::vec2(900.0, 450.0);
    render_pcp(&ctx, &mut chart, &names, size, vec![], 1.0);
    render_pcp(&ctx, &mut chart, &names, size, vec![], 1.0);
    let mut fill = 0.0;
    let _ = ctx.run_ui(
        egui::RawInput {
            max_texture_side: Some(1024),
            ..Default::default()
        },
        |ui| {
            let text: String = ('!'..='~').collect();
            for font_size in 12..100 {
                let _ = ui.painter().layout_no_wrap(
                    text.clone(),
                    egui::FontId::proportional(font_size as f32),
                    egui::Color32::WHITE,
                );
                fill = ctx.fonts(|fonts| fonts.font_atlas_fill_ratio());
                if fill > 0.8 {
                    break;
                }
            }
        },
    );
    assert!(fill > 0.8, "atlas pressure was not reached: {fill}");
    let reset = render_pcp(
        &ctx,
        &mut chart,
        &names,
        size,
        vec![egui::Event::PointerMoved(egui::pos2(400.0, 300.0))],
        1.0,
    );
    assert!(reset
        .output
        .textures_delta
        .set
        .iter()
        .any(|(_, delta)| delta.pos.is_none()));
    assert_current_galleys(&reset);
    assert_labels_fit(&reset, 7);
}

#[test]
fn pcp_resize_show_hide_and_long_label_band() {
    let ctx = egui::Context::default();
    let mut chart = ParallelCoordsChart::default();
    let names = pcp_names(7);
    render_pcp(
        &ctx,
        &mut chart,
        &names,
        egui::vec2(1200.0, 450.0),
        vec![],
        0.8,
    );
    for (width, hidden) in [
        (1200.0, false),
        (650.0, false),
        (650.0, true),
        (1200.0, true),
        (1200.0, false),
    ] {
        for name in &names[1..6] {
            chart.axis_visibility.insert(name.clone(), !hidden);
        }
        let frame = render_pcp(
            &ctx,
            &mut chart,
            &names,
            egui::vec2(width, 450.0),
            vec![],
            0.8,
        );
        assert_labels_fit(&frame, if hidden { 2 } else { 7 });
        assert_current_galleys(&frame);
        assert_eq!(
            frame
                .labels
                .iter()
                .map(|(_, t)| t.galley.job.text.clone())
                .collect::<Vec<_>>(),
            names
                .iter()
                .filter(|name| !hidden || *name == &names[0] || *name == &names[6])
                .cloned()
                .collect::<Vec<_>>()
        );
        let again = render_pcp(
            &ctx,
            &mut chart,
            &names,
            egui::vec2(width, 450.0),
            vec![],
            0.8,
        );
        assert!(frame.labels == again.labels);
    }
    let long_names: Vec<_> = (0..8)
        .map(|i| format!("axis_{i}_{}", "long_name_".repeat(6)))
        .collect();
    let long = render_pcp(
        &ctx,
        &mut chart,
        &long_names,
        egui::vec2(950.0, 650.0),
        vec![],
        1.0,
    );
    assert!(long.labels[0].1.visual_bounding_rect().height() > 110.0);
    assert_labels_fit(&long, 8);
}

#[test]
fn pcp_cramped_layout_has_ordered_finite_geometry() {
    let ctx = egui::Context::default();
    let mut chart = ParallelCoordsChart::default();
    let names = pcp_names(7);
    for size in [
        egui::vec2(60.0, 150.0),
        egui::vec2(250.0, 70.0),
        egui::vec2(60.0, 20.0),
    ] {
        let frame = render_pcp(&ctx, &mut chart, &names, size, vec![], 1.0);
        for axis in &frame.axes {
            assert!(axis[0].is_finite() && axis[1].is_finite());
            assert!(axis[0].y < axis[1].y);
        }
        assert!(frame.axes.windows(2).all(|a| a[0][0].x <= a[1][0].x));
        let primitives = ctx.tessellate(frame.output.shapes, frame.output.pixels_per_point);
        for primitive in primitives {
            if let egui::epaint::Primitive::Mesh(mesh) = primitive.primitive {
                assert!(mesh.vertices.iter().all(|v| v.pos.is_finite()));
            }
        }
    }
}

#[test]
fn pcp_brush_create_move_hover_and_clear_unchanged() {
    for n in [2, 7] {
        let ctx = egui::Context::default();
        let mut chart = ParallelCoordsChart::default();
        let names = pcp_names(n);
        let size = egui::vec2(900.0, 450.0);
        render_pcp(&ctx, &mut chart, &names, size, vec![], 1.25);
        let baseline = render_pcp(&ctx, &mut chart, &names, size, vec![], 1.25);
        assert_eq!(baseline.axes.len(), n);
        let axis = baseline.axes[0];
        let point = |norm| {
            egui::pos2(
                axis[0].x,
                normalized_to_screen_y(norm, axis[0].y, axis[1].y),
            )
        };
        let button = |norm, button, pressed| egui::Event::PointerButton {
            pos: point(norm),
            button,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let mut frame = |events| render_pcp(&ctx, &mut chart, &names, size, events, 1.25);
        frame(vec![
            egui::Event::PointerMoved(point(0.2)),
            button(0.2, egui::PointerButton::Primary, true),
        ]);
        frame(vec![egui::Event::PointerMoved(point(0.25))]);
        frame(vec![egui::Event::PointerMoved(point(0.7))]);
        frame(vec![button(0.7, egui::PointerButton::Primary, false)]);
        let created = chart.brush_ranges[&names[0]].unwrap();
        assert!(
            (created.0 - 0.25).abs() < 1e-5 && (created.1 - 0.7).abs() < 1e-5,
            "{created:?}"
        );
        assert_eq!(
            chart.pending_selection.take(),
            Some(crate::state::filter::TrialSelectionChange::Select(vec![1]))
        );
        let hover = render_pcp(
            &ctx,
            &mut chart,
            &names,
            size,
            vec![egui::Event::PointerMoved(point(0.5))],
            1.25,
        );
        assert_eq!(
            hover.output.platform_output.cursor_icon,
            egui::CursorIcon::Grab
        );
        assert!(hover.labels == baseline.labels);
        let mut frame = |events| render_pcp(&ctx, &mut chart, &names, size, events, 1.25);
        frame(vec![button(0.5, egui::PointerButton::Primary, true)]);
        frame(vec![egui::Event::PointerMoved(point(0.55))]);
        let moving = frame(vec![egui::Event::PointerMoved(point(0.65))]);
        assert_eq!(
            moving.output.platform_output.cursor_icon,
            egui::CursorIcon::Grabbing
        );
        frame(vec![button(0.65, egui::PointerButton::Primary, false)]);
        let moved = chart.brush_ranges[&names[0]].unwrap();
        assert!(
            (moved.0 - 0.35).abs() < 1e-5 && (moved.1 - 0.8).abs() < 1e-5,
            "{moved:?}"
        );
        assert_eq!(
            chart.pending_selection.take(),
            Some(crate::state::filter::TrialSelectionChange::Select(vec![1]))
        );
        render_pcp(
            &ctx,
            &mut chart,
            &names,
            size,
            vec![button(0.5, egui::PointerButton::Secondary, true)],
            1.25,
        );
        render_pcp(
            &ctx,
            &mut chart,
            &names,
            size,
            vec![button(0.5, egui::PointerButton::Secondary, false)],
            1.25,
        );
        assert!(chart.brush_ranges.is_empty());
        assert_eq!(
            chart.pending_selection,
            Some(crate::state::filter::TrialSelectionChange::Clear)
        );
    }
}

#[test]
fn normalized_to_screen_y_zero_maps_to_bottom() {
    let y = normalized_to_screen_y(0.0, 100.0, 400.0);
    assert!((y - 400.0).abs() < 1e-3);
    let y = normalized_to_screen_y(1.0, 100.0, 400.0);
    assert!((y - 100.0).abs() < 1e-3);
}

#[test]
fn build_axis_order_concatenates_params_then_objectives() {
    let params = vec!["x".to_string(), "y".to_string()];
    let objs = vec!["obj0".to_string()];
    let axes = build_axis_order(&params, &objs);
    assert_eq!(axes, vec!["x", "y", "obj0"]);
}

#[test]
fn parallel_coords_chart_default() {
    let chart = ParallelCoordsChart::default();
    assert!(chart.axis_order.is_empty());
    assert!(chart.show_params);
    assert!(chart.show_objectives);
    assert!(chart.brush_ranges.is_empty());
    assert!(chart.drag_start.is_none());
    assert!(chart.color_axis.is_none());
    assert!(chart.show_infeasible);
}

// TASK-2022 tests

#[test]
fn ordered_brush_range_forward_drag() {
    let (min, max) = ordered_brush_range(0.2, 0.8);
    assert!((min - 0.2).abs() < 1e-6);
    assert!((max - 0.8).abs() < 1e-6);
    // Dragging upward: start > end
    let (min, max) = ordered_brush_range(0.8, 0.2);
    assert!((min - 0.2).abs() < 1e-6);
    assert!((max - 0.8).abs() < 1e-6);
}

// --- TASK-2242: PCP brush tests ---

#[test]
fn multi_axis_brush_applies_and_filter() {
    use std::collections::HashMap;
    let trial_ids = vec![10u32, 20, 30];
    // col_data: axis 0 = x, axis 1 = obj
    let col_data = [
        vec![2.0, 8.0, 2.0], // x values
        vec![5.0, 5.0, 9.0], // obj values
    ];
    let cols: Vec<Option<&[f64]>> =
        vec![Some(col_data[0].as_slice()), Some(col_data[1].as_slice())];
    let col_ranges = vec![(0.0_f64, 10.0_f64), (0.0_f64, 10.0_f64)];
    let all_names = vec!["x".to_string(), "obj".to_string()];

    let mut brush_ranges: HashMap<String, Option<(f32, f32)>> = HashMap::new();
    // x in [0.0, 0.5] = values 0..5 → trial 0 and 2 pass
    brush_ranges.insert("x".to_string(), Some((0.0, 0.5)));
    // obj in [0.0, 0.6] = values 0..6 → trial 0 passes; trial 2 (obj=9) fails
    brush_ranges.insert("obj".to_string(), Some((0.0, 0.6)));

    let sel = filter_trials_by_brushes(&trial_ids, &brush_ranges, &cols, &col_ranges, &all_names);
    assert_eq!(sel, vec![10]);
}

#[test]
fn brush_filter_excludes_nan_issue_287() {
    let names = vec!["x".to_string()];
    let brushes = std::collections::HashMap::from([("x".to_string(), Some((0.2, 0.8)))]);
    let values = [0.0, f64::NAN, 10.0];
    assert_eq!(
        filter_trials_by_brushes(
            &[10, 20, 30],
            &brushes,
            &[Some(&values)],
            &[(0.0, 10.0)],
            &names,
        ),
        Vec::<u32>::new()
    );
}

#[test]
fn active_brush_requires_finite_source_even_with_degenerate_range() {
    let names = vec!["x".to_string()];
    let values = [0.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 10.0];
    for (range, brush) in [((0.0, 10.0), (0.0, 1.0)), ((0.0, 0.0), (0.4, 0.6))] {
        let brushes = std::collections::HashMap::from([("x".to_string(), Some(brush))]);
        assert_eq!(
            filter_trials_by_brushes(
                &[10, 20, 30, 40, 50],
                &brushes,
                &[Some(&values)],
                &[range],
                &names,
            ),
            vec![10, 50],
            "range {range:?} must retain finite controls, including zero and bounds"
        );
    }
}

#[test]
fn shifted_brush_range_moves_within_bounds() {
    let (lo, hi) = shifted_brush_range((0.2, 0.5), 0.1);
    assert!((lo - 0.3).abs() < 1e-6);
    assert!((hi - 0.6).abs() < 1e-6);
    // width 0.3, shift up by 0.4 → would exceed 1.0, clamp so hi == 1.0
    let (lo, hi) = shifted_brush_range((0.5, 0.8), 0.4);
    assert!((hi - 1.0).abs() < 1e-6);
    assert!((lo - 0.7).abs() < 1e-6); // width preserved
                                      // shift down past 0 → clamp so lo == 0.0, width preserved
    let (lo, hi) = shifted_brush_range((0.2, 0.5), -0.4);
    assert!((lo - 0.0).abs() < 1e-6);
    assert!((hi - 0.3).abs() < 1e-6);
    let orig = (0.1_f32, 0.6_f32);
    let (lo, hi) = shifted_brush_range(orig, 0.25);
    assert!(((hi - lo) - (orig.1 - orig.0)).abs() < 1e-6);
}

#[test]
fn trial_passes_brushes_no_active_brush_passes() {
    use std::collections::HashMap;
    let observed = [0.0];
    let invalid = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
    let names = vec!["obj".to_string(), "x".to_string()];
    let ranges = [(0.0, 10.0), (0.0, 10.0)];
    for cols in [
        vec![Some(observed.as_slice())],
        vec![Some(observed.as_slice()), None],
        vec![Some(observed.as_slice()), Some(&[][..])],
        vec![Some(observed.as_slice()), Some(&invalid[..1])],
        vec![Some(observed.as_slice()), Some(&invalid[1..2])],
        vec![Some(observed.as_slice()), Some(&invalid[2..])],
    ] {
        for explicitly_inactive in [false, true] {
            let mut brushes = HashMap::from([("obj".to_string(), Some((0.0, 1.0)))]);
            if explicitly_inactive {
                brushes.insert("x".to_string(), None);
            }
            assert!(trial_passes_brushes(0, &brushes, &cols, &ranges, &names));
            assert_eq!(
                filter_trials_by_brushes(&[42], &brushes, &cols, &ranges, &names),
                vec![42]
            );
        }
    }
}

#[test]
fn trial_passes_brushes_missing_value_with_active_brush_excluded() {
    use std::collections::HashMap;
    // axis 1 has only one value, so t_idx=1 is missing.
    let col_data_x = vec![2.0, 8.0];
    let col_data_obj = vec![5.0];
    let cols: Vec<Option<&[f64]>> =
        vec![Some(col_data_x.as_slice()), Some(col_data_obj.as_slice())];
    let col_ranges = vec![(0.0_f64, 10.0_f64), (0.0_f64, 10.0_f64)];
    let all_names = vec!["x".to_string(), "obj".to_string()];
    let mut brush_ranges: HashMap<String, Option<(f32, f32)>> = HashMap::new();
    brush_ranges.insert("obj".to_string(), Some((0.0, 1.0)));
    // t_idx=1 is missing the obj value -> fails since the brush is active.
    assert!(!trial_passes_brushes(
        1,
        &brush_ranges,
        &cols,
        &col_ranges,
        &all_names
    ));
    for (cols, expected) in [
        (vec![Some(col_data_x.as_slice())], vec![]),
        (vec![Some(col_data_x.as_slice()), None], vec![]),
        (vec![Some(col_data_x.as_slice()), Some(&[][..])], vec![]),
        (cols, vec![10]),
    ] {
        assert!(!trial_passes_brushes(
            1,
            &brush_ranges,
            &cols,
            &col_ranges,
            &all_names
        ));
        assert_eq!(
            filter_trials_by_brushes(&[10, 20], &brush_ranges, &cols, &col_ranges, &all_names),
            expected
        );
    }
}

#[test]
fn visible_axis_indices_default_all_visible() {
    use std::collections::HashMap;
    let names = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    let mut vis = HashMap::new(); // unregistered = all visible
    assert_eq!(visible_axis_indices(&names, &vis), vec![0, 1, 2]);
    vis.insert("b".to_string(), false);
    assert_eq!(visible_axis_indices(&names, &vis), vec![0, 2]);
    vis.insert("a".to_string(), false);
    vis.insert("c".to_string(), false);
    assert!(visible_axis_indices(&names, &vis).is_empty());
}

#[test]
fn feasible_color_range_excludes_infeasible_outliers() {
    use tdashboard_analysis::dataframe::Feasibility;
    // The infeasible solution (idx 3) has an outlier value of 1000.0, but
    // the range is computed from feasible solutions only.
    let col = [1.0, 2.0, 3.0, 1000.0];
    let feas_col = [1.0, 1.0, 1.0, 0.0];
    let feas = Feasibility::from_column(Some(&feas_col));
    let (mn, mx) = feasible_color_range(&col, feas, (0.0, 9999.0));
    assert_eq!(mn, 1.0);
    assert_eq!(mx, 3.0);
    let feas = Feasibility::from_column(None);
    let (mn, mx) = feasible_color_range(&col, feas, (0.0, 9999.0));
    assert_eq!(mn, 1.0);
    assert_eq!(mx, 1000.0);
    let col = [1.0, 2.0, 3.0];
    let feas_col = [0.0, 0.0, 0.0];
    let feas = Feasibility::from_column(Some(&feas_col));
    let range = feasible_color_range(&col, feas, (-5.0, 5.0));
    assert_eq!(range, (-5.0, 5.0));
    let col = [1.0, f64::NAN, f64::INFINITY, 4.0];
    let feas_col = [1.0, 1.0, 1.0, 1.0];
    let feas = Feasibility::from_column(Some(&feas_col));
    let (mn, mx) = feasible_color_range(&col, feas, (0.0, 0.0));
    assert_eq!(mn, 1.0);
    assert_eq!(mx, 4.0);
}
