//! Shared navigation settings for 2D charts.
//!
//! Trial plots reserve primary gestures for selection and middle gestures for zoom.
//! All plots use right-drag pan and cursor-centered wheel zoom.

use super::log_scale::LogAxes;

/// Extension trait that applies the unified navigation settings to `egui_plot::Plot`.
///
/// Pair `trial_nav` with [`apply_trial_navigation`] and `unified_nav` with [`apply_wheel_zoom`].
pub(crate) trait UnifiedNav {
    fn unified_nav(self) -> Self;
    fn trial_nav(self, ui: &egui::Ui, axes: LogAxes) -> Self;
}

impl UnifiedNav for egui_plot::Plot<'_> {
    fn unified_nav(self) -> Self {
        self.boxed_zoom_pointer_button(egui::PointerButton::Primary)
            .pan_pointer_button(egui::PointerButton::Secondary)
            .allow_double_click_reset(true)
            .allow_scroll(false)
    }

    fn trial_nav(self, ui: &egui::Ui, axes: LogAxes) -> Self {
        axes.plot(ui, self.unified_nav())
            .boxed_zoom_pointer_button(egui::PointerButton::Middle)
            .allow_double_click_reset(false)
    }
}

pub(crate) fn apply_trial_navigation(plot_ui: &mut egui_plot::PlotUi<'_>, axes: LogAxes) {
    let key = plot_ui.response().id.with("log_axes");
    let changed = plot_ui.ctx().data_mut(|data| {
        let previous = data.get_temp::<LogAxes>(key);
        data.insert_temp(key, axes);
        previous.is_some_and(|old| old != axes)
    });
    if changed
        || plot_ui
            .response()
            .double_clicked_by(egui::PointerButton::Middle)
    {
        plot_ui.set_auto_bounds(true);
    } else {
        apply_wheel_zoom(plot_ui);
    }
}

/// Applies a wheel action as a zoom centered on the cursor position.
///
/// In egui, the wheel alone maps to `smooth_scroll_delta` (for panning); it only becomes
/// `zoom_delta` for Ctrl+wheel / pinch. Since we want wheel = zoom uniformly on charts, while
/// hovering over the plot we consume the scroll input and convert it into a zoom
/// (this also suppresses the parent container's scrolling).
pub fn apply_wheel_zoom(plot_ui: &mut egui_plot::PlotUi<'_>) {
    if !plot_ui.response().hovered() {
        return;
    }
    let scroll_y = plot_ui.ctx().input_mut(|i| {
        let y = i.smooth_scroll_delta.y;
        i.smooth_scroll_delta = egui::Vec2::ZERO;
        y
    });
    if scroll_y != 0.0 {
        // Same sensitivity as egui's Ctrl+wheel zoom (2^(delta/200)).
        let factor = 2.0_f32.powf(scroll_y / 200.0);
        plot_ui.zoom_bounds_around_hovered(egui::Vec2::splat(factor));
    }
}
