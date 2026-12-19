use std::collections::BTreeSet;

use super::*;
use egui::{pos2, vec2, Event, Modifiers, PointerButton, Pos2};

fn pointer_button(button: PointerButton, pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn press_g(modifiers: Modifiers) -> Event {
    press_key(
        egui::Key::G,
        Modifiers::CTRL | Modifiers::COMMAND | modifiers,
    )
}

fn press_key(key: egui::Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

fn text_position(output: &egui::FullOutput, label: &str) -> Pos2 {
    output
        .shapes
        .iter()
        .rev()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.text() == label => {
                Some(text.pos + text.galley.rect.center().to_vec2())
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("Missing text {label}"))
}

fn canvas_frames() -> impl FnMut(&mut LayoutState, Vec<Event>) -> egui::FullOutput {
    canvas_frames_with(AppState::new(), HashMap::new())
}

fn canvas_frames_with(
    mut app: AppState,
    mut item_widgets: HashMap<u64, WidgetStates>,
) -> impl FnMut(&mut LayoutState, Vec<Event>) -> egui::FullOutput {
    let ctx = egui::Context::default();
    let mut widgets = WidgetStates::default();
    let (tx, _rx) = mpsc::sync_channel(1);
    move |layout, events: Vec<Event>| {
        let modifiers = events
            .iter()
            .find_map(|event| match event {
                Event::PointerButton { modifiers, .. } | Event::Key { modifiers, .. } => {
                    Some(*modifiers)
                }
                _ => None,
            })
            .unwrap_or_default();
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 650.0))),
                modifiers,
                events,
                ..Default::default()
            },
            |ui| show_canvas_view(ui, &mut app, layout, &mut widgets, &mut item_widgets, &tx),
        )
    }
}

#[test]
fn canvas_draws_a_widget_again_when_panned_into_view() {
    let mut frame = canvas_frames();
    let mut layout = LayoutState::default();
    layout
        .canvas
        .add(PanelItem::TrialTable, 1_000.0, 50.0, 200.0, 150.0);
    let has_table = |output: egui::FullOutput| {
        output.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text() == "Trial Table")
        })
    };
    assert!(!has_table(frame(&mut layout, vec![])));
    layout.canvas.pan_x = -900.0;
    frame(&mut layout, vec![]);
    assert!(has_table(frame(&mut layout, vec![])));
    layout.canvas.pan_x = 0.0;
    assert!(!has_table(frame(&mut layout, vec![])));
    layout.canvas.pan_x = -900.0;
    assert!(has_table(frame(&mut layout, vec![])));
}

#[test]
fn placed_chart_shows_the_requirement_until_a_compatible_study_is_selected() {
    use crate::state::app_state::{Direction, StudyContext, StudyMeta, TrialRow};
    use crate::state::layout_state::ChartId;

    let mut app = AppState::new();
    let mut layout = LayoutState::default();
    let mut widgets = WidgetStates::default();
    let mut item_widgets = HashMap::new();
    let ctx = egui::Context::default();
    let (tx, _rx) = mpsc::sync_channel(1);
    let item = PanelItem::Chart(ChartId::ParetoScatter3D);
    let id = layout.canvas.add(item.clone(), 70.0, 75.0, 520.0, 320.0);
    let bounds = layout.canvas.items[0].rect();
    let input = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 650.0))),
        ..Default::default()
    };
    let has_text = |output: &egui::FullOutput, label: &str| {
        output.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text() == label)
        })
    };
    const REASON: &str = "Requires at least 3 objectives.";

    for count in [3, 1, 3] {
        app.current_study = Some(StudyContext::from_rows_for_test(
            StudyMeta {
                study_id: count as u32,
                name: format!("Study {count}"),
                directions: vec![Direction::Minimize; count],
                objective_names: (0..count).map(|i| format!("Objective {i}")).collect(),
                completed_trials: 1,
                param_names: vec![],
                param_bounds: Default::default(),
            },
            vec![TrialRow {
                objectives: vec![1.0; count],
                ..Default::default()
            }],
        ));
        let mut render = || {
            ctx.run_ui(input(), |ui| {
                show_canvas_view(
                    ui,
                    &mut app,
                    &mut layout,
                    &mut widgets,
                    &mut item_widgets,
                    &tx,
                );
            })
        };
        render();
        let output = render();
        assert!(has_text(&output, item.label()));
        assert_eq!(has_text(&output, "Z:"), count == 3);
        assert_eq!(has_text(&output, REASON), count == 1);
        assert_eq!(
            output.shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::Shape::Rect(shape) if shape.rect == bounds
                    && shape.fill == crate::theme::WIDGET_TILE_DISABLED_BG())
            }),
            count == 1,
        );
        assert_eq!(layout.canvas.items.len(), 1);
        assert_eq!(layout.canvas.items[0].id, id);
        assert_eq!(layout.canvas.items[0].rect(), bounds);

        if count == 1 {
            widgets.maximized_item = Some((item.clone(), id));
            let mut render_modal = || {
                ctx.run_ui(input(), |ui| {
                    crate::ui::chart_cell::show_maximized_modal(
                        ui.ctx(),
                        &mut app,
                        &mut widgets,
                        &mut layout.canvas,
                        &mut item_widgets,
                        &tx,
                    );
                })
            };
            render_modal();
            let output = render_modal();
            assert!(has_text(&output, REASON));
            assert!(!has_text(&output, "Z:"));
            widgets.maximized_item = None;
        }
    }
}

