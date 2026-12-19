use std::collections::HashMap;
use std::sync::mpsc;

use egui::emath::TSTransform;

use crate::state::app_state::AppState;
use crate::state::layout_state::{
    CanvasDrag, CanvasGroup, CanvasGroupRename, CanvasLayout, DragPayload, LayoutState, PanelItem,
};
use crate::state::messages::AppMessage;
use crate::theme::chart_colors::COLOR_SELECTION_HIGHLIGHT;
use crate::ui::canvas::minimap::{show_minimap, BTN_MARGIN, BTN_SIZE};
use crate::ui::canvas::viewport::{fit_view, items_bbox, ZOOM_MAX, ZOOM_MIN};
use crate::ui::chart::availability::unavailable_reason;
use crate::ui::chart_cell::{
    handle_toolbar_action, render_panel_item_body, show_actions_menu_button,
    show_selection_menu_button, show_unavailable_item, CellToolbarAction, CLOSE_BUTTON_SIZE,
    DRAG_HANDLE_HEIGHT,
};
use crate::ui::widget_outline::{fading_outline, WIDGET_CORNER_RADIUS};
use crate::ui::widget_states::{CaptureDest, WidgetStates};
use crate::ui::widgets::ModalScaffold;

/// Dot grid spacing in world coordinates
const GRID_WORLD: f32 = 40.0;
/// Default size for new widgets (world coordinates).
/// Sized to fit the chart's top toolbar while not being too large when placed.
const DEFAULT_W: f32 = 640.0;
const DEFAULT_H: f32 = 376.0;
/// Minimum size when resizing
const MIN_W: f32 = 160.0;
const MIN_H: f32 = 120.0;
/// Side length of the resize handle
const RESIZE_HANDLE: f32 = 14.0;
const GROUP_PADDING: f32 = 6.0;
const GROUP_TITLE_HEIGHT: f32 = 18.0;
const SELECTION_FADE_WIDTH: f32 = 8.0;
const GROUP_SHORTCUT: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::CTRL, egui::Key::G);
const UNGROUP_SHORTCUT: egui::KeyboardShortcut = egui::KeyboardShortcut::new(
    egui::Modifiers::CTRL.plus(egui::Modifiers::SHIFT),
    egui::Key::G,
);

/// Per-item frame result (an action applied in bulk after borrows are released)
enum CanvasAction {
    Select(u64),
    ToggleSelection(u64),
    /// Sets an absolute size (w, h) while keeping the top-left corner fixed
    Resize(u64, f32, f32),
    Remove(u64),
    /// Maximizes the widget's display via a double-click on the bar
    Maximize(PanelItem, u64),
}

