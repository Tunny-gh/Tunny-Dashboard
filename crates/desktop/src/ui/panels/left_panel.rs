use crate::state::app_state::{AppState, StudyContext};
use crate::state::filter::TrialSelection;
use crate::state::layout_state::CanvasLayout;

/// Renders the LeftPanel (filters only; chart selection moved to the right panel).
pub fn show_left_panel(ui: &mut egui::Ui, app_state: &AppState, canvas: &mut CanvasLayout) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        show_study_info(ui, app_state);
        ui.separator();
        if let Some(study) = &app_state.current_study {
            if let Some(member) = canvas.selected_trial_scope() {
                let label = canvas
                    .group_for(member)
                    .map(|group| group.name.as_str())
                    .or_else(|| {
                        canvas
                            .items
                            .iter()
                            .find(|item| item.id == member)
                            .map(|item| item.content.label())
                    });
                if let Some(label) = label {
                    ui.strong(label);
                }
                if let Some(selection) = canvas.trial_selection_mut(member) {
                    ui.label(format!(
                        "Selected: {} / {}",
                        selection.filter().map_or(0, std::collections::HashSet::len),
                        study.trial_count()
                    ));
                    show_filter_sliders(ui, study, selection);
                }
            } else {
                ui.label("Select one group or widget to filter trials.");
            }
        }
        ui.separator();

        // REQ-008: Convergence Card (single-objective only)
        let obj_count = app_state
            .current_study
            .as_ref()
            .map(|ctx| ctx.meta.objective_names.len())
            .unwrap_or(0);
        if obj_count == 1 {
            crate::ui::widgets::convergence_card::show_convergence_card(ui, app_state);
        }
    });
}

/// Study info section
fn show_study_info(ui: &mut egui::Ui, app_state: &AppState) {
    ui.heading("Study Info");
    if let Some(ctx) = &app_state.current_study {
        ui.label(format!("Study: {}", ctx.meta.name));
        ui.label(format!("Trials: {}", ctx.meta.completed_trials));
        ui.label(format!("Objectives: {}", ctx.meta.objective_names.len()));
        ui.label(format!("Parameters: {}", ctx.meta.param_names.len()));
    } else {
        ui.label("Open a file");
    }
}

/// Parameter filter sliders
fn show_filter_sliders(ui: &mut egui::Ui, study: &StudyContext, selection: &mut TrialSelection) {
    let param_names = &study.meta.param_names;
    if param_names.is_empty() {
        return;
    }

    ui.collapsing("Filters", |ui| {
        for param_name in param_names {
            let (data_min, data_max) = study.param_range(param_name);

            let (mut filter_min, mut filter_max) = selection
                .filter_ranges
                .get(param_name)
                .copied()
                .unwrap_or((data_min, data_max));

            ui.label(param_name);
            let mut changed = false;
            changed |= ui
                .add(
                    egui::Slider::new(&mut filter_min, data_min..=data_max)
                        .text("min")
                        .clamping(egui::SliderClamping::Always),
                )
                .changed();
            changed |= ui
                .add(
                    egui::Slider::new(&mut filter_max, data_min..=data_max)
                        .text("max")
                        .clamping(egui::SliderClamping::Always),
                )
                .changed();

            // Ensure min <= max
            if filter_min > filter_max {
                filter_min = filter_max;
            }

            if changed {
                selection.set_filter(&study.view, param_name, filter_min, filter_max);
                ui.ctx().request_repaint();
            }
        }
    });
}