#[test]
fn moving_a_widget_paints_it_at_the_new_position_in_the_same_frame() {
    let mut frame = canvas_frames();
    let mut layout = LayoutState::default();
    layout
        .canvas
        .add(PanelItem::TrialTable, 70.0, 75.0, 210.0, 200.0);
    frame(&mut layout, vec![]);
    let before = text_position(&frame(&mut layout, vec![]), "Trial Table");
    frame(
        &mut layout,
        vec![pointer_button(PointerButton::Primary, before, true)],
    );
    let delta = vec2(35.0, 12.0);
    let dragged = frame(&mut layout, vec![Event::PointerMoved(before + delta)]);
    assert_eq!(layout.canvas.items[0].rect().min, pos2(105.0, 87.0));
    assert!((text_position(&dragged, "Trial Table") - before - delta).length() < 0.01);
}

#[test]
fn brushing_filters_only_tables_in_the_same_canvas_group() {
    use crate::state::app_state::{Direction, StudyContext, StudyMeta, TrialRow};
    use crate::state::layout_state::ChartId;

    let mut layout = LayoutState::default();
    let canvas = &mut layout.canvas;
    let chart = canvas.add(
        PanelItem::Chart(ChartId::ParallelCoordinates),
        30.0,
        40.0,
        350.0,
        220.0,
    );
    let linked_table = canvas.add(PanelItem::TrialTable, 30.0, 310.0, 310.0, 200.0);
    let other_table = canvas.add(PanelItem::TrialTable, 420.0, 40.0, 310.0, 200.0);
    let other_peer = canvas.add(
        PanelItem::Chart(ChartId::ParallelCoordinates),
        420.0,
        265.0,
        310.0,
        140.0,
    );
    let standalone = canvas.add(PanelItem::TrialTable, 420.0, 430.0, 310.0, 200.0);
    canvas.select_item(other_table);
    canvas.toggle_item_selection(other_peer);
    canvas.group_selection();
    canvas.select_item(chart);
    canvas.toggle_item_selection(linked_table);
    canvas.group_selection();

    let meta = StudyMeta {
        study_id: 0,
        name: "Brushing fixture".into(),
        directions: vec![Direction::Minimize],
        completed_trials: 2,
        param_names: vec!["x".into()],
        objective_names: vec!["y".into()],
        param_bounds: Default::default(),
    };
    let trials = [(20, 104), (35, 109)]
        .into_iter()
        .map(|(trial_id, trial_number)| TrialRow {
            trial_id,
            trial_number,
            params: HashMap::from([("x".into(), f64::from(trial_id))]),
            objectives: vec![f64::from(trial_id)],
            pareto_rank: 0,
            cluster_id: None,
        })
        .collect();
    let mut app = AppState::new();
    app.current_study = Some(StudyContext::from_rows_for_test(meta, trials));
    let mut brushing_widget = WidgetStates::default();
    brushing_widget.parallel_coords.pending_selection =
        Some(crate::state::filter::TrialSelectionChange::Select(vec![20]));
    let mut frame = canvas_frames_with(app, HashMap::from([(chart, brushing_widget)]));
    frame(&mut layout, vec![]);
    let output = frame(&mut layout, vec![]);
    let count = |label| {
        output.shapes.iter().filter(|shape| {
            matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text() == label)
        }).count()
    };
    assert_eq!(count("104"), 3);
    assert_eq!(count("109"), 2);

    let canvas = &mut layout.canvas;
    canvas.toggle_item_selection(linked_table);
    canvas.remove_selection_from_group();
    assert!(canvas
        .trial_selection(linked_table)
        .unwrap()
        .filter()
        .is_none());
    assert!(canvas
        .trial_selection(other_table)
        .unwrap()
        .filter()
        .is_none());
    assert!(canvas
        .trial_selection(standalone)
        .unwrap()
        .filter()
        .is_none());
    assert_eq!(
        canvas.trial_selection(chart).unwrap().filter().unwrap(),
        &std::collections::HashSet::from([20])
    );
}

