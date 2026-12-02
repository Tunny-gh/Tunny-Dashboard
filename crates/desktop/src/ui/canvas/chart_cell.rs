use std::sync::mpsc;

use crate::state::app_state::AppState;
use crate::state::filter::{FilterMarks, TrialSelection, TrialSelectionChange};
use crate::state::layout_state::{CanvasLayout, ChartId, PanelItem};
use crate::state::messages::AppMessage;
use crate::ui::chart::availability::unavailable_reason;
use crate::ui::widget_states::WidgetStates;
use crate::ui::widgets::region_selection::RegionTool;

pub(crate) const CLOSE_BUTTON_SIZE: f32 = 16.0;
pub(crate) const DRAG_HANDLE_HEIGHT: f32 = 24.0;

/// Action returned by the cell toolbar.
pub enum CellToolbarAction {
    None,
    Close,
    /// Maximizes the widget's display via a double-click on the title bar.
    Maximize(PanelItem),
    Help(PanelItem),
    SaveAsPng(PanelItem),
    SaveAsCsv(PanelItem),
    CopyCsv(PanelItem),
    CopyImage(PanelItem),
}

/// Draws the widget's Actions menu and returns the selected action.
pub(crate) fn show_actions_menu_button(
    ui: &mut egui::Ui,
    item: &PanelItem,
    csv_available: bool,
    unavailable: Option<&str>,
) -> Option<CellToolbarAction> {
    let mut menu_action: Option<CellToolbarAction> = None;
    let menu_resp = ui.menu_button(egui::RichText::new("Actions").small(), |ui| {
        let image_available = unavailable.is_none();
        if ui
            .add_enabled(image_available, egui::Button::new("Save as PNG"))
            .on_disabled_hover_text(unavailable.unwrap_or_default())
            .clicked()
        {
            menu_action = Some(CellToolbarAction::SaveAsPng(item.clone()));
        }
        if ui
            .add_enabled(
                image_available,
                egui::Button::new("Copy image to clipboard"),
            )
            .on_disabled_hover_text(unavailable.unwrap_or_default())
            .clicked()
        {
            menu_action = Some(CellToolbarAction::CopyImage(item.clone()));
        }
        ui.separator();
        let csv_btn = ui.add_enabled(csv_available, egui::Button::new("Save as CSV"));
        if csv_btn.clicked() {
            menu_action = Some(CellToolbarAction::SaveAsCsv(item.clone()));
        }
        if !csv_available {
            csv_btn.on_disabled_hover_text(unavailable.unwrap_or("No data available"));
        }
        let copy_btn = ui.add_enabled(csv_available, egui::Button::new("Copy data to clipboard"));
        if copy_btn.clicked() {
            menu_action = Some(CellToolbarAction::CopyCsv(item.clone()));
        }
        if !csv_available {
            copy_btn.on_disabled_hover_text(unavailable.unwrap_or("No data available"));
        }
        ui.separator();
        if ui.button("Help").clicked() {
            menu_action = Some(CellToolbarAction::Help(item.clone()));
        }
    });
    menu_resp
        .response
        .on_hover_text("Save, copy, or open help for this widget");
    menu_action
}

pub(crate) fn show_unavailable_item(
    ui: &mut egui::Ui,
    app_state: &AppState,
    widgets: &mut WidgetStates,
    item: &PanelItem,
    reason: &str,
) {
    match item {
        PanelItem::Chart(ChartId::ParallelCoordinates) => {
            widgets.parallel_coords.release_offscreen_texture();
        }
        PanelItem::Chart(ChartId::ArtifactAnimation) => {
            widgets
                .artifact_animation
                .release_unavailable_source(ui.ctx(), app_state);
        }
        _ => {}
    }
    let foreground = crate::theme::WIDGET_TILE_DISABLED_FG();
    egui::Frame::default().inner_margin(12).show(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.label(
                egui::RichText::new("Unavailable")
                    .strong()
                    .color(foreground),
            );
            ui.add(
                egui::Label::new(egui::RichText::new(reason).color(foreground))
                    .wrap()
                    .selectable(false),
            );
        });
    });
}

pub(crate) fn show_selection_menu_button(
    ui: &mut egui::Ui,
    item: &PanelItem,
    tool: &mut RegionTool,
    selection: &mut TrialSelection,
    member: u64,
    shared: bool,
) {
    let PanelItem::Chart(chart) = item else {
        return;
    };
    if !chart.supports_trial_filter() {
        return;
    }

    ui.menu_button(egui::RichText::new("Selection").small(), |ui| {
        if chart.supports_region_selection() {
            tool.controls(ui);
            ui.separator();
        }
        if shared {
            if ui
                .add_enabled(
                    selection.filters.contains_key(&member),
                    egui::Button::new("Clear This Filter"),
                )
                .clicked()
            {
                selection.update(member, TrialSelectionChange::Clear, FilterMarks::Region);
                ui.ctx().request_repaint();
            }
        } else {
            show_selection_history(ui, selection, true);
        }
    })
    .response
    .on_hover_text("Select trials or manage this widget's selection");
}

