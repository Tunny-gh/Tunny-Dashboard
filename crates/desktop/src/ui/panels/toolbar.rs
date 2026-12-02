use crate::io::export::ExportTarget;
use crate::state::app_state::{AppState, ColormapName, StudyMeta};
use crate::theme::{ERROR_COLOR, TOOLBAR_BTN_FG};
use crate::ui::widget_states::WidgetStates;

#[derive(Debug, Clone)]
pub enum ToolbarAction {
    /// Discards the open storage and the whole session (canvas layout, widget
    /// settings, view settings), returning to the startup state.
    New,
    OpenJournal(std::path::PathBuf),
    /// Opens the "Open URL…" dialog (directly enter a PostgreSQL/MySQL connection URL).
    OpenDbUrlDialog,
    SelectStudy(StudyMeta),
    /// Re-reads the currently open storage and rebuilds the view from it.
    Reload,
    ScanArtifacts(std::path::PathBuf),
    ClearLoadError,

    // TASK-2228: new actions
    ExportCsv(ExportTarget),
    /// Adds the specified Study within the same file as a comparison target.
    AddComparisonStudy(StudyMeta),
    RemoveComparisonStudy(usize),

    /// Saves the current layout, widget settings, and view settings to a session file.
    SaveSession,
    /// Restores the session file at the specified path.
    LoadSession(std::path::PathBuf),

    /// R4: Opens the "Report…" dialog (self-contained report export settings).
    OpenReportDialog,

    /// Opens a process-integration definition (JSON) and shows the tool
    /// optimization setup modal.
    OpenProcessDefinition(std::path::PathBuf),

    /// Opens the process-definition builder (GUI editor) with a fresh, empty
    /// definition. Existing definitions are imported from inside the builder.
    NewProcessDefinition,
}