#[test]
fn group_tab_toggles_filter_sharing_and_restores_selection_history() {
    use crate::state::filter::{FilterMarks, TrialSelectionChange};

    let mut frame = canvas_frames();
    let mut layout = LayoutState::default();
    let first = layout
        .canvas
        .add(PanelItem::TrialTable, 80.0, 80.0, 200.0, 170.0);
    let second = layout
        .canvas
        .add(PanelItem::TrialTable, 320.0, 80.0, 200.0, 170.0);
    layout.canvas.select_item(first);
    layout.canvas.toggle_item_selection(second);
    layout.canvas.group_selection();
    let selection = layout.canvas.trial_selection_mut(first).unwrap();
    selection.update(
        first,
        TrialSelectionChange::Select(vec![1, 2]),
        FilterMarks::Region,
    );
    selection.update(
        second,
        TrialSelectionChange::Select(vec![2]),
        FilterMarks::Region,
    );

    let output = frame(&mut layout, vec![]);
    let group_name = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.text() == "Group 1" => Some(text),
            _ => None,
        })
        .unwrap();
    let filter_icon = group_name.pos
        + vec2(
            group_name.galley.size().x + 19.0,
            group_name.galley.size().y / 2.0,
        );
    let mut click = |layout: &mut LayoutState, pos| {
        frame(layout, vec![Event::PointerMoved(pos)]);
        frame(
            layout,
            vec![pointer_button(PointerButton::Primary, pos, true)],
        );
        frame(
            layout,
            vec![pointer_button(PointerButton::Primary, pos, false)],
        );
        frame(layout, vec![])
    };

    let menu = click(&mut layout, filter_icon);
    let menu = click(&mut layout, text_position(&menu, "Share Filters"));
    assert!(!layout.canvas.shares_filters(first));
    assert!(layout
        .canvas
        .trial_selection(first)
        .unwrap()
        .filter()
        .is_none());
    assert!(layout
        .canvas
        .trial_selection(second)
        .unwrap()
        .filter()
        .is_none());
    layout.canvas.trial_selection_mut(second).unwrap().update(
        second,
        TrialSelectionChange::Select(vec![3]),
        FilterMarks::Region,
    );

    let menu = click(&mut layout, text_position(&menu, "Clear Selection"));
    let menu = click(&mut layout, text_position(&menu, "Share Filters"));
    assert!(layout.canvas.shares_filters(first));
    assert_eq!(
        layout
            .canvas
            .trial_selection(second)
            .unwrap()
            .filter()
            .unwrap(),
        &std::collections::HashSet::from([2])
    );
    click(&mut layout, text_position(&menu, "Undo"));
    assert_eq!(
        layout
            .canvas
            .trial_selection(second)
            .unwrap()
            .filter()
            .unwrap(),
        &std::collections::HashSet::from([1, 2])
    );

    layout.canvas.group_for_mut(first).unwrap().share_filters = false;
    assert_eq!(
        layout
            .canvas
            .trial_selection(second)
            .unwrap()
            .filter()
            .unwrap(),
        &std::collections::HashSet::from([3])
    );
}

