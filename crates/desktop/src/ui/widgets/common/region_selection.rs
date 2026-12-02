use egui::{PointerButton, Pos2, Rect, Stroke};
use egui_plot::{PlotPoint, PlotResponse};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum RegionTool {
    #[default]
    Rectangle,
    Lasso,
}

impl RegionTool {
    pub(crate) fn controls(&mut self, ui: &mut egui::Ui) {
        ui.selectable_value(self, Self::Rectangle, "Rectangle")
            .on_hover_text("Left-drag to select trials in a rectangle");
        ui.selectable_value(self, Self::Lasso, "Lasso")
            .on_hover_text("Left-drag to draw an outline around trials");
    }
}

#[derive(Clone, Default)]
struct DragRegion {
    tool: RegionTool,
    points: Vec<Pos2>,
}

impl DragRegion {
    fn rectangle(&self) -> Rect {
        Rect::from_two_pos(self.points[0], *self.points.last().unwrap())
    }

    fn contains(&self, point: Pos2) -> bool {
        match self.tool {
            RegionTool::Rectangle => self.rectangle().contains(point),
            RegionTool::Lasso => polygon_contains(&self.points, point),
        }
    }
}

#[derive(Default)]
pub(crate) struct RegionSelection {
    pub(crate) tool: RegionTool,
    pub(crate) selected: Option<Vec<u32>>,
}

impl RegionSelection {
    pub(crate) fn interact<R>(
        &mut self,
        ui: &egui::Ui,
        plot: &PlotResponse<R>,
        points: impl IntoIterator<Item = (u32, usize, [f64; 2])>,
    ) {
        self.interact_visible(ui, plot, None, points, |_, _, _| true);
    }

    pub(crate) fn interact_visible<R>(
        &mut self,
        ui: &egui::Ui,
        plot: &PlotResponse<R>,
        plot_name: Option<&str>,
        points: impl IntoIterator<Item = (u32, usize, [f64; 2])>,
        mut visible: impl FnMut(u32, usize, &egui_plot::PlotMemory) -> bool,
    ) {
        let response = &plot.response;
        let draft_id = response.id.with("trial_region");
        let frame = *plot.transform.frame();
        let clip = frame.intersect(ui.clip_rect());
        let (pointer, origin, pressed, cancel) = ui.input(|input| {
            (
                input.pointer.latest_pos(),
                input.pointer.press_origin(),
                input.pointer.primary_down(),
                input.key_pressed(egui::Key::Escape),
            )
        });
        let to_local = response
            .ctx
            .layer_transform_from_global(response.layer_id)
            .unwrap_or_default();
        let stopped = response.drag_stopped_by(PointerButton::Primary);
        let draft = ui.data_mut(|data| data.remove_temp::<DragRegion>(draft_id));
        if cancel || (!pressed && !stopped) {
            return;
        }
        let mut draft = if response.drag_started_by(PointerButton::Primary) {
            origin
                .map(|origin| to_local * origin)
                .filter(|&origin| clip.contains(origin))
                .map(|origin| DragRegion {
                    tool: self.tool,
                    points: vec![origin],
                })
        } else {
            draft
        };
        let Some(mut draft) = draft.take() else {
            return;
        };

        if let Some(pointer) = pointer.map(|pointer| to_local * pointer) {
            let pointer = frame.clamp(pointer);
            match draft.tool {
                RegionTool::Rectangle => {
                    draft.points.truncate(1);
                    draft.points.push(pointer);
                }
                RegionTool::Lasso => {
                    let distance = draft.points.last().unwrap().distance_sq(pointer);
                    if distance >= 1.0 || (stopped && distance > 0.0) {
                        draft.points.push(pointer);
                    }
                }
            }
        }

        if stopped {
            let bounds = match draft.tool {
                RegionTool::Rectangle => draft.rectangle(),
                RegionTool::Lasso if has_polygon_area(&draft.points) => {
                    Rect::from_points(&draft.points)
                }
                RegionTool::Lasso => return,
            };
            if !bounds.is_positive() {
                return;
            }
            let bounds = bounds.intersect(clip);
            let memory = plot_name
                .and_then(|name| {
                    let id = ui.make_persistent_id(egui::Id::new(name));
                    egui_plot::PlotMemory::load(ui.ctx(), id)
                })
                .filter(|memory| !memory.hidden_items.is_empty());
            self.selected = Some(
                points
                    .into_iter()
                    .filter_map(|(id, row, [x, y])| {
                        let point = plot.transform.position_from_point(&PlotPoint::new(x, y));
                        (bounds.contains(point)
                            && draft.contains(point)
                            && memory
                                .as_ref()
                                .is_none_or(|memory| visible(id, row, memory)))
                        .then_some(id)
                    })
                    .collect(),
            );
        } else {
            let painter = ui.painter().with_clip_rect(clip);
            let accent = crate::theme::ACCENT_BLUE();
            let stroke = Stroke::new(1.0, accent);
            match draft.tool {
                RegionTool::Rectangle => {
                    painter.rect(
                        draft.rectangle(),
                        0.0,
                        accent.gamma_multiply(0.15),
                        stroke,
                        egui::StrokeKind::Inside,
                    );
                }
                RegionTool::Lasso if draft.points.len() >= 2 => {
                    painter.add(egui::Shape::closed_line(draft.points.clone(), stroke));
                }
                RegionTool::Lasso => {}
            }
            ui.data_mut(|data| data.insert_temp(draft_id, draft));
        }
    }
}