/// Draws the freely-placed canvas.
///
/// Widgets can be freely placed on an infinite plane. A primary drag on the
/// background starts a selection or moves the group under the pointer. A
/// secondary or middle drag pans the canvas.
/// Each widget is drawn as an `egui::Area`, and applying a
/// `TSTransform` to the layer uniformly scales everything, including charts and
/// text (the same technique as egui's official pan_zoom demo).
/// `widgets` holds state shared across the whole canvas (color cache, capture).
/// `item_widgets` keeps independent chart UI state per item (keyed by item.id),
/// so that placing the same widget multiple times doesn't mix up settings
/// (objective selection, toggles, etc.).
pub fn show_canvas_view(
    ui: &mut egui::Ui,
    app_state: &mut AppState,
    layout: &mut LayoutState,
    widgets: &mut WidgetStates,
    item_widgets: &mut HashMap<u64, WidgetStates>,
    tx: &mpsc::SyncSender<AppMessage>,
) {
    let area = ui.available_rect_before_wrap();
    ui.set_clip_rect(area);

    // World-to-screen transform. Combine pan/zoom with an offset of area.min.
    let offset = TSTransform::from_translation(area.min.to_vec2());
    let mut to_screen = offset
        * TSTransform::new(
            egui::vec2(layout.canvas.pan_x, layout.canvas.pan_y),
            layout.canvas.zoom,
        );

    // ── Background interaction (pan / zoom / double-click to reset) ──────────────
    let bg = ui.interact(
        area,
        egui::Id::new("canvas_bg"),
        egui::Sense::click_and_drag(),
    );
    if bg.dragged_by(egui::PointerButton::Secondary) || bg.dragged_by(egui::PointerButton::Middle) {
        to_screen.translation += bg.drag_delta();
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    let primary_click = bg.clicked_by(egui::PointerButton::Primary);
    let shift = ui.input(|input| input.modifiers.shift);
    let clicked_group = if primary_click || bg.secondary_clicked() {
        bg.interact_pointer_pos()
            .and_then(|pos| group_at(&layout.canvas, to_screen, pos))
    } else {
        None
    };
    if let Some(member) = clicked_group {
        if primary_click && shift {
            layout.canvas.toggle_group_selection(member);
        } else if primary_click || !layout.canvas.is_group_selected(member) {
            layout.canvas.select_group(member);
        }
    } else if primary_click && !shift {
        layout.canvas.clear_selection();
    }
    if bg.double_clicked() && clicked_group.is_none() && !shift {
        // Fit to items if any exist, otherwise reset to the default (pan=0, zoom=1)
        if let Some(bbox) = items_bbox(&layout.canvas.items) {
            let (zoom, pan) = fit_view(area, bbox);
            to_screen = offset * TSTransform::new(pan, zoom);
        } else {
            to_screen = offset; // reset to pan=0, zoom=1
        }
    }
    // A widget's layer owns wheel input when the pointer is over its content.
    if let Some(pointer) = bg.hover_pos() {
        let scroll_zoom_speed = ui
            .ctx()
            .options(|options| options.input_options.scroll_zoom_speed);
        let factor = ui.input_mut(|input| {
            let scroll = std::mem::take(&mut input.smooth_scroll_delta);
            input.zoom_delta() * (scroll.y * scroll_zoom_speed).exp()
        });
        let zoom = (to_screen.scaling * factor).clamp(ZOOM_MIN, ZOOM_MAX);
        if zoom != to_screen.scaling {
            let anchor = to_screen.inverse() * pointer;
            to_screen = TSTransform::new(pointer.to_vec2() - zoom * anchor.to_vec2(), zoom);
        }
    }

    let zoom = to_screen.scaling;
    let marquee = update_background_drag(&bg, &mut layout.canvas, area, to_screen);
    let dragged_widget = ui
        .ctx()
        .dragged_id()
        .or_else(|| ui.ctx().drag_stopped_id())
        .and_then(|id| ui.ctx().read_response(id));
    let mut moving_item = false;
    if let Some(response) = dragged_widget
        .as_ref()
        .filter(|response| response.dragged_by(egui::PointerButton::Primary))
    {
        // egui hit-tests the previous frame's bar. Apply its motion before
        // painting so the widget and its group outline follow in this frame.
        if let Some(id) = layout
            .canvas
            .items
            .iter()
            .find_map(|item| (item_bar_id(item.id) == response.id).then_some(item.id))
        {
            layout.canvas.move_item(id, response.drag_delta());
            moving_item = true;
        }
    }
    let window_size = ui.ctx().content_rect().size();
    let now = ui.input(|input| input.time);
    if widgets
        .canvas_window_size
        .replace(window_size)
        .is_some_and(|previous| previous != window_size)
    {
        widgets.canvas_resize_preview_until = now + 0.12;
    }
    let resize_preview = widgets.canvas_resize_preview_until - now;
    if resize_preview > 0.0 {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f64(resize_preview));
    }
    let canvas_preview = moving_item || bg.dragged() || resize_preview > 0.0;
    let software_renderer = widgets.canvas_software_renderer == Some(true);
    let software_resize = resize_preview > 0.0 && software_renderer;
    let draw_selection = !widgets.capture.screenshot_requested;
    let accent = crate::theme::ACCENT_BLUE();

    // ── Background fill + dot grid (moves with pan/zoom) ─────────────
    let painter = ui.painter().clone();
    painter.rect_filled(area, 0.0, crate::theme::CANVAS_BG());
    {
        let step = (GRID_WORLD * zoom).max(8.0);
        let origin = to_screen * egui::pos2(0.0, 0.0); // Screen position of the world origin
        let start_x = area.left() - (area.left() - origin.x).rem_euclid(step);
        let start_y = area.top() - (area.top() - origin.y).rem_euclid(step);
        let r = (1.2 * zoom).clamp(0.6, 2.2);
        let color = crate::theme::CANVAS_DOT();
        // Tens of thousands of circle_filled calls are expensive to tessellate,
        // so batch the visible points into a single Mesh (each point drawn as a
        // small square made of 2 triangles).
        let mut mesh = egui::Mesh::default();
        let mut gx = start_x;
        while gx <= area.right() {
            let mut gy = start_y;
            while gy <= area.bottom() {
                let idx = mesh.vertices.len() as u32;
                let rect =
                    egui::Rect::from_center_size(egui::pos2(gx, gy), egui::vec2(r * 2.0, r * 2.0));
                mesh.colored_vertex(rect.left_top(), color);
                mesh.colored_vertex(rect.right_top(), color);
                mesh.colored_vertex(rect.right_bottom(), color);
                mesh.colored_vertex(rect.left_bottom(), color);
                mesh.add_triangle(idx, idx + 1, idx + 2);
                mesh.add_triangle(idx, idx + 2, idx + 3);
                gy += step;
            }
            gx += step;
        }
        painter.add(egui::Shape::mesh(mesh));
    }
    if draw_selection {
        show_groups(ui, &mut layout.canvas, to_screen);
    }

    // ── Item rendering (z-order is managed automatically by egui's Area) ────────────────
    let mut actions: Vec<CanvasAction> = Vec::new();
    let mut item_menu = None;
    let viewport = to_screen.inverse().mul_rect(area);
    // Menus and dialogs can extend beyond their owning widget.
    let overlay_open =
        ui.ctx().any_popup_open() || ui.ctx().memory(|memory| memory.top_modal_layer().is_some());
    let dragged_layer = dragged_widget.map(|response| response.layer_id);

    for index in 0..layout.canvas.items.len() {
        let item = &layout.canvas.items[index];
        let item_rect = item.rect();
        let area_id = egui::Id::new("canvas_item").with(item.id);
        let layer_id = egui::LayerId::new(egui::Order::Middle, area_id);
        if !viewport.intersects(item_rect.expand(SELECTION_FADE_WIDTH / zoom))
            && !overlay_open
            && dragged_layer != Some(layer_id)
            && !item_widgets
                .get(&item.id)
                .is_some_and(|w| w.artifact_animation.is_playing())
        {
            if let Some(iw) = item_widgets.get_mut(&item.id) {
                iw.parallel_coords.release_offscreen_texture();
            }
            continue;
        }
        let (id, content) = (item.id, item.content.clone());
        let unavailable = unavailable_reason(ui.ctx(), app_state, &content);
        let border_color = if unavailable.is_some() {
            crate::theme::WIDGET_TILE_DISABLED_BORDER()
        } else {
            crate::theme::BORDER_COLOR()
        };
        let widget_selected = layout.canvas.is_widget_selected(id);
        let selected = layout.canvas.is_selected(id);
        let shared = layout.canvas.shares_filters(id);
        let selection = layout
            .canvas
            .trial_selection_mut(id)
            .expect("Canvas item exists");
        // Per-item dedicated WidgetStates (independent UI state).
        let iw = item_widgets.entry(id).or_default();
        // Capture requests are consumed globally (by the screenshot handling), so
        // receive it inside the closure and propagate it to the global side after show.
        let mut item_capture: Option<(PanelItem, egui::Rect, CaptureDest)> = None;

        let ir = egui::Area::new(area_id)
            .order(egui::Order::Middle)
            .fixed_pos(item_rect.min)
            .fade_in(false)
            // Disable clamping to the screen rect (allow placement anywhere on
            // the infinite canvas). If constrain were true, items whose world
            // coordinates (before the layer transform) fall outside the screen
            // would get clamped back onscreen, preventing movement beyond a
            // certain range.
            .constrain(false)
            .show(ui.ctx(), |ui| {
                // Clip to the intersection of the frame and the viewport. This
                // keeps internal content (chart/toolbar) from being drawn
                // outside the frame.
                ui.set_clip_rect(item_rect.intersect(viewport));

                // Allocate the frame area (Area's size / response region = brings to front on click, occludes background panning)
                ui.allocate_rect(item_rect, egui::Sense::click());
                ui.painter().rect_filled(
                    item_rect,
                    WIDGET_CORNER_RADIUS,
                    if unavailable.is_some() {
                        crate::theme::WIDGET_TILE_DISABLED_BG()
                    } else {
                        crate::theme::CENTRAL_BG()
                    },
                );

                // Child UI constrained to item_rect (same new_child approach used by grid to constrain size)
                let mut content_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(item_rect)
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                );

                let csv_available = unavailable.is_none()
                    && match &content {
                        PanelItem::Chart(chart_id) => {
                            crate::io::csv_export::has_csv_data(chart_id, app_state, iw)
                        }
                        PanelItem::TrialTable => {
                            crate::io::csv_export::has_trial_table_csv(app_state)
                        }
                    };
                let (bar, tb_action) = show_canvas_item_toolbar(
                    &mut content_ui,
                    id,
                    &content,
                    unavailable,
                    csv_available,
                    |ui| {
                        if unavailable.is_none() {
                            show_selection_menu_button(
                                ui,
                                &content,
                                &mut iw.region_tool,
                                selection,
                                id,
                                shared,
                            );
                        }
                    },
                );
                ui.painter().rect_stroke(
                    item_rect,
                    WIDGET_CORNER_RADIUS,
                    egui::Stroke::new(1.0, border_color),
                    egui::StrokeKind::Inside,
                );
                if bar.clicked_by(egui::PointerButton::Primary) && shift {
                    actions.push(CanvasAction::ToggleSelection(id));
                } else if bar.clicked_by(egui::PointerButton::Primary)
                    || bar.drag_started_by(egui::PointerButton::Primary)
                    || (bar.secondary_clicked() && !selected)
                {
                    actions.push(CanvasAction::Select(id));
                }

                // Same order as grid: handle_toolbar_action (registers capture requests) → draw body.
                let had_no_capture = iw.capture.pending_capture.is_none();
                let ctx = content_ui.ctx().clone();
                handle_toolbar_action(&ctx, &tb_action, iw, app_state, selection, tx);
                iw.analysis_consumer = id.checked_add(1).expect("Canvas consumer ID exhausted");
                if let Some(reason) = unavailable {
                    show_unavailable_item(&mut content_ui, app_state, iw, &content, reason);
                } else {
                    let preview_allowed = draw_selection && iw.capture.pending_capture.is_none();
                    let software_preview = software_resize && preview_allowed;
                    iw.parallel_coords.canvas_preview = canvas_preview && preview_allowed;
                    iw.parallel_coords.software_resize_preview = software_preview;
                    iw.parallel_coords.software_canvas_zoom =
                        (software_renderer && preview_allowed).then_some(zoom);
                    iw.opt_history.software_resize_preview = software_preview;
                    iw.pareto_2d.software_resize_preview = software_preview;
                    let body_rect = render_panel_item_body(
                        &mut content_ui,
                        app_state,
                        iw,
                        &content,
                        id,
                        selection,
                        tx,
                    );
                    // Hand off newly requested captures in screen coordinates.
                    if had_no_capture {
                        if let Some(pc) = iw.capture.pending_capture.take() {
                            item_capture = Some((
                                pc,
                                to_screen.mul_rect(body_rect),
                                iw.capture.pending_capture_dest,
                            ));
                        }
                    }
                }

                // Resize handle (bottom-right of item_rect). Registered on the outer ui after content so it's on top.
                let handle_rect = egui::Rect::from_min_size(
                    item_rect.max - egui::vec2(RESIZE_HANDLE, RESIZE_HANDLE),
                    egui::vec2(RESIZE_HANDLE, RESIZE_HANDLE),
                );
                let handle_id = egui::Id::new("canvas_resize").with(id);
                let rh = ui.interact(handle_rect, handle_id, egui::Sense::click_and_drag());
                let active = rh.hovered() || rh.dragged();
                if active {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
                }
                // Keep the top-left (item_rect.min) fixed and compute the absolute
                // size from the pointer position (world coordinates). Record the
                // grab offset within the handle at drag start to avoid a jump at
                // the beginning.
                let mut resize_to: Option<(f32, f32)> = None;
                if rh.drag_started() {
                    if let Some(p) = rh.interact_pointer_pos() {
                        let grab = p - item_rect.max; // Offset from the corner
                        ui.ctx().data_mut(|d| d.insert_temp(handle_id, grab));
                    }
                }
                if rh.dragged() {
                    if let Some(p) = rh.interact_pointer_pos() {
                        let grab: egui::Vec2 =
                            ui.ctx().data(|d| d.get_temp(handle_id)).unwrap_or_default();
                        let corner = p - grab;
                        let new_w = (corner.x - item_rect.min.x).max(MIN_W);
                        let new_h = (corner.y - item_rect.min.y).max(MIN_H);
                        resize_to = Some((new_w, new_h));
                    }
                }
                // Always draw a grip (diagonal lines) in the bottom-right corner
                // so it's clear at a glance that resizing is possible.
                // Highlight with the accent color while hovering/dragging.
                let grip_color = if active {
                    crate::theme::ACCENT_BLUE()
                } else {
                    crate::theme::chart_colors::COLOR_GRID_STROKE()
                };
                let br = item_rect.max - egui::Vec2::splat(2.0);
                for i in 0..3 {
                    let off = 3.0 + i as f32 * 4.0;
                    ui.painter().line_segment(
                        [
                            egui::pos2(br.x - off, br.y - 2.0),
                            egui::pos2(br.x - 2.0, br.y - off),
                        ],
                        egui::Stroke::new(1.5, grip_color),
                    );
                }
                if draw_selection && widget_selected {
                    // Keep the outline on the widget's layer so it shares the widget's stacking order.
                    let mut painter = ui.painter().clone();
                    painter.set_clip_rect(viewport);
                    painter.add(egui::Shape::mesh(fading_outline(
                        item_rect,
                        f32::from(WIDGET_CORNER_RADIUS),
                        SELECTION_FADE_WIDTH / zoom,
                        accent,
                    )));
                }

                // Push interaction results directly onto actions (applied in bulk after borrows are released).
                if let Some((w, h)) = resize_to {
                    actions.push(CanvasAction::Resize(id, w, h));
                }
                if matches!(tb_action, CellToolbarAction::Close) {
                    actions.push(CanvasAction::Remove(id));
                }
                if let CellToolbarAction::Maximize(target) = &tb_action {
                    actions.push(CanvasAction::Maximize(target.clone(), id));
                }
                if bar.secondary_clicked() || (item_menu.is_none() && bar.context_menu_opened()) {
                    item_menu = Some((id, bar));
                }
            });

        // Apply the transform to this item's layer (scales text along with everything else)
        ui.ctx()
            .set_transform_layer(ir.response.layer_id, to_screen);

        // Propagate capture requests raised by the item to the global side
        // (screenshot handling reads from app.widget_states.capture).
        if let Some((pc, rect, dest)) = item_capture {
            widgets.capture.pending_capture = Some(pc);
            widgets.capture.pending_capture_rect = Some(rect);
            widgets.capture.pending_capture_dest = dest;
        }
    }

    // ── New drop from the right panel (judged by area, independent of layer) ──────────
    let mut pending_add: Option<(PanelItem, egui::Pos2)> = None;
    if let Some(payload) = egui::DragAndDrop::payload::<DragPayload>(ui.ctx()).filter(|payload| {
        crate::ui::chart::availability::unavailable_reason(ui.ctx(), app_state, payload.item())
            .is_none()
    }) {
        let new_item = payload.item();
        // Highlight indicating a drop is possible
        ui.painter().rect_stroke(
            area,
            0.0,
            egui::Stroke::new(2.0, COLOR_SELECTION_HIGHLIGHT()),
            egui::StrokeKind::Inside,
        );
        if ui.input(|i| i.pointer.any_released()) {
            if let Some(sp) = ui.ctx().pointer_interact_pos() {
                if area.contains(sp) {
                    let wp = to_screen.inverse() * sp;
                    pending_add = Some((new_item.clone(), wp));
                }
            }
        }
    }

    // ── Apply collected actions ─────────────────────────────────────────────
    for action in actions {
        match action {
            CanvasAction::Select(id) => layout.canvas.select_item(id),
            CanvasAction::ToggleSelection(id) => layout.canvas.toggle_item_selection(id),
            CanvasAction::Resize(id, w, h) => {
                if let Some(it) = layout.canvas.items.iter_mut().find(|i| i.id == id) {
                    // Keep the top-left (x, y) unchanged and update only the size.
                    it.w = w;
                    it.h = h;
                }
            }
            CanvasAction::Remove(id) => layout.canvas.remove(id),
            CanvasAction::Maximize(target, owner) => {
                widgets.maximized_item = Some((target, owner));
            }
        }
    }
    if let Some((it, wp)) = pending_add {
        layout.canvas.add(it, wp.x, wp.y, DEFAULT_W, DEFAULT_H);
        egui::DragAndDrop::clear_payload(ui.ctx());
    }
    let (context_target, clicked_member) = if bg.secondary_clicked() {
        (&bg, clicked_group)
    } else {
        item_menu
            .as_ref()
            .map_or((&bg, None), |(id, response)| (response, Some(*id)))
    };
    show_group_menu(context_target, clicked_member, &mut layout.canvas);
    if widgets.maximized_item.is_none() && layout.canvas.group_rename.is_none() {
        handle_group_shortcuts(ui, &mut layout.canvas);
    }

    if let Some(rect) = marquee.filter(|_| draw_selection) {
        let overlay = egui::LayerId::new(egui::Order::Foreground, bg.id.with("marquee"));
        ui.ctx().layer_painter(overlay).with_clip_rect(area).rect(
            rect,
            0.0,
            accent.gamma_multiply(0.16),
            egui::Stroke::new(1.0, accent),
            egui::StrokeKind::Inside,
        );
    }

    // Discard dedicated WidgetStates for removed items to prevent memory leaks.
    item_widgets.retain(|id, _| layout.canvas.items.iter().any(|it| it.id == *id));

    // ── Minimap overlay (above the fit button) ──────────────────────────────
    // Because a Foreground Area occludes background clicks, show_minimap is
    // called after the item loop and before writing values back.
    show_minimap(ui, area, &mut to_screen, offset, &layout.canvas.items);

    // ── Fit button (bottom-right overlay) ────────────────────────────────────
    // Drawing it after the item loop keeps it always shown in front of the charts.
    // BTN_SIZE / BTN_MARGIN are defined as pub(crate) constants in the minimap
    // module, and are also referenced by the minimap's placement calculations.
    let btn_pos = egui::pos2(
        area.right() - BTN_MARGIN - BTN_SIZE,
        area.bottom() - BTN_MARGIN - BTN_SIZE,
    );
    let fit_clicked = egui::Area::new(egui::Id::new("canvas_fit_overlay"))
        .order(egui::Order::Foreground)
        .fixed_pos(btn_pos)
        .show(ui.ctx(), |ui| {
            apply_item_button_visuals(ui.visuals_mut());
            let resp = ui
                .add_sized(
                    egui::vec2(BTN_SIZE, BTN_SIZE),
                    egui::Button::new(egui::RichText::new("⛶").color(crate::theme::TOOLBAR_TEXT())),
                )
                .on_hover_text("Fit view to charts");
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            resp.clicked()
        })
        .inner;

    if fit_clicked {
        if let Some(bbox) = items_bbox(&layout.canvas.items) {
            let (zoom, pan) = fit_view(area, bbox);
            to_screen = offset * TSTransform::new(pan, zoom);
        }
    }

    // ── Write the viewport transform back (pan is unbounded = infinite canvas, zoom is clamped) ──
    let logical = offset.inverse() * to_screen;
    layout.canvas.pan_x = logical.translation.x;
    layout.canvas.pan_y = logical.translation.y;
    layout.canvas.zoom = logical.scaling.clamp(ZOOM_MIN, ZOOM_MAX);

    show_group_rename(ui.ctx(), &mut layout.canvas);
}