#[test]
fn narrow_widget_title_bar_keeps_selection_and_actions_accessible() {
    use crate::state::app_state::{Direction, StudyContext, StudyMeta, TrialRow};
    use crate::state::filter::{FilterMarks, TrialSelectionChange};
    use crate::state::layout_state::ChartId;

    let mut app = AppState::new();
    app.current_study = Some(StudyContext::from_rows_for_test(
        StudyMeta {
            study_id: 0,
            name: "Selection menu fixture".into(),
            directions: vec![Direction::Minimize],
            completed_trials: 1,
            objective_names: vec!["y".into()],
            param_names: vec![],
            param_bounds: Default::default(),
        },
        vec![TrialRow {
            trial_id: 20,
            trial_number: 0,
            params: HashMap::new(),
            objectives: vec![2.0],
            pareto_rank: 0,
            cluster_id: None,
        }],
    ));
    let mut layout = LayoutState::default();
    let chart = layout.canvas.add(
        PanelItem::Chart(ChartId::OptimizationHistory),
        80.0,
        80.0,
        MIN_W,
        DEFAULT_H,
    );
    layout.canvas.trial_selection_mut(chart).unwrap().update(
        chart,
        TrialSelectionChange::Select(vec![20]),
        FilterMarks::Region,
    );

    let mut frame = canvas_frames_with(app, HashMap::new());
    frame(&mut layout, vec![]);
    let output = frame(&mut layout, vec![]);
    let selection = text_position(&output, "Selection");
    let actions = text_position(&output, "Actions");
    let close = text_position(&output, "×");
    assert!(selection.x < actions.x && actions.x < close.x);
    assert!(egui::Rect::from_min_size(pos2(80.0, 80.0), vec2(MIN_W, 32.0)).contains(selection));
    assert!(!output.shapes.iter().any(|shape| {
        matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text() == "Rectangle")
    }));

    let mut click = |layout: &mut LayoutState, pos| {
        frame(layout, vec![Event::PointerMoved(pos)]);
        frame(
            layout,
            vec![pointer_button(PointerButton::Primary, pos, true)],
        );
        frame(
            layout,
            vec![pointer_button(PointerButton::Primary, pos, false)],
        );
        frame(layout, vec![])
    };
    let menu = click(&mut layout, selection);
    text_position(&menu, "Rectangle");
    text_position(&menu, "Lasso");
    text_position(&menu, "Undo");
    text_position(&menu, "Redo");
    click(&mut layout, text_position(&menu, "Clear Selection"));
    assert!(layout
        .canvas
        .trial_selection(chart)
        .unwrap()
        .filter()
        .is_none());

    let menu = click(&mut layout, actions);
    text_position(&menu, "Save as PNG");
    text_position(&menu, "Copy image to clipboard");
}

fn assert_selection_gradient(output: &egui::FullOutput, rect: egui::Rect, color: egui::Color32) {
    assert!(output.shapes.iter().any(|clipped| {
        if let egui::Shape::Mesh(mesh) = &clipped.shape {
            mesh.vertices
                .iter()
                .any(|vertex| vertex.color == color && rect.expand(0.01).contains(vertex.pos))
                && mesh.vertices.iter().any(|vertex| {
                    vertex.color == egui::Color32::TRANSPARENT
                        && vertex.pos.x < rect.left()
                        && clipped.clip_rect.contains(vertex.pos)
                })
        } else {
            false
        }
    }));
}

#[test]
fn canvas_widget_title_bar_follows_the_frame_corners() {
    let mut frame = canvas_frames();
    let mut layout = LayoutState::default();
    layout
        .canvas
        .add(PanelItem::TrialTable, 100.0, 80.0, 200.0, 170.0);
    let item_rect = layout.canvas.items[0].rect();
    frame(&mut layout, vec![]);
    let output = frame(&mut layout, vec![]);
    let mut rectangles = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) => Some(shape),
            _ => None,
        });
    let border = rectangles
        .clone()
        .find(|shape| shape.rect == item_rect && !shape.stroke.is_empty())
        .expect("Missing widget border");
    let title_bar = rectangles
        .find(|shape| {
            shape.rect.min == item_rect.min
                && shape.rect.right() == item_rect.right()
                && shape.rect.bottom() < item_rect.bottom()
        })
        .expect("Missing title bar");

    let radius = border.corner_radius.nw;
    assert!(radius > 0);
    assert_eq!(border.corner_radius, egui::CornerRadius::same(radius));
    assert_eq!(
        title_bar.corner_radius,
        egui::CornerRadius {
            nw: radius,
            ne: radius,
            ..egui::CornerRadius::ZERO
        }
    );
}

