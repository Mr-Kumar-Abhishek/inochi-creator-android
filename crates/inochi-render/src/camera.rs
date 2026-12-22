use glam::{Mat4, Vec2, Vec3};

/// 2D orthographic camera for the Inochi Creator viewport.
#[derive(Debug, Clone)]
pub struct Camera2D {
    /// World-space center of the camera.
    pub position: Vec2,
    /// Zoom factor (1.0 = 1:1 pixel scale).
    pub zoom: f32,
    /// Rotation in radians.
    pub rotation: f32,
}

impl Default for Camera2D {
    fn default() -> Self {
        Self {
            position: Vec2::ZERO,
            zoom: 1.0,
            rotation: 0.0,
        }
    }
}

impl Camera2D {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Returns an orthographic projection-view matrix for a viewport of `viewport_size` pixels.
    ///
    /// Inochi2D uses +X right, +Y down.
    pub fn view_projection(&self, viewport_size: Vec2) -> Mat4 {
        let w = viewport_size.x.max(1.0);
        let h = viewport_size.y.max(1.0);
        let hw = (w * 0.5) / self.zoom.max(0.01);
        let hh = (h * 0.5) / self.zoom.max(0.01);

        // Orthographic with Y-down: top = -hh, bottom = +hh
        let proj = Mat4::orthographic_rh(-hw, hw, hh, -hh, -1000.0, 1000.0);
        let view = Mat4::from_rotation_z(-self.rotation)
            * Mat4::from_translation(Vec3::new(-self.position.x, -self.position.y, 0.0));
        proj * view
    }

    /// Converts a screen-space pixel coordinate `(0..w, 0..h)` into world-space coordinates.
    pub fn screen_to_world(&self, screen: Vec2, viewport_size: Vec2) -> Vec2 {
        let centered = (screen - viewport_size * 0.5) / self.zoom.max(0.01);
        let (s, c) = self.rotation.sin_cos();
        let rotated = Vec2::new(centered.x * c - centered.y * s, centered.x * s + centered.y * c);
        self.position + rotated
    }

    /// Converts a world-space coordinate into screen-space pixels.
    pub fn world_to_screen(&self, world: Vec2, viewport_size: Vec2) -> Vec2 {
        let rel = world - self.position;
        let (s, c) = (-self.rotation).sin_cos();
        let rotated = Vec2::new(rel.x * c - rel.y * s, rel.x * s + rel.y * c);
        rotated * self.zoom.max(0.01) + viewport_size * 0.5
    }

    /// Pans the camera by a screen-space delta (in pixels).
    pub fn pan_screen_delta(&mut self, delta: Vec2) {
        let scaled = delta / self.zoom.max(0.01);
        let (s, c) = self.rotation.sin_cos();
        let world_delta = Vec2::new(scaled.x * c - scaled.y * s, scaled.x * s + scaled.y * c);
        self.position -= world_delta;
    }

    /// Zooms by `factor` while keeping `screen_point` anchored to the same world point.
    pub fn zoom_around_screen_point(
        &mut self,
        factor: f32,
        screen_point: Vec2,
        viewport_size: Vec2,
    ) {
        let before = self.screen_to_world(screen_point, viewport_size);
        self.zoom = (self.zoom * factor).clamp(0.05, 32.0);
        let after = self.screen_to_world(screen_point, viewport_size);
        self.position += before - after;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_world_roundtrip() {
        let cam = Camera2D {
            position: Vec2::new(45.0, -30.0),
            zoom: 1.75,
            rotation: 0.25,
        };
        let vp = Vec2::new(1080.0, 2400.0);
        let pt = Vec2::new(312.5, 910.25);
        let world = cam.screen_to_world(pt, vp);
        let back = cam.world_to_screen(world, vp);
        assert!((back - pt).length() < 1e-3);
    }

    #[test]
    fn zoom_around_point_keeps_world_anchor_and_clamps() {
        let mut cam = Camera2D::default();
        let vp = Vec2::new(1000.0, 800.0);
        let anchor_screen = Vec2::new(720.0, 260.0);
        let world_before = cam.screen_to_world(anchor_screen, vp);
        cam.zoom_around_screen_point(2.5, anchor_screen, vp);
        let world_after = cam.screen_to_world(anchor_screen, vp);
        assert!((world_after - world_before).length() < 1e-3);

        cam.zoom_around_screen_point(1000.0, anchor_screen, vp);
        assert_eq!(cam.zoom, 32.0);
        cam.zoom_around_screen_point(0.0001, anchor_screen, vp);
        assert_eq!(cam.zoom, 0.05);

        cam.reset();
        assert_eq!(cam.zoom, 1.0);
        assert_eq!(cam.position, Vec2::ZERO);
    }

    #[test]
    fn pan_and_view_projection_orientation() {
        let mut cam = Camera2D::default();
        cam.pan_screen_delta(Vec2::new(40.0, -20.0));
        assert_eq!(cam.position, Vec2::new(-40.0, 20.0));

        let cam0 = Camera2D::default();
        let vp = cam0.view_projection(Vec2::new(200.0, 100.0));
        // Positive Y in world maps downward (negative NDC Y) in Y-down orthographic projection
        let ndc = vp.project_point3(Vec3::new(0.0, 50.0, 0.0));
        assert!(ndc.y < 0.0);
    }
}
