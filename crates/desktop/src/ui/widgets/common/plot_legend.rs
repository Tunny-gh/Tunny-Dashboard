use std::cell::Cell;
use std::ops::{Range, RangeInclusive};
use std::rc::Rc;

use egui::{Align2, Color32, Id, Pos2, Rect, Shape, Ui};
use egui_plot::{
    Corner, Legend, Plot, PlotBounds, PlotGeometry, PlotItem, PlotItemBase, PlotResponse,
    PlotTransform, PlotUi,
};

pub trait AutoLegend<'a> {
    fn show_with_auto_legend<R>(
        self,
        ui: &mut Ui,
        build: impl FnOnce(&mut PlotUi<'a>) -> R + 'a,
    ) -> PlotResponse<R>;
}

impl<'a> AutoLegend<'a> for Plot<'a> {
    fn show_with_auto_legend<R>(
        self,
        ui: &mut Ui,
        build: impl FnOnce(&mut PlotUi<'a>) -> R + 'a,
    ) -> PlotResponse<R> {
        let key = ui.next_auto_id().with("auto_legend");
        let corner = ui
            .data(|data| data.get_temp::<Corner>(key))
            .unwrap_or(Corner::RightTop);
        let series_shapes = Rc::new(Cell::new(0..0));
        let response = self.legend(Legend::default().position(corner)).show(ui, {
            let series_shapes = Rc::clone(&series_shapes);
            move |plot_ui| {
                plot_ui.add(ShapeBoundary::new(Rc::clone(&series_shapes), false));
                let result = build(plot_ui);
                plot_ui.add(ShapeBoundary::new(series_shapes, true));
                result
            }
        });
        let series_shapes = series_shapes.take();
        if series_shapes.is_empty() {
            return response;
        }

        let pointer = ui.input(|input| input.pointer.latest_pos());
        let plot_rect = *response.transform.frame();
        let next = ui.ctx().graphics(|graphics| {
            let list = graphics.get(ui.layer_id())?;

            // The native legend is painted after the plot items and anchored
            // a few points inside the plot. Use its painted size so long or
            // multi-line series names get the same space used for hit testing.
            let anchor = alignment(corner);
            let plot_anchor = anchor.pos_in_rect(&plot_rect);
            let legend_rect = list
                .all_entries()
                .skip(series_shapes.end)
                .filter_map(|entry| {
                    let Shape::Rect(shape) = &entry.shape else {
                        return None;
                    };
                    let inset = anchor.pos_in_rect(&shape.rect) - plot_anchor;
                    (inset.abs().max_elem() <= 8.0).then_some(shape.rect)
                })
                .last()?;
            if pointer.is_some_and(|pos| legend_rect.contains(pos)) {
                return None;
            }

            let inset = (anchor.pos_in_rect(&legend_rect) - plot_anchor).abs();
            let frame = plot_rect.shrink2(inset);
            let mut best = corner;
            let mut fewest = usize::MAX;
            for candidate in std::iter::once(corner).chain(Corner::all().filter(|c| *c != corner)) {
                let anchor = alignment(candidate);
                let rect = anchor.anchor_size(anchor.pos_in_rect(&frame), legend_rect.size());
                let overlaps = list
                    .all_entries()
                    .skip(series_shapes.start)
                    .take(series_shapes.len())
                    .filter(|entry| overlaps_shape(rect.intersect(entry.clip_rect), &entry.shape))
                    .take(fewest)
                    .count();
                if overlaps < fewest {
                    best = candidate;
                    fewest = overlaps;
                }
                if fewest == 0 {
                    break;
                }
            }
            Some(best)
        });
        if let Some(next) = next.filter(|next| *next != corner) {
            // Legend placement is a Plot builder option, so apply the result
            // on the next frame using the same native legend and plot memory.
            ui.data_mut(|data| data.insert_temp(key, next));
            ui.ctx().request_repaint();
        }
        response
    }
}

/// Records where series shapes start and end in the plot's paint list.
/// This excludes the grid, pointer guides, and series hidden by the legend.
struct ShapeBoundary {
    base: PlotItemBase,
    indices: Rc<Cell<Range<usize>>>,
    end: bool,
}