fn show_groups(ui: &mut egui::Ui, canvas: &mut CanvasLayout, to_screen: TSTransform) {
    let painter = ui.painter().clone();
    let text_color = crate::theme::TEXT_PRIMARY();
    let regions: Vec<_> = group_regions(canvas, to_screen)
        .map(|(member, _, rect)| (member, rect))
        .collect();
    for (member, rect) in regions {
        let selected = canvas.is_group_selected(member);
        let group = canvas.group_for_mut(member).expect("Canvas group exists");
        let painted_rect = if selected {
            rect.expand(SELECTION_FADE_WIDTH)
        } else {
            rect
        };
        if !painter.clip_rect().intersects(painted_rect) {
            continue;
        }
        let color = group_display_color(group.color);
        let outline_color = color.lerp_to_gamma(egui::Color32::WHITE, 0.4);
        if selected {
            painter.rect_filled(rect, GROUP_PADDING, color.gamma_multiply(0.22));
            painter.add(egui::Shape::mesh(fading_outline(
                rect,
                GROUP_PADDING,
                SELECTION_FADE_WIDTH,
                outline_color,
            )));
        } else {
            painter.rect(
                rect,
                GROUP_PADDING,
                color.gamma_multiply(0.14),
                egui::Stroke::new(1.0, outline_color.gamma_multiply(0.75)),
                egui::StrokeKind::Inside,
            );
        }
        let inset = 8.0;
        let button_width = 22.0;
        let mut title = egui::text::LayoutJob::simple_singleline(
            group.name.clone(),
            egui::FontId::proportional(13.0),
            text_color,
        );
        title.wrap.max_rows = 1;
        title.wrap.max_width = (rect.width() - 2.0 * inset - button_width).max(0.0);
        title.wrap.break_anywhere = true;
        let galley = painter.layout_job(title);
        let tab_height = GROUP_TITLE_HEIGHT + GROUP_PADDING;
        let tab_width = galley.size().x + 2.0 * inset + button_width;
        let tab = egui::Rect::from_min_size(rect.min, egui::vec2(tab_width, tab_height));
        painter.rect_filled(tab, 5.0, crate::theme::CELL_TOOLBAR_BG());
        let y = (tab_height - galley.size().y) / 2.0;
        painter.galley(rect.left_top() + egui::vec2(inset, y), galley, text_color);
        let button_rect = egui::Rect::from_min_max(
            egui::pos2(tab.right() - button_width, tab.top()),
            tab.right_bottom(),
        );
        let button = ui
            .interact(
                button_rect,
                egui::Id::new("group_filter_menu").with(member),
                egui::Sense::click(),
            )
            .on_hover_text("Group filters");
        button.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Group filters")
        });
        if button.hovered() {
            painter.rect_filled(
                button_rect.shrink(2.0),
                4.0,
                ui.visuals().widgets.hovered.bg_fill,
            );
        }
        let center = button_rect.center();
        let icon_color = if group.share_filters {
            crate::theme::ACCENT_BLUE()
        } else {
            text_color
        };
        painter.add(egui::Shape::closed_line(
            [
                (-5.0, -4.0),
                (5.0, -4.0),
                (1.5, 0.0),
                (1.5, 3.0),
                (-1.5, 4.0),
                (-1.5, 0.0),
            ]
            .into_iter()
            .map(|(x, y)| center + egui::vec2(x, y))
            .collect(),
            egui::Stroke::new(1.25, icon_color),
        ));
        egui::Popup::menu(&button)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                if ui
                    .checkbox(&mut group.share_filters, "Share Filters")
                    .changed()
                {
                    ui.ctx().request_repaint();
                }
                ui.separator();
                crate::ui::chart_cell::show_selection_history(
                    ui,
                    &mut group.trial_selection,
                    group.share_filters,
                );
            });
    }
}

