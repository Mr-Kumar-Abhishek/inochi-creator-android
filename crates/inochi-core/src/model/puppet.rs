use glam::{Mat4, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::node::{Node, NodeId, NodeKind, PartData};
use super::param::{evaluate_parameter, DeformStack, Parameter};
use super::physics::SimplePhysicsState;
use super::MeshData;

/// Texture encoding tag stored in `TEX_SECT`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum TextureEncoding {
    #[default]
    Png = 0,
    Tga = 1,
    Bc7 = 2,
}

impl TextureEncoding {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Png),
            1 => Some(Self::Tga),
            2 => Some(Self::Bc7),
            _ => None,
        }
    }
}

/// Embedded texture blob in a puppet's texture slot table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureSlot {
    pub encoding: TextureEncoding,
    pub data: Vec<u8>,
}

/// Puppet metadata matching Inochi2D `PuppetMeta`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PuppetMeta {
    #[serde(default = "default_name")]
    pub name: String,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default)]
    pub rigger: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub copyright: String,
    #[serde(default, rename = "licenseURL")]
    pub license_url: String,
    #[serde(default)]
    pub contact: String,
    #[serde(default)]
    pub reference: String,
    #[serde(default = "default_true", rename = "preservePixels")]
    pub preserve_pixels: bool,
}

fn default_name() -> String {
    "New Puppet".to_string()
}
fn default_version() -> String {
    "1.0-alpha".to_string()
}
fn default_true() -> bool {
    true
}

impl Default for PuppetMeta {
    fn default() -> Self {
        Self {
            name: default_name(),
            version: default_version(),
            rigger: String::new(),
            artist: String::new(),
            copyright: String::new(),
            license_url: String::new(),
            contact: String::new(),
            reference: String::new(),
            preserve_pixels: true,
        }
    }
}

/// Global puppet physics settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PuppetPhysics {
    #[serde(default = "default_ppm")]
    pub pixels_per_meter: f32,
    #[serde(default = "default_gravity")]
    pub gravity: f32,
}

fn default_ppm() -> f32 {
    1000.0
}
fn default_gravity() -> f32 {
    9.8
}

impl Default for PuppetPhysics {
    fn default() -> Self {
        Self {
            pixels_per_meter: 1000.0,
            gravity: 9.8,
        }
    }
}

/// Complete Inochi2D puppet document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Puppet {
    pub meta: PuppetMeta,
    #[serde(default)]
    pub physics: PuppetPhysics,
    pub nodes: Node,
    #[serde(default)]
    pub param: Vec<Parameter>,

    /// Texture slots stored in `TEX_SECT` (not inside the JSON payload).
    #[serde(skip)]
    pub texture_slots: Vec<TextureSlot>,

    /// Optional `EXT_SECT` custom blobs preserved on round-trip.
    #[serde(skip)]
    pub ext_data: Vec<(String, Vec<u8>)>,

    /// Runtime parameter/deform evaluation cache.
    #[serde(skip)]
    pub deform_stack: DeformStack,

    /// Runtime physics states keyed by `NodeId`.
    #[serde(skip)]
    pub physics_states: HashMap<NodeId, SimplePhysicsState>,
}

/// A flattened drawable item ready for z-sorted rendering.
#[derive(Debug, Clone)]
pub struct DrawableItem<'a> {
    pub node_id: NodeId,
    pub zsort: f32,
    pub world_matrix: Mat4,
    pub part: &'a PartData,
}

impl Puppet {
    /// Creates an empty puppet with a single `Root` node.
    pub fn new_empty() -> Self {
        Self {
            meta: PuppetMeta::default(),
            physics: PuppetPhysics::default(),
            nodes: Node::new(1, "Root", NodeKind::Node),
            param: Vec::new(),
            texture_slots: Vec::new(),
            ext_data: Vec::new(),
            deform_stack: DeformStack::default(),
            physics_states: HashMap::new(),
        }
    }

