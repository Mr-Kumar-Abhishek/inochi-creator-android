use std::sync::Arc;
use std::time::Instant;

use glam::Vec2;
use inochi_core::{NodeKind, UndoAction};
use inochi_render::{OverlayOptions, PuppetRenderer};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{Touch, TouchPhase, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowAttributes, WindowId};

use crate::jni_bridge::drain_file_events;
use crate::state::{EditorMode, EditorState};
use crate::ui::draw_editor_ui;

struct GpuState {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    puppet_renderer: PuppetRenderer,
    egui_ctx: egui::Context,
    egui_state: egui_winit::State,
    egui_renderer: egui_wgpu::Renderer,
}

impl GpuState {
    fn new(window: Arc<Window>) -> Result<Self, String> {
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN | wgpu::Backends::GL,
            ..Default::default()
        });

        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| format!("create_surface failed: {e}"))?;

        let adapter = pollster_block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .ok_or_else(|| "No compatible GPU adapter found".to_string())?;

        let (device, queue) = pollster_block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("inochi_device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                    .using_resolution(adapter.limits()),
                memory_hints: wgpu::MemoryHints::default(),
            },
            None,
        ))
        .map_err(|e| format!("request_device failed: {e}"))?;

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width,
            height,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let puppet_renderer = PuppetRenderer::new(&device, &queue, format);

        let egui_ctx = egui::Context::default();
        let egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            egui::ViewportId::ROOT,
            window.as_ref(),
            Some(window.scale_factor() as f32),
            None,
            None,
        );
        let egui_renderer = egui_wgpu::Renderer::new(&device, format, None, 1, false);

        Ok(Self {
            window,
            surface,
            device,
            queue,
            config,
            puppet_renderer,
            egui_ctx,
            egui_state,
            egui_renderer,
        })
    }

    fn resize(&mut self, new_size: PhysicalSize<u32>) {
        if new_size.width > 0 && new_size.height > 0 {
            self.config.width = new_size.width;
            self.config.height = new_size.height;
            self.surface.configure(&self.device, &self.config);
        }
    }
}

pub struct InochiApp {
    gpu: Option<GpuState>,
    state: EditorState,
    last_frame: Instant,
}

impl Default for InochiApp {
    fn default() -> Self {
        Self {
            gpu: None,
            state: EditorState::default(),
            last_frame: Instant::now(),
        }
    }
}