#[test]
fn canvas_wheel_zooms_around_the_pointer_on_the_background() {
    let mut frame = canvas_frames();
    let mut layout = LayoutState::default();
    layout.canvas.pan_x = 40.0;
    layout.canvas.pan_y = 35.0;
    layout.canvas.zoom = 0.75;
    let pointer = pos2(410.0, 315.0);
    let world_at_pointer = |layout: &LayoutState| {
        (pointer - vec2(layout.canvas.pan_x, layout.canvas.pan_y)).to_vec2() / layout.canvas.zoom
    };
    let wheel = |y, modifiers| Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, y),
        phase: egui::TouchPhase::Move,
        modifiers,
    };
    frame(&mut layout, vec![]);
    frame(&mut layout, vec![Event::PointerMoved(pointer)]);
    let anchor = world_at_pointer(&layout);
    for (amount, modifiers) in [
        (6.0, Modifiers::NONE),
        (-6.0, Modifiers::NONE),
        (6.0, Modifiers::CTRL | Modifiers::COMMAND),
    ] {
        let before = layout.canvas.zoom;
        frame(&mut layout, vec![wheel(amount, modifiers)]);
        assert!((layout.canvas.zoom - before) * amount > 0.0);
        assert!((world_at_pointer(&layout) - anchor).length() < 0.01);
    }

    layout.canvas.add(
        PanelItem::TrialTable,
        anchor.x - 90.0,
        anchor.y - 75.0,
        180.0,
        150.0,
    );
    frame(&mut layout, vec![]);
    frame(&mut layout, vec![]);
    let zoom = layout.canvas.zoom;
    frame(&mut layout, vec![wheel(6.0, Modifiers::NONE)]);
    assert_eq!(layout.canvas.zoom, zoom);
}

