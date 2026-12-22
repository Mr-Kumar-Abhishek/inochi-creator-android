use glam::Vec2;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::node::NodeId;

/// Interpolation curve for parameter keypoints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum InterpolateMode {
    Nearest,
    #[default]
    Linear,
    Stepped,
    Cubic,
}

/// Which property on a `Node` a `ParamBinding` drives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BindingTarget {
    #[serde(rename = "transform.t.x")]
    TransformX,
    #[serde(rename = "transform.t.y")]
    TransformY,
    #[serde(rename = "transform.t.z")]
    TransformZ,
    #[serde(rename = "transform.r.x")]
    RotX,
    #[serde(rename = "transform.r.y")]
    RotY,
    #[serde(rename = "transform.r.z")]
    RotZ,
    #[serde(rename = "transform.s.x")]
    ScaleX,
    #[serde(rename = "transform.s.y")]
    ScaleY,
    #[serde(rename = "opacity")]
    Opacity,
    #[serde(rename = "deform")]
    Deform,
}

/// Values stored at each keypoint grid cell `(x_idx, y_idx)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum BindingValues {
    Scalar(Vec<Vec<f32>>),
    Deform(Vec<Vec<Vec<Vec2>>>),
}

/// Binds a `Parameter` to a specific `Node` property or vertex deformation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParamBinding {
    pub node: NodeId,
    pub param_name: BindingTarget,
    pub values: BindingValues,
    #[serde(default)]
    pub is_set: Vec<Vec<bool>>,
    #[serde(default)]
    pub interpolate_mode: InterpolateMode,
}

/// A 1D or 2D rigging parameter (e.g. `Head:: Yaw-Pitch`, `Eye:: Blink`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Parameter {
    pub uuid: u32,
    pub name: String,
    #[serde(default)]
    pub is_vec2: bool,
    pub min: Vec2,
    pub max: Vec2,
    pub defaults: Vec2,
    #[serde(skip)]
    pub value: Vec2,
    /// Keypoint positions in normalized `[0.0, 1.0]` space along X and Y axes.
    pub axis_points: [Vec<f32>; 2],
    #[serde(default)]
    pub bindings: Vec<ParamBinding>,
}

impl Parameter {
    pub fn new_1d(uuid: u32, name: impl Into<String>, min: f32, max: f32, default: f32) -> Self {
        Self {
            uuid,
            name: name.into(),
            is_vec2: false,
            min: Vec2::new(min, 0.0),
            max: Vec2::new(max, 0.0),
            defaults: Vec2::new(default, 0.0),
            value: Vec2::new(default, 0.0),
            axis_points: [vec![0.0, 1.0], vec![0.0]],
            bindings: Vec::new(),
        }
    }

    pub fn new_2d(uuid: u32, name: impl Into<String>, min: Vec2, max: Vec2, defaults: Vec2) -> Self {
        Self {
            uuid,
            name: name.into(),
            is_vec2: true,
            min,
            max,
            defaults,
            value: defaults,
            axis_points: [vec![0.0, 0.5, 1.0], vec![0.0, 0.5, 1.0]],
            bindings: Vec::new(),
        }
    }

    /// Maps `self.value` from `[min, max]` into normalized `[0.0, 1.0]` coordinates.
    pub fn normalized_value(&self) -> Vec2 {
        let span = self.max - self.min;
        let nx = if span.x.abs() > 1e-6 {
            ((self.value.x - self.min.x) / span.x).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let ny = if self.is_vec2 && span.y.abs() > 1e-6 {
            ((self.value.y - self.min.y) / span.y).clamp(0.0, 1.0)
        } else {
            0.0
        };
        Vec2::new(nx, ny)
    }

    /// Sets `self.value` from normalized `[0.0, 1.0]` coordinates.
    pub fn set_normalized(&mut self, norm: Vec2) {
        let n = norm.clamp(Vec2::ZERO, Vec2::ONE);
        self.value.x = self.min.x + n.x * (self.max.x - self.min.x);
        if self.is_vec2 {
            self.value.y = self.min.y + n.y * (self.max.y - self.min.y);
        }
    }
}

/// Accumulated per-node parameter overrides & vertex deformations for the current frame.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct DeformStack {
    pub transform_offsets: HashMap<NodeId, ([f32; 3], [f32; 3], [f32; 2])>,
    pub opacity_multipliers: HashMap<NodeId, f32>,
    pub vertex_deforms: HashMap<NodeId, Vec<Vec2>>,
}

impl DeformStack {
    pub fn clear(&mut self) {
        self.transform_offsets.clear();
        self.opacity_multipliers.clear();
        self.vertex_deforms.clear();
    }

    pub fn add_scalar(&mut self, node: NodeId, target: &BindingTarget, val: f32) {
        match target {
            BindingTarget::Opacity => {
                let entry = self.opacity_multipliers.entry(node).or_insert(1.0);
                *entry *= val.clamp(0.0, 1.0);
            }
            _ => {
                let entry = self
                    .transform_offsets
                    .entry(node)
                    .or_insert(([0.0; 3], [0.0; 3], [0.0; 2]));
                match target {
                    BindingTarget::TransformX => entry.0[0] += val,
                    BindingTarget::TransformY => entry.0[1] += val,
                    BindingTarget::TransformZ => entry.0[2] += val,
                    BindingTarget::RotX => entry.1[0] += val,
                    BindingTarget::RotY => entry.1[1] += val,
                    BindingTarget::RotZ => entry.1[2] += val,
                    BindingTarget::ScaleX => entry.2[0] += val,
                    BindingTarget::ScaleY => entry.2[1] += val,
                    BindingTarget::Opacity | BindingTarget::Deform => {}
                }
            }
        }
    }