impl ShapeBoundary {
    fn new(indices: Rc<Cell<Range<usize>>>, end: bool) -> Self {
        Self {
            base: PlotItemBase::new(String::new()),
            indices,
            end,
        }
    }
}

impl PlotItem for ShapeBoundary {
    fn shapes(&self, ui: &Ui, _: &PlotTransform, shapes: &mut Vec<Shape>) {
        if self.end {
            // egui_plot appends the collected shapes to this paint list.
            let offset = ui.ctx().graphics(|graphics| {
                graphics
                    .get(ui.layer_id())
                    .map_or(0, |list| list.next_idx().0)
            });
            self.indices
                .set((offset + self.indices.take().start)..(offset + shapes.len()));
        } else {
            self.indices.set(shapes.len()..shapes.len());
        }
    }

    fn initialize(&mut self, _: RangeInclusive<f64>) {}

    fn color(&self) -> Color32 {
        Color32::TRANSPARENT
    }

    fn highlighted(&self) -> bool {
        // egui_plot sorts highlighted items last, including on legend hover.
        self.end
    }

    fn allow_hover(&self) -> bool {
        false
    }

    fn geometry(&self) -> PlotGeometry<'_> {
        PlotGeometry::None
    }

    fn bounds(&self) -> PlotBounds {
        PlotBounds::NOTHING
    }

    fn base(&self) -> &PlotItemBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut PlotItemBase {
        &mut self.base
    }

    fn id(&self) -> Id {
        // Other plot items can be unnamed and share the default ID for "".
        Id::new(("auto_legend_shape_boundary", self.end))
    }
}

fn alignment(corner: Corner) -> Align2 {
    match corner {
        Corner::LeftTop => Align2::LEFT_TOP,
        Corner::RightTop => Align2::RIGHT_TOP,
        Corner::LeftBottom => Align2::LEFT_BOTTOM,
        Corner::RightBottom => Align2::RIGHT_BOTTOM,
    }
}

fn overlaps_shape(rect: Rect, shape: &Shape) -> bool {
    if !rect.is_positive() {
        return false;
    }
    match shape {
        Shape::LineSegment { points, stroke } => {
            !stroke.is_empty()
                && crosses_rect(rect.expand(stroke.width / 2.0), points[0], points[1])
        }
        Shape::Path(path) if path.fill == Color32::TRANSPARENT && !path.stroke.is_empty() => {
            let rect = rect.expand(path.stroke.width / 2.0);
            path.points
                .windows(2)
                .any(|pair| crosses_rect(rect, pair[0], pair[1]))
                || (path.closed
                    && path
                        .points
                        .first()
                        .zip(path.points.last())
                        .is_some_and(|(&first, &last)| crosses_rect(rect, first, last)))
        }
        Shape::Vec(shapes) => shapes.iter().any(|shape| overlaps_shape(rect, shape)),
        _ => rect.intersects(shape.visual_bounding_rect()),
    }
}