#[test]
fn canvas_groups_marquee_selection_via_shortcut_and_context_menu() {
    let mut frame = canvas_frames();
    let mut layout = LayoutState::default();
    layout.canvas.pan_x = 40.0;
    layout.canvas.pan_y = 35.0;
    layout.canvas.zoom = 0.75;
    let first = layout
        .canvas
        .add(PanelItem::TrialTable, 100.0, 80.0, 200.0, 170.0);
    let second = layout
        .canvas
        .add(PanelItem::TrialTable, 380.0, 100.0, 200.0, 170.0);
    let third = layout
        .canvas
        .add(PanelItem::TrialTable, 720.0, 100.0, 200.0, 170.0);

    let primary = PointerButton::Primary;
    let secondary = PointerButton::Secondary;
    let start = pos2(85.0, 80.0);
    let end = pos2(350.0, 180.0);
    frame(&mut layout, vec![]);
    frame(&mut layout, vec![pointer_button(primary, start, true)]);
    frame(&mut layout, vec![Event::PointerMoved(end)]);
    frame(&mut layout, vec![pointer_button(primary, end, false)]);
    assert!(layout.canvas.is_selected(first));
    assert!(layout.canvas.is_selected(second));
    assert!(!layout.canvas.is_selected(third));
    assert_eq!((layout.canvas.pan_x, layout.canvas.pan_y), (40.0, 35.0));
    let output = frame(&mut layout, vec![]);
    let first_rect = egui::Rect::from_min_size(pos2(115.0, 95.0), vec2(150.0, 127.5));
    assert_selection_gradient(&output, first_rect, crate::theme::ACCENT_BLUE());

    frame(&mut layout, vec![press_g(Modifiers::SHIFT)]);
    assert!(layout.canvas.groups().is_empty());
    frame(&mut layout, vec![press_g(Modifiers::NONE)]);
    assert_eq!(
        layout.canvas.groups()[0].members,
        BTreeSet::from([first, second])
    );

    let bar = pos2(140.0, 104.0);
    let moved_bar = bar + vec2(30.0, 15.0);
    frame(&mut layout, vec![pointer_button(primary, bar, true)]);
    frame(&mut layout, vec![Event::PointerMoved(moved_bar)]);
    frame(&mut layout, vec![pointer_button(primary, moved_bar, false)]);
    assert_eq!(
        (layout.canvas.items[0].x, layout.canvas.items[0].y),
        (140.0, 100.0)
    );
    assert_eq!(
        (layout.canvas.items[1].x, layout.canvas.items[1].y),
        (380.0, 100.0)
    );

    let gap = pos2(310.0, 165.0);
    let group_delta = vec2(30.0, 15.0);
    let moved_gap = gap + group_delta;
    let output = frame(&mut layout, vec![pointer_button(primary, gap, true)]);
    assert!(output.shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Rect(rect)
            if rect.rect.contains(gap) && (1..255).contains(&rect.fill.a()) && rect.fill.r() > rect.fill.b())
    }));
    frame(&mut layout, vec![Event::PointerMoved(moved_gap)]);
    frame(&mut layout, vec![pointer_button(primary, moved_gap, false)]);
    assert_eq!(
        (layout.canvas.items[0].x, layout.canvas.items[0].y),
        (180.0, 120.0)
    );
    assert_eq!(
        (layout.canvas.items[1].x, layout.canvas.items[1].y),
        (420.0, 120.0)
    );
    assert_eq!(
        (layout.canvas.items[2].x, layout.canvas.items[2].y),
        (720.0, 100.0)
    );

    let background = pos2(500.0, 295.0);
    frame(&mut layout, vec![pointer_button(primary, background, true)]);
    frame(
        &mut layout,
        vec![pointer_button(primary, background, false)],
    );
    assert!(!layout.canvas.is_selected(first));
    frame(&mut layout, vec![pointer_button(primary, moved_gap, true)]);
    frame(&mut layout, vec![pointer_button(primary, moved_gap, false)]);
    assert!(layout.canvas.is_selected(first));
    assert!(layout.canvas.is_selected(second));
    frame(&mut layout, vec![press_g(Modifiers::SHIFT)]);
    assert!(layout.canvas.groups().is_empty());

    let moved_bar = moved_bar + group_delta;
    frame(
        &mut layout,
        vec![pointer_button(secondary, moved_bar, true)],
    );
    frame(
        &mut layout,
        vec![pointer_button(secondary, moved_bar, false)],
    );
    let menu = frame(&mut layout, vec![]);
    let group = text_position(&menu, "Group Widgets");
    frame(&mut layout, vec![pointer_button(primary, group, true)]);
    frame(&mut layout, vec![pointer_button(primary, group, false)]);
    assert_eq!(
        layout.canvas.groups()[0].members,
        BTreeSet::from([first, second])
    );

    let output = frame(&mut layout, vec![]);
    let title = text_position(&output, "Group 1");
    assert!(title.x < moved_gap.x && title.y < moved_bar.y);
    frame(&mut layout, vec![pointer_button(secondary, title, true)]);
    frame(&mut layout, vec![pointer_button(secondary, title, false)]);
    let menu = frame(&mut layout, vec![]);
    let rename = text_position(&menu, "Rename Group…");
    frame(&mut layout, vec![pointer_button(primary, rename, true)]);
    frame(&mut layout, vec![pointer_button(primary, rename, false)]);
    frame(&mut layout, vec![]);
    frame(&mut layout, vec![Event::Text("Study Comparison".into())]);
    frame(
        &mut layout,
        vec![press_key(egui::Key::Enter, Modifiers::NONE)],
    );
    assert_eq!(
        layout.canvas.group_for(first).unwrap().name,
        "Study Comparison"
    );
    let output = frame(&mut layout, vec![]);
    let title = text_position(&output, "Study Comparison");
    assert!(title.x < moved_gap.x && title.y < moved_bar.y);

    layout.canvas.set_group_color(first, Some([142, 94, 68]));
    frame(&mut layout, vec![Event::PointerMoved(moved_gap)]);
    frame(
        &mut layout,
        vec![pointer_button(secondary, moved_gap, true)],
    );
    frame(
        &mut layout,
        vec![pointer_button(secondary, moved_gap, false)],
    );
    let menu = frame(&mut layout, vec![]);
    let color_menu = text_position(&menu, "Background Color");
    frame(&mut layout, vec![Event::PointerMoved(color_menu)]);
    let picker = frame(&mut layout, vec![]);
    let red = text_position(&picker, "R ");
    frame(&mut layout, vec![pointer_button(primary, red, true)]);
    frame(&mut layout, vec![pointer_button(primary, red, false)]);
    frame(&mut layout, vec![Event::Text("80".into())]);
    frame(
        &mut layout,
        vec![press_key(egui::Key::Enter, Modifiers::NONE)],
    );
    assert_eq!(
        layout.canvas.group_for(first).unwrap().color,
        Some([80, 94, 68])
    );
    frame(
        &mut layout,
        vec![press_key(egui::Key::Escape, Modifiers::NONE)],
    );

    let output = frame(&mut layout, vec![]);
    let group_rect = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect)
                if rect.rect.contains(moved_gap)
                    && (1..255).contains(&rect.fill.a())
                    && rect.fill.g() > rect.fill.r() =>
            {
                Some(rect.rect)
            }
            _ => None,
        })
        .expect("The tint uses the group's chosen color");
    let pastel_color = egui::Color32::from_rgb(80, 94, 68).lerp_to_gamma(egui::Color32::WHITE, 0.4);
    assert_selection_gradient(&output, group_rect, pastel_color);

    frame(&mut layout, vec![Event::PointerMoved(moved_gap)]);
    frame(
        &mut layout,
        vec![pointer_button(secondary, moved_gap, true)],
    );
    frame(
        &mut layout,
        vec![pointer_button(secondary, moved_gap, false)],
    );
    let menu = frame(&mut layout, vec![]);
    let ungroup = text_position(&menu, "Ungroup Widgets");
    frame(&mut layout, vec![pointer_button(primary, ungroup, true)]);
    frame(&mut layout, vec![pointer_button(primary, ungroup, false)]);
    assert!(layout.canvas.groups().is_empty());

    for button in [secondary, PointerButton::Middle] {
        let destination = background + vec2(10.0, 15.0);
        frame(&mut layout, vec![pointer_button(button, background, true)]);
        frame(&mut layout, vec![Event::PointerMoved(destination)]);
        frame(
            &mut layout,
            vec![pointer_button(button, destination, false)],
        );
    }
    assert_eq!((layout.canvas.pan_x, layout.canvas.pan_y), (60.0, 65.0));
}