/// Draws the ToolBar.
pub fn show_toolbar(
    ui: &mut egui::Ui,
    app_state: &AppState,
    selected_trials: crate::state::filter::TrialFilter<'_>,
    is_loading: bool,
    load_error: Option<&str>,
) -> Vec<ToolbarAction> {
    let mut actions = Vec::new();
    ui.horizontal(|ui| {
        // The left half of the bar is grouped into three dropdown menus so that the
        // individual entries don't push the Study selector off the visible width.
        let open_enabled = !is_loading;

        // ── File: new / data sources / session files ──────────────────────────
        // Ordered the way a File menu is normally read: New, then the "open a
        // document" entries, then the "save/restore the document" ones. The session
        // file (layout + widget settings + view settings) is this app's document —
        // the data itself is never written into it. Artifacts are supplementary to
        // an already-open study rather than a document of their own, so they sit
        // below the main sequence.
        toolbar_menu(ui, "File", true, |ui| {
            if menu_item(
                ui,
                "New",
                open_enabled,
                "Close the current file and start from an empty state",
            )
            .clicked()
            {
                actions.push(ToolbarAction::New);
                ui.close();
            }
            ui.separator();
            if menu_item(
                ui,
                "Open File…",
                open_enabled,
                "Load a journal (.log) / SQLite / CSV file",
            )
            .clicked()
            {
                if let Some(path) = crate::io::file::open_file_dialog() {
                    actions.push(ToolbarAction::OpenJournal(path));
                }
                ui.close();
            }
            // Directly enter a PostgreSQL/MySQL connection URL, which can't be
            // selected via the file dialog.
            if menu_item(
                ui,
                "Open URL…",
                open_enabled,
                "Enter a PostgreSQL/MySQL connection URL",
            )
            .clicked()
            {
                actions.push(ToolbarAction::OpenDbUrlDialog);
                ui.close();
            }
            ui.separator();
            // The data itself is not saved, so saving is allowed even before data is
            // loaded.
            if menu_item(
                ui,
                "Save Session…",
                true,
                "Save the canvas layout, widget settings, and view settings",
            )
            .clicked()
            {
                actions.push(ToolbarAction::SaveSession);
                ui.close();
            }
            if menu_item(
                ui,
                "Load Session…",
                !is_loading,
                "Restore a saved session (keeps the currently loaded data)",
            )
            .clicked()
            {
                if let Some(path) = crate::io::session::pick_session_file_dialog() {
                    actions.push(ToolbarAction::LoadSession(path));
                }
                ui.close();
            }
            ui.separator();
            // REQ-007: Artifacts folder selection.
            if menu_item(
                ui,
                "Artifacts Folder…",
                true,
                "Scan a folder for artifacts linked to trials",
            )
            .clicked()
            {
                if let Some(base_dir) = rfd::FileDialog::new().pick_folder() {
                    actions.push(ToolbarAction::ScanArtifacts(base_dir));
                }
                ui.close();
            }
        });

        // ── Optimize: external tool (process integration) ──────────────────────
        toolbar_menu(ui, "Optimize", true, |ui| {
            // Pick a definition (JSON) and configure the run.
            if menu_item(
                ui,
                "Optimize Tool…",
                open_enabled,
                "Run an optimization driving an external tool from a process definition (JSON)",
            )
            .clicked()
            {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Process definition (*.json)", &["json"])
                    .pick_file()
                {
                    actions.push(ToolbarAction::OpenProcessDefinition(path));
                }
                ui.close();
            }
            // Author or edit a process definition (JSON) in a GUI form instead of by
            // hand. Existing definitions can be loaded from inside the builder.
            if menu_item(
                ui,
                "New Tool…",
                true,
                "Build or edit a process definition (JSON) in a GUI form",
            )
            .clicked()
            {
                actions.push(ToolbarAction::NewProcessDefinition);
                ui.close();
            }
        });

        ui.separator();

        // Study selection: always shows the ComboBox, disabled when nothing is loaded
        {
            ui.label(
                egui::RichText::new("Target Study:")
                    .color(crate::theme::TOOLBAR_TEXT())
                    .size(12.0),
            );
            let current_name = app_state
                .current_study
                .as_ref()
                .map(|c| c.meta.name.clone())
                .unwrap_or_default();
            let mut selected_name = current_name.clone();
            let has_studies = !app_state.all_studies.is_empty();
            let display_text = if is_loading {
                "Loading...".to_string()
            } else {
                current_name.clone()
            };
            ui.scope(|ui| {
                apply_combo_visuals(ui.visuals_mut());
                ui.add_enabled_ui(has_studies && !is_loading, |ui| {
                    egui::ComboBox::from_id_salt("study_select_combo")
                        .selected_text(
                            egui::RichText::new(&display_text).color(crate::theme::TOOLBAR_TEXT()),
                        )
                        .show_ui(ui, |ui| {
                            for study in &app_state.all_studies {
                                ui.selectable_value(
                                    &mut selected_name,
                                    study.name.clone(),
                                    &study.name,
                                );
                            }
                        });
                });
            });
            if selected_name != current_name && !selected_name.is_empty() {
                if let Some(meta) = app_state
                    .all_studies
                    .iter()
                    .find(|s| s.name == selected_name)
                    .cloned()
                {
                    actions.push(ToolbarAction::SelectStudy(meta));
                }
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Re-reads the open storage so trials written since it was opened
            // (e.g. by a run in progress) show up. Enabled for journal (.log) /
            // SQLite (.db, etc.) / PostgreSQL/MySQL connection URLs; DB URLs have
            // no extension, so they pass the `!is_csv_path` check as-is.
            let can_reload = crate::app::can_reload(app_state, is_loading);
            let mut response = toolbar_button(ui, "Reload", can_reload);
            response = if can_reload {
                response.on_hover_text("Re-read the open file and refresh the view")
            } else if is_loading {
                response.on_hover_text("Loading…")
            } else if app_state.current_study.is_none() {
                response.on_hover_text("Open a study first")
            } else {
                response.on_hover_text(
                    "Reload is available for journal (.log) / SQLite / DB URL sources only",
                )
            };
            if response.clicked() && can_reload {
                actions.push(ToolbarAction::Reload);
            }

            // Trial count
            let trial_label = if let Some(study) = &app_state.current_study {
                format!("Trials: {}", study.meta.completed_trials)
            } else {
                "Trials: -".to_string()
            };
            ui.label(
                egui::RichText::new(trial_label)
                    .color(crate::theme::TOOLBAR_TEXT())
                    .size(12.0),
            );

            ui.separator();

            // ── Export: CSV (TASK-2233) and R4 self-contained report ──────────────
            // Every entry needs a loaded study, so they all grey out without one.
            let has_study = app_state.current_study.is_some();
            toolbar_menu(ui, "Export", true, |ui| {
                use crate::io::export::ExportTarget;
                for (label, target, hover) in [
                    ("CSV: All Data", ExportTarget::AllData, "Export every trial"),
                    (
                        "CSV: Selected Only",
                        ExportTarget::SelectedOnly,
                        "Export selected trials from the selected group or widget",
                    ),
                    (
                        "CSV: Pareto Only",
                        ExportTarget::ParetoOnly,
                        "Export only the Pareto-optimal trials",
                    ),
                ] {
                    let enabled = has_study
                        && (target != ExportTarget::SelectedOnly
                            || selected_trials.is_some_and(|ids| !ids.is_empty()));
                    if menu_item(ui, label, enabled, hover).clicked() {
                        actions.push(ToolbarAction::ExportCsv(target));
                        ui.close();
                    }
                }
                ui.separator();
                if menu_item(
                    ui,
                    "Report…",
                    has_study,
                    "Export a self-contained report (HTML/Markdown/JSON)",
                )
                .clicked()
                {
                    actions.push(ToolbarAction::OpenReportDialog);
                    ui.close();
                }
            });

            // Comparison targets are not laid out as chips on the bar; instead they're
            // managed via a checkbox list inside a single dropdown (to prevent the bar
            // from overflowing its width). Checking adds a comparison target, unchecking
            // removes it. The base Study itself is not shown in the list.
            push_comparison_selector(ui, app_state, &mut actions);

            ui.separator();

            // Loading indicator
            if is_loading {
                ui.spinner();
            }

            // Error message
            if let Some(err) = load_error {
                if ui
                    .colored_label(ERROR_COLOR(), format!("Error: {}", err))
                    .clicked()
                {
                    actions.push(ToolbarAction::ClearLoadError);
                }
            }
        });
    });
    actions
}

