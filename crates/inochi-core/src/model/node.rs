use glam::{EulerRot, Mat4, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use super::mesh::MeshData;
use super::physics::SimplePhysicsData;

pub type NodeId = u32;

/// Local 2D/3D transform of an Inochi2D `Node`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    #[serde(default)]
    pub trans: Vec3,
    #[serde(default)]
    pub rot: Vec3,
    #[serde(default = "default_scale")]
    pub scale: Vec2,
    #[serde(default)]
    pub pixel_snap: bool,
}

fn default_scale() -> Vec2 {
    Vec2::ONE
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            trans: Vec3::ZERO,
            rot: Vec3::ZERO,
            scale: Vec2::ONE,
            pixel_snap: false,
        }
    }
}

impl Transform {
    /// Computes the local 4x4 transformation matrix (Translate * RotateZYX * Scale).
    pub fn to_matrix(&self) -> Mat4 {
        let trans = if self.pixel_snap {
            self.trans.round()
        } else {
            self.trans
        };
        let rot = Mat4::from_euler(EulerRot::ZYX, self.rot.z, self.rot.y, self.rot.x);
        let scale = Mat4::from_scale(Vec3::new(self.scale.x, self.scale.y, 1.0));
        Mat4::from_translation(trans) * rot * scale
    }
}

/// Compositing blend modes supported by Inochi2D.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BlendMode {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    LinearDodge,
    AddGlow,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Subtract,
    Inverse,
    DestinationIn,
    ClipToLower,
    SliceFromLower,
}

impl BlendMode {
    pub const ALL: &'static [BlendMode] = &[
        BlendMode::Normal,
        BlendMode::Multiply,
        BlendMode::Screen,
        BlendMode::AddGlow,
        BlendMode::Overlay,
        BlendMode::Darken,
        BlendMode::Lighten,
        BlendMode::Subtract,
    ];
}

/// Masking mode for a `MaskBinding`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MaskMode {
    #[default]
    Mask,
    DodgeMask,
}

/// Reference to another drawable node used as a stencil mask.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaskBinding {
    pub mask_src: NodeId,
    #[serde(default)]
    pub mode: MaskMode,
}

/// Data specific to a textured `Part` node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartData {
    pub mesh: MeshData,
    /// `[albedo, emissive, bumpmap]` texture slot indices (`usize::MAX` = none).
    #[serde(default = "default_textures")]
    pub textures: [usize; 3],
    #[serde(default = "default_one")]
    pub opacity: f32,
    #[serde(default = "default_vec3_one")]
    pub tint: Vec3,
    #[serde(default, rename = "screenTint")]
    pub screen_tint: Vec3,
    #[serde(default)]
    pub blend_mode: BlendMode,
    #[serde(default = "default_mask_threshold")]
    pub mask_threshold: f32,
    #[serde(default)]
    pub masks: Vec<MaskBinding>,
}

fn default_textures() -> [usize; 3] {
    [usize::MAX, usize::MAX, usize::MAX]
}

fn default_one() -> f32 {
    1.0
}

fn default_vec3_one() -> Vec3 {
    Vec3::ONE
}

fn default_mask_threshold() -> f32 {
    0.5
}

impl Default for PartData {
    fn default() -> Self {
        Self {
            mesh: MeshData::default(),
            textures: default_textures(),
            opacity: 1.0,
            tint: Vec3::ONE,
            screen_tint: Vec3::ZERO,
            blend_mode: BlendMode::Normal,
            mask_threshold: 0.5,
            masks: Vec::new(),
        }
    }
}

/// Composite group properties.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompositeData {
    #[serde(default = "default_one")]
    pub opacity: f32,
    #[serde(default = "default_vec3_one")]
    pub tint: Vec3,
    #[serde(default, rename = "screenTint")]
    pub screen_tint: Vec3,
    #[serde(default)]
    pub blend_mode: BlendMode,
    #[serde(default = "default_mask_threshold")]
    pub mask_threshold: f32,
    #[serde(default)]
    pub masks: Vec<MaskBinding>,
}

impl Default for CompositeData {
    fn default() -> Self {
        Self {
            opacity: 1.0,
            tint: Vec3::ONE,
            screen_tint: Vec3::ZERO,
            blend_mode: BlendMode::Normal,
            mask_threshold: 0.5,
            masks: Vec::new(),
        }
    }
}

/// Variant payload for an Inochi2D `Node`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum NodeKind {
    Node,
    Part(PartData),
    Composite(CompositeData),
    Mask { mesh: MeshData },
    MeshGroup { mesh: MeshData },
    SimplePhysics(SimplePhysicsData),
    Camera { viewport: Vec2 },
}

/// A node in the Inochi2D puppet scene graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub uuid: NodeId,
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub zsort: f32,
    #[serde(default)]
    pub transform: Transform,
    #[serde(default, rename = "lockToRoot")]
    pub lock_to_root: bool,
    #[serde(flatten)]
    pub kind: NodeKind,
    #[serde(default)]
    pub children: Vec<Node>,
}

fn default_true() -> bool {
    true
}

impl Node {
    pub fn new(uuid: NodeId, name: impl Into<String>, kind: NodeKind) -> Self {
        Self {
            uuid,
            name: name.into(),
            enabled: true,
            zsort: 0.0,
            transform: Transform::default(),
            lock_to_root: false,
            kind,
            children: Vec::new(),
        }
    }

    pub fn new_part(uuid: NodeId, name: impl Into<String>, part: PartData) -> Self {
        Self::new(uuid, name, NodeKind::Part(part))
    }

    pub fn find(&self, uuid: NodeId) -> Option<&Node> {
        if self.uuid == uuid {
            return Some(self);
        }
        for child in &self.children {
            if let Some(found) = child.find(uuid) {
                return Some(found);
            }
        }
        None
    }

    pub fn find_mut(&mut self, uuid: NodeId) -> Option<&mut Node> {
        if self.uuid == uuid {
            return Some(self);
        }
        for child in &mut self.children {
            if let Some(found) = child.find_mut(uuid) {
                return Some(found);
            }
        }
        None
    }

    /// Removes the node with `uuid` from anywhere below `self` and returns it.
    pub fn remove_descendant(&mut self, uuid: NodeId) -> Option<Node> {
        if let Some(pos) = self.children.iter().position(|c| c.uuid == uuid) {
            return Some(self.children.remove(pos));
        }
        for child in &mut self.children {
            if let Some(removed) = child.remove_descendant(uuid) {
                return Some(removed);
            }
        }
        None
    }

    /// Returns the maximum `uuid` in this subtree.
    pub fn max_uuid(&self) -> NodeId {
        let mut m = self.uuid;
        for c in &self.children {
            m = m.max(c.max_uuid());
        }
        m
    }
}