fn has_polygon_area(points: &[Pos2]) -> bool {
    let [start, second, rest @ ..] = points else {
        return false;
    };
    let edge = *second - *start;
    rest.iter().any(|point| {
        let offset = *point - *start;
        edge.x * offset.y != edge.y * offset.x
    })
}

fn polygon_contains(polygon: &[Pos2], point: Pos2) -> bool {
    let mut inside = false;
    for (&start, &end) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        let edge = end - start;
        let offset = point - start;
        let along = offset.dot(edge);
        let cross = edge.x * offset.y - edge.y * offset.x;
        if edge.length_sq() > 0.0 && cross == 0.0 && (0.0..=edge.length_sq()).contains(&along) {
            return true;
        }
        if (start.y > point.y) != (end.y > point.y)
            && point.x < start.x + (point.y - start.y) * edge.x / edge.y
        {
            inside = !inside;
        }
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::widgets::common::plot_nav::UnifiedNav;
    use egui::{pos2, Event, Modifiers, RawInput};

    #[test]
    fn primary_drags_select_trials_in_the_plot_and_respect_hidden_series() {
        let points = [(7, 0, [2.0, 2.0]), (11, 1, [5.0, 6.0]), (19, 2, [8.0, 8.0])];
        let ctx = egui::Context::default();
        let label = "trial_plot";
        let mut plot_id = None;
        let mut transform = None;
        let mut frame = |tool, events| {
            let mut region = RegionSelection {
                tool,
                selected: None,
            };
            let _ = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_max(Pos2::ZERO, pos2(400.0, 400.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    plot_id = Some(ui.make_persistent_id(egui::Id::new(label)));
                    let response = egui_plot::Plot::new(label)
                        .unified_nav()
                        .allow_boxed_zoom(false)
                        .include_x(0.0)
                        .include_x(10.0)
                        .include_y(0.0)
                        .include_y(10.0)
                        .show(ui, |plot| {
                            plot.points(egui_plot::Points::new(
                                "Shown",
                                vec![[2.0, 2.0], [8.0, 8.0]],
                            ));
                            plot.points(egui_plot::Points::new("Hidden", vec![[5.0, 6.0]]));
                        });
                    region.interact_visible(ui, &response, Some(label), points, |id, _, memory| {
                        id != 11 || !memory.hidden_items.contains(&egui::Id::new("Hidden"))
                    });
                    transform = Some(response.transform);
                },
            );
            (region.selected, transform.unwrap(), plot_id.unwrap())
        };
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let rectangle = RegionTool::Rectangle;
        frame(rectangle, vec![]);
        let (_, transform, plot_id) = frame(rectangle, vec![]);
        let at = |x, y| transform.position_from_point(&PlotPoint::new(x, y));
        let start = at(1.0, 1.0);
        let end = at(6.0, 7.0);
        frame(rectangle, vec![button(start, true)]);
        frame(rectangle, vec![Event::PointerMoved(end)]);
        assert_eq!(
            frame(rectangle, vec![button(end, false)]).0,
            Some(vec![7, 11])
        );

        let mut memory = egui_plot::PlotMemory::load(&ctx, plot_id).unwrap();
        memory.hidden_items.insert(egui::Id::new("Hidden"));
        memory.store(&ctx, plot_id);
        frame(rectangle, vec![button(start, true)]);
        frame(rectangle, vec![Event::PointerMoved(end)]);
        assert_eq!(frame(rectangle, vec![button(end, false)]).0, Some(vec![7]));

        let mut memory = egui_plot::PlotMemory::load(&ctx, plot_id).unwrap();
        memory.hidden_items.clear();
        memory.store(&ctx, plot_id);
        assert_eq!(frame(RegionTool::Lasso, vec![button(start, true)]).0, None);
        let a = at(9.0, 1.0);
        let b = at(1.0, 9.0);
        frame(RegionTool::Lasso, vec![Event::PointerMoved(a)]);
        frame(RegionTool::Lasso, vec![Event::PointerMoved(b)]);
        assert_eq!(
            frame(RegionTool::Lasso, vec![button(start, false)]).0,
            Some(vec![7])
        );
    }
}