/// Colormap selector (toolbar row 2, leftmost, always shown).
/// Recomputes the colors of all charts on change.
pub fn show_colormap_selector(
    ui: &mut egui::Ui,
    app_state: &mut AppState,
    _widget_states: &mut WidgetStates,
) {
    ui.label(
        egui::RichText::new("Colormap:")
            .color(crate::theme::TOOLBAR_TEXT())
            .size(12.0),
    );
    let current_label = app_state.selected_colormap.label().to_string();
    ui.scope(|ui| {
        apply_combo_visuals(ui.visuals_mut());
        egui::ComboBox::from_id_salt("toolbar_colormap_combo")
            .selected_text(egui::RichText::new(current_label).color(crate::theme::TOOLBAR_TEXT()))
            .width(120.0)
            .show_ui(ui, |ui| {
                for cmap in ColormapName::all() {
                    if ui
                        .selectable_label(app_state.selected_colormap == *cmap, cmap.label())
                        .clicked()
                    {
                        app_state.selected_colormap = cmap.clone();
                    }
                }
            });
    });
}

/// Draws the comparison Study selection dropdown.
/// Lists Studies whose objectives and directions match the base Study.
fn push_comparison_selector(
    ui: &mut egui::Ui,
    app_state: &AppState,
    actions: &mut Vec<ToolbarAction>,
) {
    let n_comp = app_state.comparison_studies.len();
    let mut candidates = app_state.comparison_candidates().peekable();
    let enabled = candidates.peek().is_some();

    let label = if n_comp > 0 {
        format!("Compare ({})", n_comp)
    } else {
        "Compare".to_string()
    };

    ui.scope(|ui| {
        apply_combo_visuals(ui.visuals_mut());
        let dropdown = ui.add_enabled_ui(enabled, |ui| {
            egui::ComboBox::from_id_salt("compare_select_combo")
                .selected_text(egui::RichText::new(label).color(crate::theme::TOOLBAR_TEXT()))
                .width(130.0)
                .show_ui(ui, |ui| {
                    for s in candidates {
                        let existing_idx = app_state
                            .comparison_studies
                            .iter()
                            .position(|c| c.meta.study_id == s.study_id);
                        let mut checked = existing_idx.is_some();
                        if ui.checkbox(&mut checked, &s.name).changed() {
                            if checked {
                                actions.push(ToolbarAction::AddComparisonStudy(s.clone()));
                            } else if let Some(idx) = existing_idx {
                                actions.push(ToolbarAction::RemoveComparisonStudy(idx));
                            }
                        }
                    }
                })
        });
        if app_state.current_study.is_some() {
            dropdown
                .inner
                .response
                .on_disabled_hover_text("No other study has matching objectives and directions.");
        }
    });
}

