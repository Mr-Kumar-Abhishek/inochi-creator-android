use glam::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SimplePhysicsModelType {
    #[default]
    Pendulum,
    SpringPendulum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SimplePhysicsMapMode {
    #[default]
    AngleLength,
    XY,
    LengthAngle,
    YX,
}

/// Serialized configuration for a `SimplePhysics` driver node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SimplePhysicsData {
    pub param: u32,
    #[serde(default)]
    pub model_type: SimplePhysicsModelType,
    #[serde(default)]
    pub map_mode: SimplePhysicsMapMode,
    #[serde(default = "default_gravity")]
    pub gravity: f32,
    #[serde(default = "default_length")]
    pub length: f32,
    #[serde(default = "default_frequency")]
    pub frequency: f32,
    #[serde(default = "default_damping")]
    pub angle_damping: f32,
    #[serde(default = "default_damping")]
    pub length_damping: f32,
    #[serde(default = "default_output_scale")]
    pub output_scale: Vec2,
    #[serde(default)]
    pub local_only: bool,
}

fn default_gravity() -> f32 {
    1.0
}
fn default_length() -> f32 {
    100.0
}
fn default_frequency() -> f32 {
    1.0
}
fn default_damping() -> f32 {
    0.5
}
fn default_output_scale() -> Vec2 {
    Vec2::ONE
}

impl Default for SimplePhysicsData {
    fn default() -> Self {
        Self {
            param: 0,
            model_type: SimplePhysicsModelType::Pendulum,
            map_mode: SimplePhysicsMapMode::AngleLength,
            gravity: 1.0,
            length: 100.0,
            frequency: 1.0,
            angle_damping: 0.5,
            length_damping: 0.5,
            output_scale: Vec2::ONE,
            local_only: false,
        }
    }
}

/// Runtime pendulum simulation state for a `SimplePhysics` node.
#[derive(Debug, Clone, PartialEq)]
pub struct SimplePhysicsState {
    pub bob_pos: Vec2,
    pub bob_vel: Vec2,
    pub prev_anchor: Vec2,
    pub initialized: bool,
}

impl Default for SimplePhysicsState {
    fn default() -> Self {
        Self {
            bob_pos: Vec2::new(0.0, 100.0),
            bob_vel: Vec2::ZERO,
            prev_anchor: Vec2::ZERO,
            initialized: false,
        }
    }
}

impl SimplePhysicsState {
    /// Advances the pendulum by `dt` seconds and returns the normalized parameter output.
    pub fn step(&mut self, cfg: &SimplePhysicsData, anchor: Vec2, dt: f32) -> Vec2 {
        let dt = dt.clamp(0.0001, 0.05);
        let len = cfg.length.max(1.0);

        if !self.initialized {
            self.bob_pos = anchor + Vec2::new(0.0, len);
            self.prev_anchor = anchor;
            self.initialized = true;
            return Vec2::ZERO;
        }

        // Gravity acceleration (positive Y is down in Inochi2D screen space).
        let g = cfg.gravity * 980.0;
        let omega = cfg.frequency * std::f32::consts::TAU;
        let k = omega * omega;

        let rel = self.bob_pos - anchor;
        let dist = rel.length().max(1e-4);
        let dir = rel / dist;

        let mut acc = Vec2::new(0.0, g);

        match cfg.model_type {
            SimplePhysicsModelType::Pendulum => {
                // Restoring spring toward target length + angular damping
                let radial_force = (len - dist) * k * 4.0;
                acc += dir * radial_force;
                self.bob_vel += acc * dt;
                let damp = (-cfg.angle_damping * 3.0 * dt).exp();
                self.bob_vel *= damp;
                self.bob_pos += self.bob_vel * dt;

                // Enforce rigid length constraint
                let new_rel = self.bob_pos - anchor;
                let new_dist = new_rel.length().max(1e-4);
                self.bob_pos = anchor + (new_rel / new_dist) * len;
            }
            SimplePhysicsModelType::SpringPendulum => {
                let target = anchor + Vec2::new(0.0, len);
                acc += (target - self.bob_pos) * k;
                self.bob_vel += acc * dt;
                let damp = (-cfg.length_damping * 3.0 * dt).exp();
                self.bob_vel *= damp;
                self.bob_pos += self.bob_vel * dt;
            }
        }

        self.prev_anchor = anchor;

        let final_rel = (self.bob_pos - anchor) / len;
        let angle = final_rel.x.atan2(final_rel.y); // 0 = straight down
        let stretch = final_rel.length() - 1.0;

        let raw = match cfg.map_mode {
            SimplePhysicsMapMode::AngleLength => Vec2::new(angle, stretch),
            SimplePhysicsMapMode::LengthAngle => Vec2::new(stretch, angle),
            SimplePhysicsMapMode::XY => final_rel - Vec2::new(0.0, 1.0),
            SimplePhysicsMapMode::YX => Vec2::new(final_rel.y - 1.0, final_rel.x),
        };
        raw * cfg.output_scale
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pendulum_stays_bounded_and_stable() {
        let cfg = SimplePhysicsData::default();
        let mut st = SimplePhysicsState::default();
        for i in 0..120 {
            let anchor = Vec2::new((i as f32 * 0.1).sin() * 20.0, 0.0);
            let out = st.step(&cfg, anchor, 1.0 / 60.0);
            assert!(out.is_finite());
            assert!(out.length() < 10.0);
        }
    }
}
