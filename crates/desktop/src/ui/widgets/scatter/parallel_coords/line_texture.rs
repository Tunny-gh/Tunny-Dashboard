use std::sync::mpsc::{self, Receiver, TryRecvError};

use egui::{Color32, ColorImage, Painter, Pos2, Rect, TextureHandle, TextureOptions, Ui};

const MAX_TEXTURE_PIXELS: usize = 2_000_000;

pub(super) struct Polyline {
    pub points: Vec<Pos2>,
    pub width: f32,
    pub color: Color32,
}

#[derive(PartialEq)]
pub(super) struct TextureKey {
    pub size: [usize; 2],
    pub geometry: Vec<f32>,
    pub axes: Vec<usize>,
    pub draw_targets_revision: u64,
    pub color_axis_idx: usize,
    pub color_stops: Vec<(f32, Color32)>,
    pub colors: [Color32; 4],
    pub line_width: f32,
    pub show_infeasible: bool,
}

#[derive(Default)]
pub(super) struct LineTexture {
    ready: Option<(TextureKey, TextureHandle)>,
    pending: Option<(TextureKey, Receiver<ColorImage>)>,
}

impl LineTexture {
    pub fn show(
        &mut self,
        painter: &Painter,
        rect: Rect,
        key: TextureKey,
        lines: impl FnOnce() -> Vec<Polyline>,
    ) -> bool {
        let ctx = painter.ctx();
        if let Some((pending_key, receiver)) = &self.pending {
            match receiver.try_recv() {
                Ok(image) if pending_key == &key => {
                    self.pending = None;
                    let texture = ctx.load_texture(
                        "Parallel coordinates lines",
                        image,
                        TextureOptions::LINEAR,
                    );
                    self.ready = Some((key, texture));
                    return self.paint(painter, rect);
                }
                Ok(_) | Err(TryRecvError::Disconnected) => self.pending = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        if self
            .ready
            .as_ref()
            .is_some_and(|(ready_key, _)| ready_key == &key)
        {
            return self.paint(painter, rect);
        }
        if self.pending.is_none() {
            let (sender, receiver) = mpsc::channel();
            let lines = lines();
            let size = key.size;
            let ctx = ctx.clone();
            rayon::spawn(move || {
                if sender.send(rasterize(rect, size, &lines)).is_ok() {
                    ctx.request_repaint();
                }
            });
            self.pending = Some((key, receiver));
        }
        false
    }

    pub fn release(&mut self) {
        self.ready = None;
        if self
            .pending
            .as_ref()
            .is_some_and(|(_, receiver)| !matches!(receiver.try_recv(), Err(TryRecvError::Empty)))
        {
            self.pending = None;
        }
    }

    fn paint(&self, painter: &Painter, rect: Rect) -> bool {
        let (_, texture) = self.ready.as_ref().unwrap();
        let uv = Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0));
        painter.image(texture.id(), rect, uv, Color32::WHITE);
        true
    }
}

pub(super) fn texture_size(ui: &Ui, rect: Rect, zoom: f32) -> Option<[usize; 2]> {
    let size = rect.size() * (ui.ctx().pixels_per_point() * zoom);
    let width = size.x.ceil() as usize;
    let height = size.y.ceil() as usize;
    let max_side = ui.input(|input| input.max_texture_side);
    (width > 0
        && height > 0
        && width <= max_side
        && height <= max_side
        && width.saturating_mul(height) <= MAX_TEXTURE_PIXELS)
        .then_some([width, height])
}

fn rasterize(rect: Rect, [width, height]: [usize; 2], lines: &[Polyline]) -> ColorImage {
    let mut pixmap =
        tiny_skia::Pixmap::new(width as u32, height as u32).expect("validated texture dimensions");
    let sx = width as f32 / rect.width();
    let sy = height as f32 / rect.height();
    let transform =
        tiny_skia::Transform::from_row(sx, 0.0, 0.0, sy, -rect.min.x * sx, -rect.min.y * sy);
    let mut paint = tiny_skia::Paint::default();
    let mut stroke = tiny_skia::Stroke::default();
    for line in lines {
        if let Some((first, rest)) = line.points.split_first() {
            let mut builder = tiny_skia::PathBuilder::new();
            builder.move_to(first.x, first.y);
            for point in rest {
                builder.line_to(point.x, point.y);
            }
            if let Some(path) = builder.finish() {
                let [r, g, b, a] = line.color.to_srgba_unmultiplied();
                paint.set_color_rgba8(r, g, b, a);
                stroke.width = line.width;
                pixmap.stroke_path(&path, &paint, &stroke, transform, None);
            }
        }
    }
    ColorImage::from_rgba_premultiplied([width, height], pixmap.data())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raster_layer_preserves_transparency_and_foreground_line_order() {
        let rect = Rect::from_min_size(egui::pos2(100.0, 200.0), egui::vec2(16.0, 16.0));
        let image = rasterize(
            rect,
            [32, 32],
            &[
                Polyline {
                    points: vec![egui::pos2(102.0, 208.0), egui::pos2(114.0, 208.0)],
                    width: 2.0,
                    color: Color32::RED,
                },
                Polyline {
                    points: vec![egui::pos2(108.0, 202.0), egui::pos2(108.0, 214.0)],
                    width: 2.0,
                    color: Color32::BLUE,
                },
            ],
        );
        assert_eq!(image[(0, 0)], Color32::TRANSPARENT);
        assert_eq!(image[(8, 16)], Color32::RED);
        assert_eq!(image[(16, 16)], Color32::BLUE);
    }
}
