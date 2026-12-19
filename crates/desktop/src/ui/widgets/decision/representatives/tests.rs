use super::*;
use crate::app::{analysis_job, message_handler::MessageHandler, poll_chart::poll_chart_work};
use crate::state::filter::{FilterMarks, TrialSelectionChange};
use crate::state::layout_state::ChartId;
use crate::ui::chart::render_chart::render_chart;
use crate::ui::widget_states::WidgetStates;
use egui::{Event, PointerButton, Pos2, RawInput, Rect, Shape};

fn click_returning_preview(
    ctx: &egui::Context,
    widgets: &mut WidgetStates,
    state: &mut AppState,
    chart: &ChartId,
    selection: &mut TrialSelection,
    label: &str,
) -> egui::FullOutput {
    let mut frame = |events| {
        ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900., 600.))),
                events,
                ..Default::default()
            },
            |ui| render_chart(ui, state, widgets, chart, selection, 3),
        )
    };
    frame(vec![]);
    let preview = frame(vec![]);
    let pos = preview
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            Shape::Text(t) if t.galley.text() == label => {
                Some(t.pos + t.galley.rect.center().to_vec2())
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("Missing {label}"));
    for pressed in [true, false] {
        frame(vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            },
        ]);
    }
    preview
}

fn finish_preview(state: &mut AppState, widgets: &mut WidgetStates, chart: &ChartId) {
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    poll_chart_work(state, widgets, chart, &tx);
    let message = rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap();
    MessageHandler::handle(
        message,
        state,
        widgets,
        &mut false,
        &mut None,
        &mut Default::default(),
    );
}

#[test]
fn preview_preserves_filters_and_apply_replaces_them_in_one_undoable_step() {
    let (mut state, _, _) = analysis_job::tests::state(true);
    state.toggle_pinned_trial(90).unwrap();
    let mut selection = TrialSelection::default();
    for (member, ids) in [(1, vec![91, 92, 93]), (2, vec![92, 93, 94])] {
        selection.update(
            member,
            TrialSelectionChange::Select(ids),
            FilterMarks::Region,
        );
    }
    let original = selection.filters.clone();
    let ctx = egui::Context::default();
    let mut widgets = WidgetStates::default();
    widgets.representatives.settings.population = Population::Selected;
    widgets.representatives.settings.additional = 1;
    click_returning_preview(
        &ctx,
        &mut widgets,
        &mut state,
        &ChartId::RepresentativeSelection2D,
        &mut selection,
        "Preview",
    );
    finish_preview(
        &mut state,
        &mut widgets,
        &ChartId::RepresentativeSelection2D,
    );
    assert_eq!(selection.filters, original);
    click_returning_preview(
        &ctx,
        &mut widgets,
        &mut state,
        &ChartId::RepresentativeSelection2D,
        &mut selection,
        "Apply",
    );
    assert_eq!(selection.filter(), Some(&HashSet::from([90, 93])));
    assert_eq!(state.pinned_trials, [90]);
    selection.undo();
    assert_eq!(selection.filters, original);
    assert_eq!(selection.filter(), Some(&HashSet::from([92, 93])));
    selection.redo();
    assert_eq!(selection.filter(), Some(&HashSet::from([90, 93])));
}

#[test]
fn multi_objective_preview_shows_additions_and_pins_on_the_pareto_plot() {
    let mut state = analysis_job::tests::importance_multi_state(false);
    {
        let study = state.current_study.as_mut().unwrap();
        let input = study.view.input().unwrap();
        let mut session = state
            .journal_studies
            .as_ref()
            .unwrap()
            .analysis
            .borrow_mut();
        let front = session.pareto(input.clone()).unwrap();
        study.view = crate::state::app_state::StudyView::from_projection(
            session.project(input.clone()),
            input,
            Some(front),
        );
    }
    state.toggle_pinned_trial(91).unwrap();
    for chart in [
        ChartId::RepresentativeSelection2D,
        ChartId::RepresentativeSelection3D,
    ] {
        let ctx = egui::Context::default();
        let mut widgets = WidgetStates::default();
        let mut selection = TrialSelection::default();
        widgets.representatives.settings.additional = 1;
        click_returning_preview(
            &ctx,
            &mut widgets,
            &mut state,
            &chart,
            &mut selection,
            "Preview",
        );
        finish_preview(&mut state, &mut widgets, &chart);
        let output = click_returning_preview(
            &ctx,
            &mut widgets,
            &mut state,
            &chart,
            &mut selection,
            "Apply",
        );
        let y = |label: &str| {
            output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.text() == label => {
                        Some(t.pos.y + t.galley.rect.center().y)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Missing {label} on {chart:?}"))
        };
        for label in ["New representatives", "Pinned", "Pareto front"] {
            y(label);
        }
        assert!((y("Objectives") - y("Preview")).abs() < 4.);
        assert!((y("2 representatives") - y("Apply")).abs() < 4.);
        if chart == ChartId::RepresentativeSelection2D {
            y("Pareto Front");
            assert!((y("X Axis:") - y("Log Y")).abs() < 4.);
        } else {
            y("Z:");
        }
        assert_eq!(selection.filter(), Some(&HashSet::from([90, 91])));
    }
}