/// Records a PNG capture request into `ChartCaptureState`.
pub fn record_capture_target(
    state: &mut crate::ui::widget_states::ChartCaptureState,
    item: crate::state::layout_state::PanelItem,
    dest: crate::ui::widget_states::CaptureDest,
) {
    state.pending_capture = Some(item);
    state.pending_capture_dest = dest;
}

pub(crate) fn handle_toolbar_action(
    ctx: &egui::Context,
    action: &CellToolbarAction,
    widgets: &mut WidgetStates,
    app_state: &AppState,
    selection: &TrialSelection,
    tx: &mpsc::SyncSender<AppMessage>,
) {
    use crate::ui::widget_states::CaptureDest;
    match action {
        CellToolbarAction::Help(help_item) => {
            if let Err(e) = crate::ui::help::help_launcher::open_help(help_item) {
                let _ = tx.try_send(AppMessage::Error(e));
            }
        }
        CellToolbarAction::SaveAsPng(target) => {
            record_capture_target(&mut widgets.capture, target.clone(), CaptureDest::File);
        }
        CellToolbarAction::CopyImage(target) => {
            record_capture_target(&mut widgets.capture, target.clone(), CaptureDest::Clipboard);
        }
        CellToolbarAction::SaveAsCsv(PanelItem::Chart(chart_id)) => {
            // Run the save dialog (rfd) on the UI thread first to determine the
            // path (same convention as report_export: dialog → background write).
            let filename = crate::io::csv_export::csv_export_filename(chart_id);
            if let Some(path) = crate::io::export::pick_csv_save_path(&filename) {
                // build_chart_csv needs &AppState / &WidgetStates (many caches and
                // widget states), so it can't be sent to a worker. Build the CSV
                // string on the UI thread and delegate only the potentially
                // blocking file write to the background.
                if let Some(csv_str) =
                    crate::io::csv_export::build_chart_csv(chart_id, app_state, widgets, selection)
                {
                    crate::io::export::spawn_csv_write(csv_str, path, tx.clone());
                }
            }
        }
        CellToolbarAction::CopyCsv(PanelItem::Chart(chart_id)) => {
            if let Some(csv_str) =
                crate::io::csv_export::build_chart_csv(chart_id, app_state, widgets, selection)
            {
                ctx.copy_text(csv_str);
            }
        }
        CellToolbarAction::SaveAsCsv(PanelItem::TrialTable) => {
            // Same as the chart version: run the save dialog on the UI thread
            // first, then delegate the file write to the background.
            let filename = crate::io::csv_export::trial_table_csv_filename(widgets);
            if let Some(path) = crate::io::export::pick_csv_save_path(&filename) {
                if let Some(csv_str) = crate::io::csv_export::build_trial_table_csv(
                    app_state,
                    widgets,
                    selection.filter(),
                ) {
                    crate::io::export::spawn_csv_write(csv_str, path, tx.clone());
                }
            }
        }
        CellToolbarAction::CopyCsv(PanelItem::TrialTable) => {
            if let Some(csv_str) =
                crate::io::csv_export::build_trial_table_csv(app_state, widgets, selection.filter())
            {
                ctx.copy_text(csv_str);
            }
        }
        _ => {}
    }
}

/// Shared function that draws the body (chart/table) of a `PanelItem`.
/// Called from both the canvas view and the maximize modal.
/// Returns the drawn rect of the body only (excluding the toolbar), used for
/// cropping the PNG/image capture.
pub(crate) fn render_panel_item_body(
    ui: &mut egui::Ui,
    app_state: &mut AppState,
    widgets: &mut WidgetStates,
    item: &PanelItem,
    member: u64,
    selection: &mut TrialSelection,
    tx: &mpsc::SyncSender<AppMessage>,
) -> egui::Rect {
    app_state.analysis_consumer.set(widgets.analysis_consumer);
    let body_resp = egui::Frame::default()
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.push_id(member, |ui| match item {
                PanelItem::Chart(chart_id) => {
                    crate::ui::chart_registry::show_chart(
                        ui, app_state, widgets, chart_id, selection, member, tx,
                    );
                }
                PanelItem::TrialTable => {
                    widgets.trial_table.show(ui, app_state, selection);
                    crate::ui::poll_chart::poll_trial_table_work(app_state, widgets, tx);
                }
            });
        });
    body_resp.response.rect
}