fn group_display_color(color: Option<[u8; 3]>) -> egui::Color32 {
    color.map_or_else(crate::theme::CANVAS_GROUP_COLOR, |[r, g, b]| {
        egui::Color32::from_rgb(r, g, b)
    })
}

fn group_regions(
    canvas: &CanvasLayout,
    to_screen: TSTransform,
) -> impl DoubleEndedIterator<Item = (u64, &CanvasGroup, egui::Rect)> + '_ {
    canvas.groups().iter().filter_map(move |group| {
        let member = *group.members.first()?;
        let bounds = items_bbox(
            canvas
                .items
                .iter()
                .filter(|item| group.members.contains(&item.id)),
        )?;
        let mut rect = to_screen.mul_rect(bounds).expand(GROUP_PADDING);
        rect.min.y -= GROUP_TITLE_HEIGHT;
        Some((member, group, rect))
    })
}

fn group_at(canvas: &CanvasLayout, to_screen: TSTransform, pos: egui::Pos2) -> Option<u64> {
    let world_pos = to_screen.inverse() * pos;
    if canvas
        .items
        .iter()
        .any(|item| item.rect().contains(world_pos))
    {
        return None;
    }
    group_regions(canvas, to_screen)
        .rev()
        .find_map(|(member, _, rect)| rect.contains(pos).then_some(member))
}