    /// Creates a ready-to-rig demo puppet with a procedurally generated character badge PNG
    /// and a sample `Head:: Tilt` parameter so first-time users can test immediately.
    pub fn new_demo() -> Self {
        let mut puppet = Self::new_empty();
        puppet.meta.name = "Demo Puppet".to_string();

        // Generate a crisp 256x256 RGBA PNG texture with a stylized face/emblem.
        let size = 256u32;
        let mut rgba = vec![0u8; (size * size * 4) as usize];
        let center = size as f32 * 0.5;
        for y in 0..size {
            for x in 0..size {
                let dx = x as f32 - center;
                let dy = y as f32 - center;
                let r = (dx * dx + dy * dy).sqrt();
                let idx = ((y * size + x) * 4) as usize;
                if r < 112.0 {
                    // Soft pastel face circle
                    rgba[idx] = 248;
                    rgba[idx + 1] = 224;
                    rgba[idx + 2] = 214;
                    rgba[idx + 3] = 255;

                    // Simple eyes
                    let left_eye = ((dx + 38.0).powi(2) + (dy + 12.0).powi(2)).sqrt();
                    let right_eye = ((dx - 38.0).powi(2) + (dy + 12.0).powi(2)).sqrt();
                    if left_eye < 14.0 || right_eye < 14.0 {
                        rgba[idx] = 54;
                        rgba[idx + 1] = 48;
                        rgba[idx + 2] = 74;
                    }
                    // Smile arc
                    if dy > 18.0 && dy < 44.0 && dx.abs() < 34.0 && (r - 45.0).abs() < 5.0 {
                        rgba[idx] = 215;
                        rgba[idx + 1] = 105;
                        rgba[idx + 2] = 120;
                    }
                    // Subtle border ring
                    if r > 106.0 {
                        rgba[idx] = 96;
                        rgba[idx + 1] = 84;
                        rgba[idx + 2] = 128;
                    }
                }
            }
        }

        let mut png_bytes = Vec::new();
        {
            use image::ImageEncoder;
            let enc = image::codecs::png::PngEncoder::new(&mut png_bytes);
            let _ = enc.write_image(&rgba, size, size, image::ExtendedColorType::Rgba8);
        }

        puppet.texture_slots.push(TextureSlot {
            encoding: TextureEncoding::Png,
            data: png_bytes,
        });

        let part = PartData {
            mesh: MeshData::grid(256.0, 256.0, 4, 4),
            textures: [0, usize::MAX, usize::MAX],
            ..Default::default()
        };
        puppet
            .nodes
            .children
            .push(Node::new_part(2, "Demo Face", part));

        let mut tilt = Parameter::new_1d(1, "Head:: Tilt", -1.0, 1.0, 0.0);
        tilt.bindings.push(super::param::ParamBinding {
            node: 2,
            param_name: super::param::BindingTarget::RotZ,
            values: super::param::BindingValues::Scalar(vec![vec![-0.35], vec![0.35]]),
            is_set: vec![vec![true], vec![true]],
            interpolate_mode: super::param::InterpolateMode::Linear,
        });
        puppet.param.push(tilt);

        puppet
    }

    /// Allocates a fresh unique `NodeId`.
    pub fn next_node_id(&self) -> NodeId {
        self.nodes.max_uuid().saturating_add(1)
    }

    /// Allocates a fresh unique parameter `uuid`.
    pub fn next_param_id(&self) -> u32 {
        self.param
            .iter()
            .map(|p| p.uuid)
            .max()
            .unwrap_or(0)
            .saturating_add(1)
    }

    /// Evaluates all parameters into `self.deform_stack`.
    pub fn evaluate_parameters(&mut self) {
        self.deform_stack.clear();
        for p in &self.param {
            evaluate_parameter(p, &mut self.deform_stack);
        }
    }

    /// Steps all `SimplePhysics` nodes and applies their outputs to bound parameters.
    pub fn step_physics(&mut self, dt: f32) {
        let mut updates: Vec<(u32, Vec2)> = Vec::new();
        let mut stack_nodes = vec![(&self.nodes, Mat4::IDENTITY)];
        while let Some((node, parent_mat)) = stack_nodes.pop() {
            if !node.enabled {
                continue;
            }
            let world = parent_mat * node.transform.to_matrix();
            if let NodeKind::SimplePhysics(cfg) = &node.kind {
                let anchor = world.transform_point3(glam::Vec3::ZERO).truncate();
                let st = self.physics_states.entry(node.uuid).or_default();
                let out = st.step(cfg, anchor, dt);
                updates.push((cfg.param, out));
            }
            for c in &node.children {
                stack_nodes.push((c, world));
            }
        }

        for (param_id, val) in updates {
            if let Some(p) = self.param.iter_mut().find(|p| p.uuid == param_id) {
                p.value = val.clamp(p.min, p.max);
            }
        }
    }

    /// Collects all enabled `Part` drawables with their evaluated world matrices, sorted back-to-front.
    pub fn collect_drawables(&self) -> Vec<DrawableItem<'_>> {
        let mut items = Vec::new();
        self.collect_recursive(&self.nodes, Mat4::IDENTITY, Mat4::IDENTITY, 0.0, &mut items);
        // Lower zsort renders behind higher zsort (or standard Inochi2D descending zsort).
        items.sort_by(|a, b| {
            b.zsort
                .partial_cmp(&a.zsort)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        items
    }

    fn collect_recursive<'a>(
        &'a self,
        node: &'a Node,
        root_mat: Mat4,
        parent_mat: Mat4,
        parent_z: f32,
        out: &mut Vec<DrawableItem<'a>>,
    ) {
        if !node.enabled {
            return;
        }
        let mut local_t = node.transform.clone();
        if let Some((dt, dr, ds)) = self.deform_stack.transform_offsets.get(&node.uuid) {
            local_t.trans += glam::Vec3::from_array(*dt);
            local_t.rot += glam::Vec3::from_array(*dr);
            local_t.scale += Vec2::from_array(*ds);
        }
        let base = if node.lock_to_root {
            root_mat
        } else {
            parent_mat
        };
        let world_matrix = base * local_t.to_matrix();
        let zsort = parent_z + node.zsort;

        if let NodeKind::Part(part) = &node.kind {
            out.push(DrawableItem {
                node_id: node.uuid,
                zsort,
                world_matrix,
                part,
            });
        }

        for child in &node.children {
            self.collect_recursive(child, root_mat, world_matrix, zsort, out);
        }
    }
}