#[test]
fn delete_dissolves_only_selected_groups_and_keeps_the_widgets() {
    let mut frame = canvas_frames();
    let mut layout = LayoutState::default();
    let canvas = &mut layout.canvas;
    let a = canvas.add(PanelItem::TrialTable, 100., 100., 180., 150.);
    let b = canvas.add(PanelItem::TrialTable, 350., 100., 180., 150.);
    let c = canvas.add(PanelItem::TrialTable, 100., 350., 180., 150.);
    let d = canvas.add(PanelItem::TrialTable, 350., 350., 180., 150.);
    for (first, second) in [(a, b), (c, d)] {
        canvas.select_item(first);
        canvas.toggle_item_selection(second);
        canvas.group_selection();
    }
    canvas.select_item(c);
    let delete = || press_key(egui::Key::Delete, Modifiers::NONE);
    frame(&mut layout, vec![]);
    frame(&mut layout, vec![delete()]);
    assert_eq!(layout.canvas.groups().len(), 2);
    let title = pos2(120., 87.);
    frame(&mut layout, vec![Event::PointerMoved(title)]);
    for pressed in [true, false] {
        frame(
            &mut layout,
            vec![pointer_button(PointerButton::Primary, title, pressed)],
        );
    }
    assert!(layout.canvas.is_group_selected(a));
    layout.canvas.toggle_item_selection(c);
    frame(&mut layout, vec![delete()]);
    assert!(layout.canvas.group_for(a).is_none());
    assert!(layout.canvas.group_for(c).is_some());
    assert_eq!(layout.canvas.items.len(), 4);
}