fn update_background_drag(
    background: &egui::Response,
    canvas: &mut CanvasLayout,
    area: egui::Rect,
    to_screen: TSTransform,
) -> Option<egui::Rect> {
    let button = egui::PointerButton::Primary;
    if background.drag_started_by(button) {
        let origin = background.ctx.input(|input| input.pointer.press_origin())?;
        canvas.drag = Some(if let Some(member) = group_at(canvas, to_screen, origin) {
            canvas.select_group(member);
            CanvasDrag::Group(member)
        } else {
            CanvasDrag::Marquee(origin)
        });
    }
    let dragging = background.dragged_by(button);
    let gesture = if dragging {
        canvas.drag
    } else {
        canvas.drag.take()
    };
    match gesture {
        Some(CanvasDrag::Group(member)) if dragging => {
            canvas.move_group(member, background.drag_delta() / to_screen.scaling);
            background.ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            None
        }
        Some(CanvasDrag::Marquee(origin)) if dragging || background.drag_stopped_by(button) => {
            let pointer = background.interact_pointer_pos()?;
            let rect = egui::Rect::from_two_pos(origin, pointer).intersect(area);
            canvas.select_in_rect(to_screen.inverse().mul_rect(rect));
            if dragging {
                background.ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
            }
            dragging.then_some(rect)
        }
        _ => {
            if !background.dragged()
                && background
                    .hover_pos()
                    .is_some_and(|pos| group_at(canvas, to_screen, pos).is_some())
            {
                background.ctx.set_cursor_icon(egui::CursorIcon::Grab);
            }
            None
        }
    }
}