    pub fn add_deform(&mut self, node: NodeId, offsets: &[Vec2]) {
        let entry = self.vertex_deforms.entry(node).or_default();
        if entry.len() < offsets.len() {
            entry.resize(offsets.len(), Vec2::ZERO);
        }
        for (dst, &src) in entry.iter_mut().zip(offsets.iter()) {
            *dst += src;
        }
    }
}

/// Finds `(i0, i1, t)` along a sorted axis-point slice for normalized coordinate `u`.
fn axis_bracket(points: &[f32], u: f32) -> (usize, usize, f32) {
    if points.len() <= 1 {
        return (0, 0, 0.0);
    }
    if u <= points[0] {
        return (0, 0, 0.0);
    }
    let last = points.len() - 1;
    if u >= points[last] {
        return (last, last, 0.0);
    }
    for i in 0..last {
        if u >= points[i] && u <= points[i + 1] {
            let span = points[i + 1] - points[i];
            let t = if span > 1e-6 {
                (u - points[i]) / span
            } else {
                0.0
            };
            return (i, i + 1, t);
        }
    }
    (last, last, 0.0)
}

fn remap_t(t: f32, mode: InterpolateMode) -> f32 {
    match mode {
        InterpolateMode::Nearest => {
            if t < 0.5 {
                0.0
            } else {
                1.0
            }
        }
        InterpolateMode::Stepped => 0.0,
        InterpolateMode::Linear => t,
        InterpolateMode::Cubic => t * t * (3.0 - 2.0 * t), // smoothstep
    }
}

/// Evaluates a `Parameter` and accumulates its bindings into `stack`.
pub fn evaluate_parameter(param: &Parameter, stack: &mut DeformStack) {
    let norm = param.normalized_value();
    let (x0, x1, raw_tx) = axis_bracket(&param.axis_points[0], norm.x);
    let (y0, y1, raw_ty) = if param.is_vec2 {
        axis_bracket(&param.axis_points[1], norm.y)
    } else {
        (0, 0, 0.0)
    };

    for binding in &param.bindings {
        let tx = remap_t(raw_tx, binding.interpolate_mode);
        let ty = remap_t(raw_ty, binding.interpolate_mode);

        match &binding.values {
            BindingValues::Scalar(grid) => {
                let get = |xi: usize, yi: usize| -> f32 {
                    grid.get(xi)
                        .and_then(|col| col.get(yi))
                        .copied()
                        .unwrap_or(0.0)
                };
                let v00 = get(x0, y0);
                let v10 = get(x1, y0);
                let v01 = get(x0, y1);
                let v11 = get(x1, y1);
                let vx0 = v00 + (v10 - v00) * tx;
                let vx1 = v01 + (v11 - v01) * tx;
                let val = vx0 + (vx1 - vx0) * ty;
                stack.add_scalar(binding.node, &binding.param_name, val);
            }
            BindingValues::Deform(grid) => {
                let get = |xi: usize, yi: usize| -> &[Vec2] {
                    grid.get(xi)
                        .and_then(|col| col.get(yi))
                        .map(|v| v.as_slice())
                        .unwrap_or(&[])
                };
                let d00 = get(x0, y0);
                let d10 = get(x1, y0);
                let d01 = get(x0, y1);
                let d11 = get(x1, y1);
                let len = d00.len().max(d10.len()).max(d01.len()).max(d11.len());
                if len == 0 {
                    continue;
                }
                let mut out = vec![Vec2::ZERO; len];
                for i in 0..len {
                    let a00 = d00.get(i).copied().unwrap_or(Vec2::ZERO);
                    let a10 = d10.get(i).copied().unwrap_or(Vec2::ZERO);
                    let a01 = d01.get(i).copied().unwrap_or(Vec2::ZERO);
                    let a11 = d11.get(i).copied().unwrap_or(Vec2::ZERO);
                    let ax0 = a00.lerp(a10, tx);
                    let ax1 = a01.lerp(a11, tx);
                    out[i] = ax0.lerp(ax1, ty);
                }
                stack.add_deform(binding.node, &out);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parameter_1d_and_2d_interpolation() {
        let mut p = Parameter::new_2d(1, "Head", Vec2::splat(-1.0), Vec2::splat(1.0), Vec2::ZERO);
        p.axis_points = [vec![0.0, 1.0], vec![0.0, 1.0]];
        p.bindings.push(ParamBinding {
            node: 10,
            param_name: BindingTarget::TransformX,
            values: BindingValues::Scalar(vec![vec![-10.0, -10.0], vec![10.0, 10.0]]),
            is_set: vec![vec![true, true], vec![true, true]],
            interpolate_mode: InterpolateMode::Linear,
        });
        p.bindings.push(ParamBinding {
            node: 10,
            param_name: BindingTarget::Deform,
            values: BindingValues::Deform(vec![
                vec![vec![Vec2::new(0.0, 0.0)], vec![Vec2::new(0.0, 20.0)]],
                vec![vec![Vec2::new(20.0, 0.0)], vec![Vec2::new(20.0, 20.0)]],
            ]),
            is_set: vec![vec![true, true], vec![true, true]],
            interpolate_mode: InterpolateMode::Linear,
        });

        p.value = Vec2::new(0.5, 0.0); // norm = (0.75, 0.5)
        let mut stack = DeformStack::default();
        evaluate_parameter(&p, &mut stack);

        let tx = stack.transform_offsets.get(&10).unwrap().0[0];
        assert!((tx - 5.0).abs() < 1e-4, "expected 5.0, got {tx}");

        let deform = stack.vertex_deforms.get(&10).unwrap();
        assert!((deform[0].x - 15.0).abs() < 1e-4);
        assert!((deform[0].y - 10.0).abs() < 1e-4);
    }
}
