use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2};
use inochi_core::{BlendMode, NodeId, NodeKind, Puppet};
use wgpu::util::DeviceExt;

use crate::camera::Camera2D;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct PartVertex {
    pos: [f32; 2],
    uv: [f32; 2],
    deform: [f32; 2],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct PartUniforms {
    mvp: [[f32; 4]; 4],
    mult_color: [f32; 4],
    screen_color: [f32; 4],
    offset_opacity: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct OverlayVertex {
    pos: [f32; 2],
    color: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct OverlayUniforms {
    vp: [[f32; 4]; 4],
}

/// Options controlling editor overlays drawn on top of the puppet.
#[derive(Debug, Clone, Default)]
pub struct OverlayOptions {
    pub selected_node: Option<NodeId>,
    pub selected_vertex: Option<usize>,
    pub show_mesh_wireframe: bool,
    pub show_origin_crosshair: bool,
}

struct GpuTexture {
    _texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
}

/// `wgpu`-based 2D puppet & editor-overlay renderer.
pub struct PuppetRenderer {
    part_pipeline_normal: wgpu::RenderPipeline,
    part_pipeline_multiply: wgpu::RenderPipeline,
    part_pipeline_screen: wgpu::RenderPipeline,
    part_pipeline_add: wgpu::RenderPipeline,
    part_uniform_layout: wgpu::BindGroupLayout,
    part_tex_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,

    overlay_line_pipeline: wgpu::RenderPipeline,
    overlay_tri_pipeline: wgpu::RenderPipeline,
    overlay_uniform_buf: wgpu::Buffer,
    overlay_uniform_bg: wgpu::BindGroup,

    cached_textures: Vec<GpuTexture>,
    fallback_texture: GpuTexture,
    cached_slot_count: usize,
}

impl PuppetRenderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, surface_format: wgpu::TextureFormat) -> Self {
        let puppet_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("puppet_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/puppet.wgsl").into()),
        });

        let overlay_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("overlay_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/overlay.wgsl").into()),
        });

        let part_uniform_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("part_uniform_layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let part_tex_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("part_tex_layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let part_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("part_pipeline_layout"),
            bind_group_layouts: &[&part_uniform_layout, &part_tex_layout],
            push_constant_ranges: &[],
        });

        let make_part_pipeline = |blend: wgpu::BlendState, label: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&part_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &puppet_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<PartVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x2,
                            1 => Float32x2,
                            2 => Float32x2
                        ],
                    }],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &puppet_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: surface_format,
                        blend: Some(blend),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };

        let part_pipeline_normal =
            make_part_pipeline(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING, "part_normal");

        let part_pipeline_multiply = make_part_pipeline(
            wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::Dst,
                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent::OVER,
            },
            "part_multiply",
        );

        let part_pipeline_screen = make_part_pipeline(
            wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::OneMinusSrc,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent::OVER,
            },
            "part_screen",
        );

        let part_pipeline_add = make_part_pipeline(
            wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent::OVER,
            },
            "part_add",
        );

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("puppet_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let overlay_uniform_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("overlay_uniform_layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let overlay_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("overlay_pipeline_layout"),
                bind_group_layouts: &[&overlay_uniform_layout],
                push_constant_ranges: &[],
            });

        let make_overlay_pipeline = |topology: wgpu::PrimitiveTopology, label: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&overlay_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &overlay_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<OverlayVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x2,
                            1 => Float32x4
                        ],
                    }],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &overlay_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: surface_format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };

        let overlay_line_pipeline =
            make_overlay_pipeline(wgpu::PrimitiveTopology::LineList, "overlay_lines");
        let overlay_tri_pipeline =
            make_overlay_pipeline(wgpu::PrimitiveTopology::TriangleList, "overlay_tris");

        let overlay_uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("overlay_uniform_buf"),
            contents: bytemuck::bytes_of(&OverlayUniforms {
                vp: Mat4::IDENTITY.to_cols_array_2d(),
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let overlay_uniform_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("overlay_uniform_bg"),
            layout: &overlay_uniform_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: overlay_uniform_buf.as_entire_binding(),
            }],
        });

        let fallback_texture =
            Self::upload_rgba(device, queue, &part_tex_layout, &sampler, 1, 1, &[255, 255, 255, 255]);

        Self {
            part_pipeline_normal,
            part_pipeline_multiply,
            part_pipeline_screen,
            part_pipeline_add,
            part_uniform_layout,
            part_tex_layout,
            sampler,
            overlay_line_pipeline,
            overlay_tri_pipeline,
            overlay_uniform_buf,
            overlay_uniform_bg,
            cached_textures: Vec::new(),
            fallback_texture,
            cached_slot_count: 0,
        }
    }

    pub fn invalidate_textures(&mut self) {
        self.cached_textures.clear();
        self.cached_slot_count = 0;
    }

    fn sync_textures(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, puppet: &Puppet) {
        if self.cached_slot_count == puppet.texture_slots.len() {
            return;
        }
        self.cached_textures.clear();
        for slot in &puppet.texture_slots {
            let gpu_tex = match image::load_from_memory(&slot.data) {
                Ok(img) => {
                    let rgba = img.to_rgba8();
                    let (w, h) = rgba.dimensions();
                    Self::upload_rgba(
                        device,
                        queue,
                        &self.part_tex_layout,
                        &self.sampler,
                        w.max(1),
                        h.max(1),
                        rgba.as_raw(),
                    )
                }
                Err(_) => Self::upload_rgba(
                    device,
                    queue,
                    &self.part_tex_layout,
                    &self.sampler,
                    1,
                    1,
                    &[255, 0, 255, 255],
                ),
            };
            self.cached_textures.push(gpu_tex);
        }
        self.cached_slot_count = puppet.texture_slots.len();
    }

    fn upload_rgba(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> GpuTexture {
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("puppet_tex"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * width),
                rows_per_image: Some(height),
            },
            size,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("puppet_tex_bg"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        });
        GpuTexture {
            _texture: texture,
            bind_group,
        }
    }

    /// Renders the puppet and optional editor overlays into `target_view`.
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        viewport_size: Vec2,
        puppet: &Puppet,
        camera: &Camera2D,
        overlay: &OverlayOptions,
    ) {
        self.sync_textures(device, queue, puppet);

        let vp = camera.view_projection(viewport_size);
        let drawables = puppet.collect_drawables();

        // Prepare GPU buffers for each drawable.
        struct PreparedPart {
            vbuf: wgpu::Buffer,
            ibuf: wgpu::Buffer,
            index_count: u32,
            uniform_bg: wgpu::BindGroup,
            tex_idx: usize,
            blend_mode: BlendMode,
        }

        let mut prepared = Vec::with_capacity(drawables.len());
        for item in &drawables {
            let mesh = &item.part.mesh;
            if mesh.verts.is_empty() || mesh.indices.is_empty() {
                continue;
            }
            let deforms = puppet.deform_stack.vertex_deforms.get(&item.node_id);
            let vertices: Vec<PartVertex> = mesh
                .verts
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let uv = mesh.uvs.get(i).copied().unwrap_or(Vec2::ZERO);
                    let df = deforms
                        .and_then(|d| d.get(i))
                        .copied()
                        .unwrap_or(Vec2::ZERO);
                    PartVertex {
                        pos: [v.x, v.y],
                        uv: [uv.x, uv.y],
                        deform: [df.x, df.y],
                    }
                })
                .collect();

            let vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("part_vbuf"),
                contents: bytemuck::cast_slice(&vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
            let ibuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("part_ibuf"),
                contents: bytemuck::cast_slice(&mesh.indices),
                usage: wgpu::BufferUsages::INDEX,
            });

            let op_mult = puppet
                .deform_stack
                .opacity_multipliers
                .get(&item.node_id)
                .copied()
                .unwrap_or(1.0);
            let opacity = (item.part.opacity * op_mult).clamp(0.0, 1.0);
            let mvp = vp * item.world_matrix;
            let uniforms = PartUniforms {
                mvp: mvp.to_cols_array_2d(),
                mult_color: [item.part.tint.x, item.part.tint.y, item.part.tint.z, 1.0],
                screen_color: [
                    item.part.screen_tint.x,
                    item.part.screen_tint.y,
                    item.part.screen_tint.z,
                    1.0,
                ],
                offset_opacity: [mesh.origin.x, mesh.origin.y, opacity, 0.0],
            };
            let ubuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("part_ubuf"),
                contents: bytemuck::bytes_of(&uniforms),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            let uniform_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("part_ubg"),
                layout: &self.part_uniform_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: ubuf.as_entire_binding(),
                }],
            });

            prepared.push(PreparedPart {
                vbuf,
                ibuf,
                index_count: mesh.indices.len() as u32,
                uniform_bg,
                tex_idx: item.part.textures[0],
                blend_mode: item.part.blend_mode,
            });
        }

        // Build overlay geometry (world-space lines & vertex handles).
        let mut line_verts: Vec<OverlayVertex> = Vec::new();
        let mut tri_verts: Vec<OverlayVertex> = Vec::new();

        if overlay.show_origin_crosshair {
            let c = [0.45, 0.45, 0.55, 0.4];
            line_verts.push(OverlayVertex { pos: [-5000.0, 0.0], color: c });
            line_verts.push(OverlayVertex { pos: [5000.0, 0.0], color: c });
            line_verts.push(OverlayVertex { pos: [0.0, -5000.0], color: c });
            line_verts.push(OverlayVertex { pos: [0.0, 5000.0], color: c });
        }

        if let Some(sel_id) = overlay.selected_node {
            if let Some(item) = drawables.iter().find(|d| d.node_id == sel_id) {
                let mesh = &item.part.mesh;
                let deforms = puppet.deform_stack.vertex_deforms.get(&sel_id);
                let to_world = |i: usize| -> Vec2 {
                    let v = mesh.verts[i];
                    let df = deforms.and_then(|d| d.get(i)).copied().unwrap_or(Vec2::ZERO);
                    let local = v - mesh.origin + df;
                    item.world_matrix
                        .transform_point3(glam::Vec3::new(local.x, local.y, 0.0))
                        .truncate()
                };

                if overlay.show_mesh_wireframe {
                    let wire_col = [0.25, 0.85, 0.95, 0.75];
                    for tri in mesh.indices.chunks_exact(3) {
                        let a = to_world(tri[0] as usize);
                        let b = to_world(tri[1] as usize);
                        let c = to_world(tri[2] as usize);
                        line_verts.push(OverlayVertex { pos: [a.x, a.y], color: wire_col });
                        line_verts.push(OverlayVertex { pos: [b.x, b.y], color: wire_col });
                        line_verts.push(OverlayVertex { pos: [b.x, b.y], color: wire_col });
                        line_verts.push(OverlayVertex { pos: [c.x, c.y], color: wire_col });
                        line_verts.push(OverlayVertex { pos: [c.x, c.y], color: wire_col });
                        line_verts.push(OverlayVertex { pos: [a.x, a.y], color: wire_col });
                    }

                    let handle_r = 5.0 / camera.zoom.max(0.1);
                    for i in 0..mesh.verts.len() {
                        let p = to_world(i);
                        let col = if overlay.selected_vertex == Some(i) {
                            [1.0, 0.35, 0.25, 1.0]
                        } else {
                            [1.0, 0.9, 0.25, 0.95]
                        };
                        let tl = [p.x - handle_r, p.y - handle_r];
                        let tr = [p.x + handle_r, p.y - handle_r];
                        let br = [p.x + handle_r, p.y + handle_r];
                        let bl = [p.x - handle_r, p.y + handle_r];
                        tri_verts.extend_from_slice(&[
                            OverlayVertex { pos: tl, color: col },
                            OverlayVertex { pos: tr, color: col },
                            OverlayVertex { pos: br, color: col },
                            OverlayVertex { pos: tl, color: col },
                            OverlayVertex { pos: br, color: col },
                            OverlayVertex { pos: bl, color: col },
                        ]);
                    }
                } else {
                    let (min, max) = mesh.bounds();
                    let corners = [
                        Vec2::new(min.x, min.y),
                        Vec2::new(max.x, min.y),
                        Vec2::new(max.x, max.y),
                        Vec2::new(min.x, max.y),
                    ]
                    .map(|p| {
                        item.world_matrix
                            .transform_point3(glam::Vec3::new(p.x, p.y, 0.0))
                            .truncate()
                    });
                    let box_col = [0.3, 0.8, 1.0, 0.9];
                    for i in 0..4 {
                        let a = corners[i];
                        let b = corners[(i + 1) % 4];
                        line_verts.push(OverlayVertex { pos: [a.x, a.y], color: box_col });
                        line_verts.push(OverlayVertex { pos: [b.x, b.y], color: box_col });
                    }
                }
            } else if let Some(node) = puppet.nodes.find(sel_id) {
                if let NodeKind::Node = node.kind {
                    // Draw a small diamond at origin for non-Part nodes
                    let r = 8.0 / camera.zoom.max(0.1);
                    let col = [0.4, 0.9, 0.5, 0.9];
                    let p = node.transform.trans.truncate();
                    line_verts.extend_from_slice(&[
                        OverlayVertex { pos: [p.x, p.y - r], color: col },
                        OverlayVertex { pos: [p.x + r, p.y], color: col },
                        OverlayVertex { pos: [p.x + r, p.y], color: col },
                        OverlayVertex { pos: [p.x, p.y + r], color: col },
                        OverlayVertex { pos: [p.x, p.y + r], color: col },
                        OverlayVertex { pos: [p.x - r, p.y], color: col },
                        OverlayVertex { pos: [p.x - r, p.y], color: col },
                        OverlayVertex { pos: [p.x, p.y - r], color: col },
                    ]);
                }
            }
        }

        queue.write_buffer(
            &self.overlay_uniform_buf,
            0,
            bytemuck::bytes_of(&OverlayUniforms {
                vp: vp.to_cols_array_2d(),
            }),
        );

        let line_vbuf = (!line_verts.is_empty()).then(|| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("overlay_line_vbuf"),
                contents: bytemuck::cast_slice(&line_verts),
                usage: wgpu::BufferUsages::VERTEX,
            })
        });
        let tri_vbuf = (!tri_verts.is_empty()).then(|| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("overlay_tri_vbuf"),
                contents: bytemuck::cast_slice(&tri_verts),
                usage: wgpu::BufferUsages::VERTEX,
            })
        });

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("puppet_render_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.11,
                        g: 0.12,
                        b: 0.15,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });

        for p in &prepared {
            let pipeline = match p.blend_mode {
                BlendMode::Multiply => &self.part_pipeline_multiply,
                BlendMode::Screen => &self.part_pipeline_screen,
                BlendMode::AddGlow | BlendMode::LinearDodge => &self.part_pipeline_add,
                _ => &self.part_pipeline_normal,
            };
            let tex_bg = self
                .cached_textures
                .get(p.tex_idx)
                .map(|t| &t.bind_group)
                .unwrap_or(&self.fallback_texture.bind_group);

            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &p.uniform_bg, &[]);
            pass.set_bind_group(1, tex_bg, &[]);
            pass.set_vertex_buffer(0, p.vbuf.slice(..));
            pass.set_index_buffer(p.ibuf.slice(..), wgpu::IndexFormat::Uint16);
            pass.draw_indexed(0..p.index_count, 0, 0..1);
        }

        if let Some(ref lbuf) = line_vbuf {
            pass.set_pipeline(&self.overlay_line_pipeline);
            pass.set_bind_group(0, &self.overlay_uniform_bg, &[]);
            pass.set_vertex_buffer(0, lbuf.slice(..));
            pass.draw(0..line_verts.len() as u32, 0..1);
        }

        if let Some(ref tbuf) = tri_vbuf {
            pass.set_pipeline(&self.overlay_tri_pipeline);
            pass.set_bind_group(0, &self.overlay_uniform_bg, &[]);
            pass.set_vertex_buffer(0, tbuf.slice(..));
            pass.draw(0..tri_verts.len() as u32, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn wgsl_shaders_parse_and_validate() {
        for (name, src) in [
            ("puppet.wgsl", include_str!("shaders/puppet.wgsl")),
            ("overlay.wgsl", include_str!("shaders/overlay.wgsl")),
        ] {
            let module = naga::front::wgsl::parse_str(src)
                .unwrap_or_else(|e| panic!("WGSL parse failed for {name}: {}", e.emit_to_string(src)));
            let mut validator = naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            );
            validator
                .validate(&module)
                .unwrap_or_else(|e| panic!("WGSL validation failed for {name}: {e}"));
        }
    }
}