fn handle_group_shortcuts(ui: &mut egui::Ui, canvas: &mut CanvasLayout) {
    if ui.input(|input| {
        input.pointer.any_down()
            || !(input.key_pressed(egui::Key::G) || input.key_pressed(egui::Key::Delete))
    }) || !(canvas.can_group_selection() || canvas.can_ungroup_selection())
        || ui.ctx().text_edit_focused()
        || !ui
            .ctx()
            .memory(|mem| mem.is_above_modal_layer(ui.layer_id()))
    {
        return;
    }
    // egui also matches Ctrl+G when Shift is held.
    if canvas.has_selected_groups()
        && !ui.ctx().any_popup_open()
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Delete))
    {
        canvas.delete_selected_groups();
    } else if ui.input_mut(|input| input.consume_shortcut(&UNGROUP_SHORTCUT)) {
        canvas.ungroup_selection();
    } else if ui.input_mut(|input| input.consume_shortcut(&GROUP_SHORTCUT)) {
        canvas.group_selection();
    } else {
        return;
    }
    ui.ctx().request_repaint();
}

fn show_group_menu(
    target: &egui::Response,
    clicked_member: Option<u64>,
    canvas: &mut CanvasLayout,
) {
    let clicked = target.secondary_clicked();
    let open = target.context_menu_opened();
    if !(clicked || open) {
        return;
    }
    let can_group = canvas.can_group_selection();
    let can_ungroup = canvas.can_ungroup_selection();
    let can_add = canvas.can_add_selection_to_group();
    let can_remove = canvas.can_remove_selection_from_group();
    if !can_group && !can_ungroup && !can_add && !can_remove && !open {
        return;
    }
    let member_key = target.id.with("group_menu_member");
    if clicked {
        target
            .ctx
            .data_mut(|data| data.insert_temp(member_key, clicked_member));
    }
    egui::Popup::context_menu(target)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let member = ui
                .data(|data| data.get_temp::<Option<u64>>(member_key))
                .flatten();
            if let Some((member, group)) = member.and_then(|id| Some((id, canvas.group_for(id)?))) {
                let color = group.color;
                if ui.button("Rename Group…").clicked() {
                    canvas.group_rename = Some(CanvasGroupRename {
                        member,
                        name: group.name.clone(),
                        focus: true,
                    });
                    ui.close();
                    ui.ctx().request_repaint();
                }
                ui.menu_button("Background Color", |ui| {
                    let mut edited = group_display_color(color);
                    if egui::color_picker::color_picker_color32(
                        ui,
                        &mut edited,
                        egui::color_picker::Alpha::Opaque,
                    ) {
                        canvas.set_group_color(member, Some([edited.r(), edited.g(), edited.b()]));
                        ui.ctx().request_repaint();
                    }
                    if ui
                        .add_enabled(color.is_some(), egui::Button::new("Reset to Default"))
                        .clicked()
                    {
                        canvas.set_group_color(member, None);
                        ui.close();
                        ui.ctx().request_repaint();
                    }
                });
            }
            if can_add && ui.button("Add to Group").clicked() {
                canvas.add_selection_to_group();
                ui.close();
                ui.ctx().request_repaint();
            }
            if can_remove && ui.button("Remove from Group").clicked() {
                canvas.remove_selection_from_group();
                ui.close();
                ui.ctx().request_repaint();
            }
            let group = egui::Button::new("Group Widgets")
                .shortcut_text(ui.ctx().format_shortcut(&GROUP_SHORTCUT));
            if ui.add_enabled(can_group, group).clicked() {
                canvas.group_selection();
                ui.close();
                ui.ctx().request_repaint();
            }
            let ungroup = egui::Button::new("Ungroup Widgets")
                .shortcut_text(ui.ctx().format_shortcut(&UNGROUP_SHORTCUT));
            if ui.add_enabled(can_ungroup, ungroup).clicked() {
                canvas.ungroup_selection();
                ui.close();
                ui.ctx().request_repaint();
            }
        });
}