/// Draws a toolbar button that opens a dropdown menu on click.
/// The button itself is painted exactly like [`toolbar_button`], with a "▾" hint
/// painted after the label so it reads as a menu rather than a direct action.
fn toolbar_menu(
    ui: &mut egui::Ui,
    label: &str,
    enabled: bool,
    contents: impl FnOnce(&mut egui::Ui),
) {
    let response = toolbar_button_impl(ui, label, enabled, true);
    if enabled {
        egui::Popup::menu(&response).show(contents);
    }
}

/// A single entry inside a [`toolbar_menu`] dropdown.
/// Stretches to the menu width and shows `hover` as a tooltip.
fn menu_item(ui: &mut egui::Ui, label: &str, enabled: bool, hover: &str) -> egui::Response {
    ui.add_enabled(enabled, egui::Button::new(label))
        .on_hover_text(hover)
}

fn toolbar_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    toolbar_button_impl(ui, label, enabled, false)
}

/// Width reserved to the right of the label for the drop-down triangle.
const ARROW_WIDTH: f32 = 14.0;

fn toolbar_button_impl(
    ui: &mut egui::Ui,
    label: &str,
    enabled: bool,
    arrow: bool,
) -> egui::Response {
    let padding = egui::vec2(10.0, 5.0);
    let text_color = if enabled {
        crate::theme::TOOLBAR_TEXT()
    } else {
        crate::theme::TOOLBAR_TEXT().gamma_multiply(0.4)
    };
    let galley = ui.fonts_mut(|f| {
        f.layout_no_wrap(
            label.to_string(),
            egui::FontId::proportional(13.0),
            text_color,
        )
    });
    let mut desired = galley.size() + padding * 2.0;
    if arrow {
        desired.x += ARROW_WIDTH;
    }
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(desired, sense);

    if ui.is_rect_visible(rect) {
        let bg = if !enabled {
            egui::Color32::TRANSPARENT
        } else if resp.hovered() {
            crate::theme::TOOLBAR_BTN_HOVER()
        } else {
            egui::Color32::TRANSPARENT
        };
        let final_text_color = if enabled && resp.hovered() {
            TOOLBAR_BTN_FG()
        } else {
            text_color
        };
        ui.painter().rect_filled(rect, 4.0, bg);
        ui.painter()
            .galley(rect.min + padding, galley, final_text_color);
        if arrow {
            // Painted rather than drawn as a "▾" glyph: the bundled proportional
            // font has no geometric-shape coverage and would render tofu.
            let cx = rect.right() - padding.x - ARROW_WIDTH * 0.5;
            let cy = rect.center().y;
            let (hw, hh) = (4.0, 2.5);
            ui.painter().add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(cx - hw, cy - hh),
                    egui::pos2(cx + hw, cy - hh),
                    egui::pos2(cx, cy + hh),
                ],
                final_text_color,
                egui::Stroke::NONE,
            ));
        }
    }
    resp
}

fn apply_combo_visuals(vis: &mut egui::Visuals) {
    use crate::theme::{
        TOOLBAR_BTN_ACTIVE, TOOLBAR_BTN_HOVER, TOOLBAR_INPUT_BG, TOOLBAR_INPUT_STROKE, TOOLBAR_TEXT,
    };
    vis.override_text_color = Some(TOOLBAR_TEXT());
    let bg_stroke = egui::Stroke::new(1.0, TOOLBAR_INPUT_STROKE());
    let fg_text = egui::Stroke::new(1.0, TOOLBAR_TEXT());
    let fg_white = egui::Stroke::new(1.0, TOOLBAR_BTN_FG());
    for w in [&mut vis.widgets.inactive, &mut vis.widgets.noninteractive] {
        w.weak_bg_fill = TOOLBAR_INPUT_BG();
        w.bg_fill = TOOLBAR_INPUT_BG();
        w.bg_stroke = bg_stroke;
        w.fg_stroke = fg_text;
    }
    vis.widgets.hovered.weak_bg_fill = TOOLBAR_BTN_HOVER();
    vis.widgets.hovered.bg_fill = TOOLBAR_BTN_HOVER();
    vis.widgets.hovered.fg_stroke = fg_white;
    vis.widgets.active.weak_bg_fill = TOOLBAR_BTN_ACTIVE();
    vis.widgets.active.bg_fill = TOOLBAR_BTN_ACTIVE();
    vis.widgets.active.fg_stroke = fg_white;
}
