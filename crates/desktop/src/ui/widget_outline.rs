use egui::epaint::{tessellator::path::rounded_rectangle, CornerRadiusF32};

pub(super) const WIDGET_CORNER_RADIUS: u8 = 10;

pub(super) fn fading_outline(
    rect: egui::Rect,
    corner_radius: f32,
    fade_width: f32,
    color: egui::Color32,
) -> egui::Mesh {
    let radius = corner_radius.min(rect.size().min_elem() / 2.0);
    let mut outline = Vec::new();
    rounded_rectangle(&mut outline, rect, CornerRadiusF32::same(radius));
    let corner_centers = rect.shrink(radius);
    let mut mesh = egui::Mesh::default();
    for point in outline {
        // A shared normal keeps the fade the same width on the sides and rounded corners.
        let outward = (point - corner_centers.clamp(point)).normalized();
        mesh.colored_vertex(point, color);
        mesh.colored_vertex(point + outward * fade_width, egui::Color32::TRANSPARENT);
    }
    let vertex_count = mesh.vertices.len() as u32;
    for inner in (0..vertex_count).step_by(2) {
        let next = (inner + 2) % vertex_count;
        mesh.add_triangle(inner, inner + 1, next);
        mesh.add_triangle(next, inner + 1, next + 1);
    }
    mesh
}
