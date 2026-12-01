use std::ops::RangeInclusive;

use egui::{Color32, Pos2, Shape, Ui};
use egui_plot::{
    ClosestElem, Line, PlotBounds, PlotGeometry, PlotItem, PlotItemBase, PlotTransform, PlotUi,
    Points,
};

const MAX_SOFTWARE_RESIZE_MARKERS: usize = 256;

pub(crate) trait PlotRendering<'a> {
    fn points_with_preview(&mut self, preview: bool, points: Points<'a>);
    fn best_value_line(&mut self, line: Line<'a>);
}

impl<'a> PlotRendering<'a> for PlotUi<'a> {
    fn points_with_preview(&mut self, preview: bool, points: Points<'a>) {
        if preview && PlotItem::color(&points) != Color32::TRANSPARENT {
            self.add(PlotItemRendering(points, Paint::SampleMarkers));
        } else {
            self.points(points);
        }
    }

    fn best_value_line(&mut self, line: Line<'a>) {
        self.add(PlotItemRendering(line, Paint::SimplifyBestValue));
    }
}

/// Keep plot bounds, hover, and legend identity on the original series.
struct PlotItemRendering<T>(T, Paint);

enum Paint {
    SampleMarkers,
    SimplifyBestValue,
}

impl<T: PlotItem> PlotItem for PlotItemRendering<T> {
    fn shapes(&self, ui: &Ui, transform: &PlotTransform, shapes: &mut Vec<Shape>) {
        let start = shapes.len();
        self.0.shapes(ui, transform, shapes);
        match self.1 {
            Paint::SampleMarkers => {
                sample_visible_markers(shapes, start, ui.clip_rect().intersect(*transform.frame()));
            }
            Paint::SimplifyBestValue => {
                for shape in &mut shapes[start..] {
                    if let Shape::Path(path) = shape {
                        omit_plateau_interiors(&mut path.points);
                    }
                }
            }
        }
    }

    fn initialize(&mut self, x_range: RangeInclusive<f64>) {
        self.0.initialize(x_range);
    }

    fn color(&self) -> Color32 {
        PlotItem::color(&self.0)
    }

    fn geometry(&self) -> PlotGeometry<'_> {
        self.0.geometry()
    }

    fn find_closest(&self, point: Pos2, transform: &PlotTransform) -> Option<ClosestElem> {
        self.0.find_closest(point, transform)
    }

    fn bounds(&self) -> PlotBounds {
        self.0.bounds()
    }

    fn base(&self) -> &PlotItemBase {
        self.0.base()
    }

    fn base_mut(&mut self) -> &mut PlotItemBase {
        self.0.base_mut()
    }
}

fn sample_visible_markers(shapes: &mut Vec<Shape>, start: usize, clip: egui::Rect) {
    if shapes.len() - start <= MAX_SOFTWARE_RESIZE_MARKERS {
        return;
    }
    let visible = |shape: &Shape| clip.intersects(shape.visual_bounding_rect());
    let count = shapes[start..]
        .iter()
        .filter(|shape| visible(shape))
        .count();
    let step = count.div_ceil(MAX_SOFTWARE_RESIZE_MARKERS).max(1);
    let mut kept = start;
    let mut seen = 0_usize;
    for index in start..shapes.len() {
        if visible(&shapes[index]) {
            if seen.is_multiple_of(step) {
                shapes.swap(kept, index);
                kept += 1;
            }
            seen += 1;
        }
    }
    shapes.truncate(kept);
}

// A plateau is the same stroked path when drawn as one segment.
fn omit_plateau_interiors(points: &mut Vec<Pos2>) {
    if points.len() < 3 {
        return;
    }
    let last = points.len() - 1;
    let mut kept = 1;
    for i in 1..last {
        let (previous, point, next) = (points[kept - 1], points[i], points[i + 1]);
        let between = (previous.x <= point.x && point.x <= next.x)
            || (next.x <= point.x && point.x <= previous.x);
        if point.y.is_finite() && previous.y == point.y && point.y == next.y && between {
            continue;
        }
        points[kept] = point;
        kept += 1;
    }
    points[kept] = points[last];
    points.truncate(kept + 1);
}

#[cfg(test)]
mod tests {
    use super::*;

    const MARKER: Color32 = Color32::RED;

    fn draw(preview: bool, data: Vec<[f64; 2]>) -> (PlotBounds, usize) {
        let ctx = egui::Context::default();
        let mut bounds = PlotBounds::NOTHING;
        let output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(580.0, 350.0),
                )),
                ..Default::default()
            },
            |ui| {
                let points = Points::new("Trials", data.clone()).color(MARKER);
                let response = egui_plot::Plot::new("preview").show(ui, |plot| {
                    plot.points_with_preview(preview, points);
                });
                bounds = *response.transform.bounds();
            },
        );
        let count = output
            .shapes
            .iter()
            .filter(
                |clipped| matches!(&clipped.shape, Shape::Circle(circle) if circle.fill == MARKER),
            )
            .count();
        (bounds, count)
    }

    #[test]
    fn resizing_limits_background_marks_without_changing_plot_bounds() {
        let data: Vec<_> = (0..1_024)
            .map(|i| [f64::from(i), f64::from(i % 5)])
            .collect();
        let (full_bounds, full_count) = draw(false, data.clone());
        let (preview_bounds, preview_count) = draw(true, data);
        assert_eq!(preview_bounds, full_bounds);
        assert_eq!(full_count, 1_024);
        assert_eq!(preview_count, MAX_SOFTWARE_RESIZE_MARKERS);
        assert_eq!(draw(true, vec![[0.0, 1.0], [1.0, 0.0]]).1, 2);
    }

    #[test]
    fn best_value_keeps_plateau_endpoints_and_turns() {
        let [a, b, c, d, e, f] = [(0., 4.), (1., 4.), (2., 4.), (3., 1.), (4., 1.), (3., 1.)]
            .map(|(x, y)| egui::pos2(x, y));
        let mut points = vec![a, b, c, d, e, f];
        omit_plateau_interiors(&mut points);
        assert_eq!(points, [a, c, d, e, f]);
    }
}