impl InochiApp {
    fn handle_touch(&mut self, touch: Touch, viewport_size: Vec2) {
        let pos = Vec2::new(touch.location.x as f32, touch.location.y as f32);

        match touch.phase {
            TouchPhase::Started => {
                self.state.active_touches.insert(touch.id, pos);
                if self.state.active_touches.len() == 1 {
                    if self.state.mode == EditorMode::Rig {
                        if let Some(sel) = self.state.selected_node {
                            if let Some(n) = self.state.puppet.nodes.find(sel) {
                                self.state.drag_start_transform = Some((sel, n.transform.clone()));
                            }
                        }
                    } else if self.state.mode == EditorMode::Mesh {
                        self.pick_or_select_vertex(pos, viewport_size);
                    }
                } else {
                    self.state.drag_start_transform = None;
                }
            }
            TouchPhase::Moved => {
                if self.state.active_touches.len() == 2 {
                    let prev_pts: Vec<(u64, Vec2)> =
                        self.state.active_touches.iter().map(|(&k, &v)| (k, v)).collect();
                    if let Some(other) = prev_pts.iter().find(|(k, _)| *k != touch.id) {
                        let prev_self = self.state.active_touches.get(&touch.id).copied().unwrap_or(pos);
                        let prev_mid = (prev_self + other.1) * 0.5;
                        let new_mid = (pos + other.1) * 0.5;
                        let prev_dist = (prev_self - other.1).length().max(1.0);
                        let new_dist = (pos - other.1).length().max(1.0);

                        self.state.camera.pan_screen_delta(new_mid - prev_mid);
                        self.state.camera.zoom_around_screen_point(
                            new_dist / prev_dist,
                            new_mid,
                            viewport_size,
                        );
                    }
                } else if self.state.active_touches.len() == 1 {
                    if let Some(prev) = self.state.active_touches.get(&touch.id).copied() {
                        let delta_world = self.state.camera.screen_to_world(pos, viewport_size)
                            - self.state.camera.screen_to_world(prev, viewport_size);

                        match self.state.mode {
                            EditorMode::Rig => {
                                if let Some(sel) = self.state.selected_node {
                                    if let Some(n) = self.state.puppet.nodes.find_mut(sel) {
                                        n.transform.trans.x += delta_world.x;
                                        n.transform.trans.y += delta_world.y;
                                    }
                                }
                            }
                            EditorMode::Mesh => {
                                if let (Some(sel), Some(v_idx)) =
                                    (self.state.selected_node, self.state.selected_vertex)
                                {
                                    if let Some(n) = self.state.puppet.nodes.find_mut(sel) {
                                        if let NodeKind::Part(ref mut part) = n.kind {
                                            if let Some(v) = part.mesh.verts.get_mut(v_idx) {
                                                *v += delta_world;
                                            }
                                        }
                                    }
                                }
                            }
                            EditorMode::Test => {
                                self.state.camera.pan_screen_delta(pos - prev);
                            }
                        }
                    }
                }
                self.state.active_touches.insert(touch.id, pos);
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                self.state.active_touches.remove(&touch.id);
                if let Some((node_id, before)) = self.state.drag_start_transform.take() {
                    if let Some(n) = self.state.puppet.nodes.find(node_id) {
                        if n.transform != before {
                            self.state.history.push(UndoAction::SetTransform {
                                node_id,
                                before,
                                after: n.transform.clone(),
                            });
                        }
                    }
                }
            }
        }
    }

    fn pick_or_select_vertex(&mut self, screen_pos: Vec2, viewport_size: Vec2) {
        let Some(sel_id) = self.state.selected_node else {
            return;
        };
        let world_pos = self.state.camera.screen_to_world(screen_pos, viewport_size);
        let pick_radius = 28.0 / self.state.camera.zoom.max(0.1);

        if let Some(node) = self.state.puppet.nodes.find(sel_id) {
            if let NodeKind::Part(ref part) = node.kind {
                let offset = node.transform.trans.truncate();
                let mut best: Option<(usize, f32)> = None;
                for (i, &v) in part.mesh.verts.iter().enumerate() {
                    let dist = (v + offset - world_pos).length();
                    if dist < pick_radius && best.map(|(_, b)| dist < b).unwrap_or(true) {
                        best = Some((i, dist));
                    }
                }
                self.state.selected_vertex = best.map(|(i, _)| i);
            }
        }
    }

    fn render_frame(&mut self) {
        for ev in drain_file_events() {
            self.state.handle_file_event(ev);
        }

        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().clamp(0.001, 0.05);
        self.last_frame = now;

        if self.state.mode == EditorMode::Test && self.state.physics_enabled {
            self.state.puppet.step_physics(dt);
        }
        self.state.puppet.evaluate_parameters();

        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };

        if self.state.needs_texture_sync {
            gpu.puppet_renderer.invalidate_textures();
            self.state.needs_texture_sync = false;
        }