#[test]
fn canvas_groups_add_and_detach_widgets_via_context_menu() {
    fn click(
        frame: &mut impl FnMut(&mut LayoutState, Vec<Event>) -> egui::FullOutput,
        layout: &mut LayoutState,
        button: PointerButton,
        position: Pos2,
        modifiers: Modifiers,
    ) -> egui::FullOutput {
        let pointer = |pressed| Event::PointerButton {
            button,
            pos: position,
            pressed,
            modifiers,
        };
        frame(layout, vec![Event::PointerMoved(position)]);
        frame(layout, vec![pointer(true)]);
        frame(layout, vec![pointer(false)]);
        frame(layout, vec![])
    }

    let mut frame = canvas_frames();
    let mut layout = LayoutState::default();
    let first = layout
        .canvas
        .add(PanelItem::TrialTable, 100.0, 100.0, 180.0, 150.0);
    let second = layout
        .canvas
        .add(PanelItem::TrialTable, 350.0, 100.0, 180.0, 150.0);
    let third = layout
        .canvas
        .add(PanelItem::TrialTable, 100.0, 350.0, 180.0, 150.0);
    layout.canvas.select_in_rect(egui::Rect::from_min_max(
        pos2(95.0, 95.0),
        pos2(540.0, 260.0),
    ));
    layout.canvas.group_selection();
    layout.canvas.rename_group(first, "Trends");
    layout.canvas.set_group_color(first, Some([115, 145, 114]));
    layout.canvas.clear_selection();

    frame(&mut layout, vec![]);
    let group_title = pos2(120.0, 87.0);
    let third_title = pos2(125.0, 365.0);
    click(
        &mut frame,
        &mut layout,
        PointerButton::Primary,
        group_title,
        Modifiers::NONE,
    );
    assert!(!layout.canvas.can_add_selection_to_group());
    click(
        &mut frame,
        &mut layout,
        PointerButton::Primary,
        third_title,
        Modifiers::SHIFT,
    );
    assert!(layout.canvas.is_group_selected(first));
    assert!(layout.canvas.is_widget_selected(third));
    let menu = click(
        &mut frame,
        &mut layout,
        PointerButton::Secondary,
        group_title,
        Modifiers::NONE,
    );
    let add = text_position(&menu, "Add to Group");
    click(
        &mut frame,
        &mut layout,
        PointerButton::Primary,
        add,
        Modifiers::NONE,
    );

    let group = layout.canvas.group_for(third).unwrap();
    assert_eq!(group.members, BTreeSet::from([first, second, third]));
    assert_eq!(group.name, "Trends");
    assert_eq!(group.color, Some([115, 145, 114]));

    for (widget, title) in [(second, pos2(375.0, 115.0)), (third, third_title)] {
        click(
            &mut frame,
            &mut layout,
            PointerButton::Primary,
            group_title,
            Modifiers::NONE,
        );
        assert!(!layout.canvas.can_remove_selection_from_group());
        click(
            &mut frame,
            &mut layout,
            PointerButton::Primary,
            title,
            Modifiers::SHIFT,
        );
        assert!(layout.canvas.is_group_selected(first));
        assert!(layout.canvas.is_widget_selected(widget));
        let menu = click(
            &mut frame,
            &mut layout,
            PointerButton::Secondary,
            title,
            Modifiers::NONE,
        );
        let remove = text_position(&menu, "Remove from Group");
        click(
            &mut frame,
            &mut layout,
            PointerButton::Primary,
            remove,
            Modifiers::NONE,
        );
        assert!(layout.canvas.group_for(widget).is_none());
    }

    let group = layout.canvas.group_for(first).unwrap();
    assert_eq!(group.members, BTreeSet::from([first]));
    assert_eq!(group.name, "Trends");
    assert_eq!(group.color, Some([115, 145, 114]));
    assert_eq!(
        (layout.canvas.items[1].x, layout.canvas.items[1].y),
        (350.0, 100.0)
    );
    assert_eq!(
        (layout.canvas.items[2].x, layout.canvas.items[2].y),
        (100.0, 350.0)
    );
}
