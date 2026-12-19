use super::widgets::scatter_3d::{setup_3d_canvas, ArcballCamera};
use eframe::{egui_wgpu, wgpu};
use tdashboard_io::artifact_mesh::TriangleMesh;

pub(crate) fn run(mesh: TriangleMesh, filename: &str) -> Result<(), String> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("{filename} — Tunny Artifact Preview"))
            .with_inner_size([900., 650.]),
        renderer: eframe::Renderer::Wgpu,
        depth_buffer: 24,
        ..Default::default()
    };
    eframe::run_native(
        "Tunny Artifact Preview",
        options,
        Box::new(move |cc| {
            let render = cc
                .wgpu_render_state
                .as_ref()
                .ok_or("Missing wgpu renderer")?;
            Ok(Box::new(Viewer {
                camera: ArcballCamera::isometric_default(),
                draw: Draw::new(render, mesh),
            }))
        }),
    )
    .map_err(|e| e.to_string())
}

struct Viewer {
    camera: ArcballCamera,
    draw: Draw,
}

impl eframe::App for Viewer {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Reset view").clicked() {
                    self.camera = ArcballCamera::isometric_default();
                }
                ui.label(format!("{} triangles", self.draw.count / 3));
                ui.separator();
                ui.label("Right-drag to rotate · Middle-drag or Shift + right-drag to pan · Scroll to zoom");
            });
            let (painter, rect, ..) = setup_3d_canvas(ui, &mut self.camera);
            if !rect.is_positive() {
                return;
            }
            let scale = rect.size().min_elem() * 0.9 * self.camera.zoom / 3.;
            let [x, y] = self.camera.pan;
            let [qx, qy, qz, qw] = self.camera.rotation;
            let data = [
                qx, qy, qz, qw,
                scale / rect.width(), scale / rect.height(),
                2. * x / rect.width(), -2. * y / rect.height(),
            ].map(f32::to_ne_bytes);
            if let Some(render) = frame.wgpu_render_state() {
                render.queue.write_buffer(&self.draw.camera, 0, data.as_flattened());
                painter.add(egui_wgpu::Callback::new_paint_callback(rect, self.draw.clone()));
            }
        });
    }
}

#[derive(Clone)]
struct Draw {
    pipeline: wgpu::RenderPipeline,
    vertices: wgpu::Buffer,
    count: u32,
    camera: wgpu::Buffer,
    group: wgpu::BindGroup,
}

impl Draw {
    fn new(render: &egui_wgpu::RenderState, mesh: TriangleMesh) -> Self {
        let device = &render.device;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Artifact mesh"),
            source: wgpu::ShaderSource::Wgsl(include_str!("mesh_viewer.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Artifact mesh"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: 12,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(render.target_format.into())],
            }),
            primitive: Default::default(),
            multisample: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth24Plus,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multiview_mask: None,
            cache: None,
        });
        let camera = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Camera"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera.as_entire_binding(),
            }],
        });
        let count = mesh.vertices.len() as u32;
        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Mesh vertices"),
            size: u64::from(count) * 12,
            usage: wgpu::BufferUsages::VERTEX,
            mapped_at_creation: true,
        });
        {
            let mut bytes = vertices.slice(..).get_mapped_range_mut();
            for (i, value) in mesh.vertices.iter().flatten().enumerate() {
                bytes
                    .slice(i * 4..i * 4 + 4)
                    .copy_from_slice(&value.to_ne_bytes());
            }
        }
        vertices.unmap();
        Self {
            pipeline,
            vertices,
            count,
            camera,
            group,
        }
    }
}

impl egui_wgpu::CallbackTrait for Draw {
    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        _: &egui_wgpu::CallbackResources,
    ) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.draw(0..self.count, 0..1);
    }
}