        let frame = match gpu.surface.get_current_texture() {
            Ok(f) => f,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                gpu.surface.configure(&gpu.device, &gpu.config);
                return;
            }
            Err(e) => {
                log::warn!("surface.get_current_texture error: {e:?}");
                return;
            }
        };

        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let raw_input = gpu.egui_state.take_egui_input(&gpu.window);
        let full_output = gpu.egui_ctx.run(raw_input, |ctx| {
            draw_editor_ui(ctx, &mut self.state);
        });

        gpu.egui_state
            .handle_platform_output(&gpu.window, full_output.platform_output);

        let tris = gpu
            .egui_ctx
            .tessellate(full_output.shapes, full_output.pixels_per_point);

        for (id, delta) in &full_output.textures_delta.set {
            gpu.egui_renderer
                .update_texture(&gpu.device, &gpu.queue, *id, delta);
        }

        let screen_desc = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [gpu.config.width, gpu.config.height],
            pixels_per_point: full_output.pixels_per_point,
        };

        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("inochi_frame_encoder"),
            });

        let viewport_size = Vec2::new(gpu.config.width as f32, gpu.config.height as f32);
        let overlay = OverlayOptions {
            selected_node: self.state.selected_node,
            selected_vertex: self.state.selected_vertex,
            show_mesh_wireframe: self.state.mode == EditorMode::Mesh,
            show_origin_crosshair: self.state.mode != EditorMode::Test,
        };

        gpu.puppet_renderer.render(
            &gpu.device,
            &gpu.queue,
            &mut encoder,
            &view,
            viewport_size,
            &self.state.puppet,
            &self.state.camera,
            &overlay,
        );

        gpu.egui_renderer
            .update_buffers(&gpu.device, &gpu.queue, &mut encoder, &tris, &screen_desc);

        {
            let rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("egui_render_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            gpu.egui_renderer
                .render(&mut rpass.forget_lifetime(), &tris, &screen_desc);
        }

        for id in &full_output.textures_delta.free {
            gpu.egui_renderer.free_texture(id);
        }

        gpu.queue.submit(Some(encoder.finish()));
        frame.present();
    }
}

impl ApplicationHandler for InochiApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_some() {
            return;
        }
        let attrs = WindowAttributes::default().with_title("Inochi Creator");
        match event_loop.create_window(attrs) {
            Ok(win) => {
                let win = Arc::new(win);
                match GpuState::new(win) {
                    Ok(gpu) => {
                        self.gpu = Some(gpu);
                    }
                    Err(e) => {
                        log::error!("Failed to initialize GPU: {e}");
                        self.state.status_message = Some(format!("GPU init error: {e}"));
                    }
                }
            }
            Err(e) => {
                log::error!("create_window failed: {e}");
            }
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.gpu = None;
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let mut consumed = false;
        let mut viewport_size = Vec2::new(1080.0, 2400.0);

        if let Some(gpu) = self.gpu.as_mut() {
            viewport_size = Vec2::new(gpu.config.width as f32, gpu.config.height as f32);
            let resp = gpu.egui_state.on_window_event(&gpu.window, &event);
            consumed = resp.consumed;
        }

        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            WindowEvent::Resized(new_size) => {
                if let Some(gpu) = self.gpu.as_mut() {
                    gpu.resize(new_size);
                }
            }
            WindowEvent::Touch(touch) => {
                if !consumed {
                    self.handle_touch(touch, viewport_size);
                }
            }
            WindowEvent::RedrawRequested => {
                self.render_frame();
                if let Some(gpu) = self.gpu.as_ref() {
                    gpu.window.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(gpu) = self.gpu.as_ref() {
            gpu.window.request_redraw();
        }
    }
}

/// Minimal single-threaded future poller (avoids pulling `tokio` or `pollster` just for `request_adapter`/`request_device`).
fn pollster_block_on<F: std::future::Future>(fut: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

    fn raw_waker() -> RawWaker {
        fn no_op(_: *const ()) {}
        fn clone(_: *const ()) -> RawWaker {
            raw_waker()
        }
        static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, no_op, no_op, no_op);
        RawWaker::new(std::ptr::null(), &VTABLE)
    }

    let waker = unsafe { Waker::from_raw(raw_waker()) };
    let mut cx = Context::from_waker(&waker);
    let mut fut = std::pin::pin!(fut);
    loop {
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(val) => return val,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}