fn crosses_rect(rect: Rect, from: Pos2, to: Pos2) -> bool {
    if !from.is_finite() || !to.is_finite() || !rect.intersects(Rect::from_two_pos(from, to)) {
        return false;
    }
    // Intersect the parameter ranges where the segment lies inside each axis.
    let (mut enter, mut exit) = (0.0_f64, 1.0_f64);
    for axis in 0..2 {
        let start = f64::from(from[axis]);
        let delta = f64::from(to[axis]) - start;
        if delta != 0.0 {
            let a = (f64::from(rect.min[axis]) - start) / delta;
            let b = (f64::from(rect.max[axis]) - start) / delta;
            enter = enter.max(a.min(b));
            exit = exit.min(a.max(b));
        }
    }
    enter <= exit
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2, Context, Event, FullOutput, RawInput, Stroke};
    use egui_plot::Line;

    const SERIES: &str = "Best Value";
    const PLOT_ID: &str = "legend_test_plot";
    const SERIES_COLOR: Color32 = Color32::from_rgb(37, 167, 90);
    fn full_view() -> PlotBounds {
        PlotBounds::from_min_max([0.0, 0.0], [10.0, 10.0])
    }

    fn draw(
        ctx: &Context,
        bounds: PlotBounds,
        line: Vec<[f64; 2]>,
        events: Vec<Event>,
    ) -> (FullOutput, Rect, Id) {
        let mut frame = Rect::NOTHING;
        let mut plot_id = Id::NULL;
        let output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(500.0, 280.0))),
                events,
                ..Default::default()
            },
            |ui| {
                plot_id = ui.make_persistent_id(Id::new(PLOT_ID));
                frame = *Plot::new(PLOT_ID)
                    .show_axes(false)
                    .show_with_auto_legend(ui, |plot_ui| {
                        plot_ui.set_plot_bounds(bounds);
                        plot_ui.line(Line::new(SERIES, line.clone()).color(SERIES_COLOR));
                    })
                    .transform
                    .frame();
            },
        );
        (output, frame, plot_id)
    }

    fn legend_label(output: &FullOutput) -> Pos2 {
        output
            .shapes
            .iter()
            .find_map(|entry| match &entry.shape {
                Shape::Text(text) if text.galley.text() == SERIES => {
                    Some(text.pos + text.galley.size() * 0.5)
                }
                _ => None,
            })
            .unwrap()
    }

    #[test]
    fn legend_uses_the_empty_corner_for_rising_and_falling_history() {
        for (plateau, expected_top) in [(9.8, false), (0.2, true)] {
            let ctx = Context::default();
            let line = vec![[0.0, 5.0], [0.25, plateau], [11.0, plateau]];
            draw(&ctx, full_view(), line.clone(), vec![]);
            let (output, frame, _) = draw(&ctx, full_view(), line, vec![]);

            let label = legend_label(&output);
            assert_eq!(
                label.y < frame.center().y,
                expected_top,
                "{plateau}: {label:?}"
            );
            if expected_top {
                assert!(label.x > frame.center().x);
            }
        }
    }

    #[test]
    fn legend_tracks_zoom_and_keeps_series_clickable() {
        let ctx = Context::default();
        let line = vec![[0.0, 5.0], [2.0, 8.0], [11.0, 8.0]];
        let zoomed = PlotBounds::from_min_max([0.0, 6.0], [10.0, 8.1]);
        let (output, frame, id) = draw(&ctx, full_view(), line.clone(), vec![]);
        let target = legend_label(&output);
        assert!(target.x > frame.center().x);

        let click = |pressed| Event::PointerButton {
            pos: target,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        draw(
            &ctx,
            zoomed,
            line.clone(),
            vec![Event::PointerMoved(target)],
        );
        draw(&ctx, zoomed, line.clone(), vec![click(true)]);
        draw(&ctx, zoomed, line.clone(), vec![click(false)]);
        let hidden = || {
            egui_plot::PlotMemory::load(&ctx, id)
                .unwrap()
                .hidden_items
                .contains(&Id::new(SERIES))
        };
        assert!(hidden());

        let (output, _, _) = draw(&ctx, zoomed, line.clone(), vec![Event::PointerGone]);
        assert_eq!(legend_label(&output), target);
        draw(
            &ctx,
            zoomed,
            line.clone(),
            vec![Event::PointerMoved(target)],
        );
        draw(&ctx, zoomed, line.clone(), vec![click(true)]);
        draw(&ctx, zoomed, line.clone(), vec![click(false)]);
        assert!(!hidden());

        draw(&ctx, zoomed, line.clone(), vec![Event::PointerGone]);
        let (output, frame, _) = draw(&ctx, zoomed, line, vec![]);
        let label = legend_label(&output);
        assert!(label.y > frame.center().y, "{label:?}, {frame:?}");
    }

    #[test]
    fn diagonal_bounding_box_does_not_count_as_a_line_overlap() {
        let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(10.0, 10.0));
        let stroke = Stroke::new(1.0, SERIES_COLOR);
        let misses = Shape::line_segment([pos2(-4.0, 2.0), pos2(2.0, -4.0)], stroke);
        let crosses = Shape::line_segment([pos2(-5.0, 5.0), pos2(15.0, 5.0)], stroke);
        assert!(!overlaps_shape(rect, &misses));
        assert!(overlaps_shape(rect, &crosses));
    }
}