fn show_group_rename(ctx: &egui::Context, canvas: &mut CanvasLayout) {
    let Some(rename) = &mut canvas.group_rename else {
        return;
    };
    let mut submit = false;
    let mut cancel = false;
    let outcome = ModalScaffold::new("canvas_group_rename", 280.0)
        .heading("Rename Group")
        .show(ctx, |ui| {
            let label = ui.label("Group name");
            let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
            let mut editor = egui::TextEdit::singleline(&mut rename.name)
                .id(egui::Id::new("canvas_group_name").with(rename.member))
                .desired_width(ui.available_width())
                .show(ui);
            let field = editor.response.response.labelled_by(label.id);
            if std::mem::take(&mut rename.focus) {
                field.request_focus();
                let selection =
                    egui::text::CCursorRange::two(editor.galley.begin(), editor.galley.end());
                editor.state.cursor.set_char_range(Some(selection));
                editor.state.store(ui.ctx(), field.id);
            }
            let valid = !rename.name.trim().is_empty();
            ui.horizontal(|ui| {
                submit = ui.add_enabled(valid, egui::Button::new("Rename")).clicked()
                    || (valid && enter && field.lost_focus());
                cancel = ui.button("Cancel").clicked();
            });
        });
    if submit {
        let member = rename.member;
        let name = std::mem::take(&mut rename.name);
        canvas.rename_group(member, &name);
    }
    if submit || cancel || outcome.should_close {
        canvas.group_rename = None;
        ctx.request_repaint();
    }
}