pub(crate) fn show_selection_history(
    ui: &mut egui::Ui,
    selection: &mut TrialSelection,
    enabled: bool,
) {
    if ui
        .add_enabled(
            enabled && !selection.undo.is_empty(),
            egui::Button::new("Undo"),
        )
        .clicked()
    {
        selection.undo();
        ui.ctx().request_repaint();
    }
    if ui
        .add_enabled(
            enabled && !selection.redo.is_empty(),
            egui::Button::new("Redo"),
        )
        .clicked()
    {
        selection.redo();
        ui.ctx().request_repaint();
    }
    if ui
        .add_enabled(
            enabled && !selection.filters.is_empty(),
            egui::Button::new("Clear Selection"),
        )
        .clicked()
    {
        selection.clear();
        ui.ctx().request_repaint();
    }
}

/// Draws the maximize modal.
/// When `widgets.maximized_item` is `Some`, dims the screen and displays the
/// target widget enlarged. Closed via the Esc key, clicking the background, or
/// the × button.
/// Call this at the end of `show_layout` (after all panels) so it overlays
/// everything.
pub(crate) fn show_maximized_modal(
    ctx: &egui::Context,
    app_state: &mut AppState,
    widgets: &mut WidgetStates,
    canvas: &mut CanvasLayout,
    canvas_widgets: &mut std::collections::HashMap<u64, WidgetStates>,
    tx: &mpsc::SyncSender<AppMessage>,
) {
    let Some((item, owner)) = widgets.maximized_item.clone() else {
        return;
    };

    let shared = canvas.shares_filters(owner);
    let Some(selection) = canvas.trial_selection_mut(owner) else {
        widgets.maximized_item = None;
        return;
    };

    let screen = ctx.content_rect();
    let mut close =
        !widgets.animation_export.active() && ctx.input(|i| i.key_pressed(egui::Key::Escape));

    // Dim the background (click to close). Created before the window so it sits behind it.
    egui::Area::new(egui::Id::new("maximized_modal_dim"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let resp = ui.allocate_rect(screen, egui::Sense::click());
            ui.painter()
                .rect_filled(screen, 0.0, egui::Color32::from_black_alpha(160));
            if resp.clicked() {
                close = true;
            }
        });

    // The centered maximize window (closed via the × in the title bar).
    // If the chart has a specific supplementary caption (legend), append it to the title.
    let win_title = match item.subtitle() {
        Some(subtitle) => format!("{}    —    {}", item.label(), subtitle),
        None => item.label().to_string(),
    };
    let win_rect = screen.shrink(40.0);
    let unavailable = unavailable_reason(ctx, app_state, &item);
    let mut open = true;
    let mut window = egui::Window::new(win_title)
        .id(egui::Id::new("maximized_modal_window"))
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .movable(false)
        .open(&mut open)
        .fixed_rect(win_rect);
    if unavailable.is_some() {
        window = window.frame(
            egui::Frame::window(&ctx.global_style())
                .fill(crate::theme::WIDGET_TILE_DISABLED_BG())
                .stroke(egui::Stroke::new(
                    1.0,
                    crate::theme::WIDGET_TILE_DISABLED_BORDER(),
                )),
        );
    }
    window.show(ctx, |ui| {
        let instance = if matches!(&item, PanelItem::Chart(chart)
                if *chart == ChartId::ArtifactAnimation || chart.supports_trial_filter())
        {
            let Some(instance) = canvas_widgets.get_mut(&owner) else {
                return;
            };
            instance
        } else {
            &mut *widgets
        };
        if let Some(reason) = unavailable {
            show_unavailable_item(ui, app_state, instance, &item, reason);
            return;
        }
        if matches!(&item, PanelItem::Chart(chart) if chart.supports_trial_filter()) {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                show_selection_menu_button(
                    ui,
                    &item,
                    &mut instance.region_tool,
                    selection,
                    owner,
                    shared,
                );
            });
        }
        render_panel_item_body(ui, app_state, instance, &item, owner, selection, tx);
    });

    if close || !open {
        widgets.maximized_item = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_as_png_action_records_target_cell() {
        use crate::state::layout_state::{ChartId, PanelItem};
        use crate::ui::widget_states::{CaptureDest, ChartCaptureState};
        let mut state = ChartCaptureState::default();
        let item = PanelItem::Chart(ChartId::ParallelCoordinates);
        for dest in [CaptureDest::File, CaptureDest::Clipboard] {
            record_capture_target(&mut state, item.clone(), dest);
            assert_eq!(state.pending_capture, Some(item.clone()));
            assert_eq!(state.pending_capture_dest, dest);
        }
    }
}