/// Applies the toolbar colors to the item buttons.
fn apply_item_button_visuals(vis: &mut egui::Visuals) {
    use crate::theme::{TOOLBAR_BG, TOOLBAR_BTN_ACTIVE, TOOLBAR_BTN_HOVER, TOOLBAR_TEXT};
    vis.override_text_color = Some(TOOLBAR_TEXT());
    for w in [&mut vis.widgets.inactive, &mut vis.widgets.open] {
        w.weak_bg_fill = TOOLBAR_BG();
        w.bg_fill = TOOLBAR_BG();
    }
    vis.widgets.hovered.weak_bg_fill = TOOLBAR_BTN_HOVER();
    vis.widgets.hovered.bg_fill = TOOLBAR_BTN_HOVER();
    vis.widgets.active.weak_bg_fill = TOOLBAR_BTN_ACTIVE();
    vis.widgets.active.bg_fill = TOOLBAR_BTN_ACTIVE();
}

fn item_bar_id(id: u64) -> egui::Id {
    egui::Id::new("canvas_item_bar").with(id)
}

/// Draws the bar at the top of a canvas item.
fn show_canvas_item_toolbar(
    ui: &mut egui::Ui,
    id: u64,
    item: &PanelItem,
    unavailable: Option<&str>,
    csv_available: bool,
    show_selection_menu: impl FnOnce(&mut egui::Ui),
) -> (egui::Response, CellToolbarAction) {
    let mut action = CellToolbarAction::None;

    // The bar's rect (height includes the inner margin of 6x4).
    let bar_h = DRAG_HANDLE_HEIGHT + 8.0;
    let bar_rect =
        egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), bar_h));
    let enabled = unavailable.is_none();

    ui.allocate_rect(bar_rect, egui::Sense::hover());
    ui.painter().rect_filled(
        bar_rect,
        egui::CornerRadius {
            nw: WIDGET_CORNER_RADIUS,
            ne: WIDGET_CORNER_RADIUS,
            ..egui::CornerRadius::ZERO
        },
        if enabled {
            crate::theme::CELL_TOOLBAR_BG()
        } else {
            crate::theme::WIDGET_TILE_DISABLED_BG()
        },
    );
    ui.painter().hline(
        bar_rect.x_range(),
        bar_rect.bottom() - 0.5,
        egui::Stroke::new(
            1.0,
            if enabled {
                crate::theme::BORDER_COLOR()
            } else {
                crate::theme::WIDGET_TILE_DISABLED_BORDER()
            },
        ),
    );

    // Move via dragging the bar (registered before the buttons → button clicks take priority).
    let drag_resp = ui.interact(bar_rect, item_bar_id(id), egui::Sense::click_and_drag());
    if drag_resp.dragged_by(egui::PointerButton::Primary) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if drag_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    // Maximize on double-click of the bar (excluding buttons, which are
    // registered later and sit on top in z-order).
    if drag_resp.double_clicked() && !ui.input(|input| input.modifiers.shift) {
        action = CellToolbarAction::Maximize(item.clone());
    }

    // Draw the bar's content (title + buttons) on top of the bar.
    let inner_rect = bar_rect.shrink2(egui::vec2(6.0, 4.0));
    let mut bar_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    egui::containers::Sides::new()
        .height(DRAG_HANDLE_HEIGHT)
        .shrink_left()
        .truncate()
        .show(
            &mut bar_ui,
            |ui| {
                // Selectable labels intercept the title bar's drag and context menu.
                let mut title = egui::RichText::new(item.label()).strong();
                if !enabled {
                    title = title.color(crate::theme::WIDGET_TILE_DISABLED_FG());
                }
                ui.add(egui::Label::new(title).selectable(false));
                if let Some(subtitle) = item.subtitle().filter(|_| enabled) {
                    ui.add(
                        egui::Label::new(egui::RichText::new(subtitle).weak().size(11.0))
                            .selectable(false),
                    );
                }
            },
            |ui| {
                apply_item_button_visuals(ui.visuals_mut());
                ui.spacing_mut().item_spacing.x = 4.0;
                let close_resp = ui
                    .add_sized(
                        egui::vec2(CLOSE_BUTTON_SIZE + 8.0, DRAG_HANDLE_HEIGHT),
                        egui::Button::new(egui::RichText::new("×").small()),
                    )
                    .on_hover_text("Close");
                if close_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if close_resp.clicked() {
                    action = CellToolbarAction::Close;
                }
                if let Some(menu_action) =
                    show_actions_menu_button(ui, item, csv_available, unavailable)
                {
                    action = menu_action;
                }
                show_selection_menu(ui);
            },
        );

    let drag_resp = if let Some(reason) = unavailable {
        drag_resp.on_hover_text(reason)
    } else {
        drag_resp
    };
    (drag_resp, action)
}

#[cfg(test)]
mod tests;
