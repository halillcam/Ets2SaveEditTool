//! Orbit camera supporting rotate, pan, zoom, and reset operations.

use glam::{Mat4, Vec3};

const DEFAULT_YAW_RAD: f32 = 0.72;
const DEFAULT_PITCH_RAD: f32 = 0.42;
const DEFAULT_DISTANCE: f32 = 10.5;
const DEFAULT_TARGET: Vec3 = Vec3::new(0.0, 1.35, 0.0);

const MIN_PITCH_RAD: f32 = -1.35;
const MAX_PITCH_RAD: f32 = 1.48;
const MIN_DISTANCE: f32 = 2.0;
const MAX_DISTANCE: f32 = 40.0;

const ORBIT_SENSITIVITY: f32 = 0.0075;
const PAN_SENSITIVITY: f32 = 0.002;
const ZOOM_SENSITIVITY: f32 = 0.0012;
const FOV_Y_RAD: f32 = 45.0_f32.to_radians();
const NEAR_PLANE: f32 = 0.1;
const FAR_PLANE: f32 = 200.0;

/// Spherical orbit camera centered on a movable target point.
#[derive(Debug, Clone)]
pub struct OrbitCamera {
    yaw: f32,
    pitch: f32,
    distance: f32,
    target: Vec3,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            yaw: DEFAULT_YAW_RAD,
            pitch: DEFAULT_PITCH_RAD,
            distance: DEFAULT_DISTANCE,
            target: DEFAULT_TARGET,
        }
    }
}

impl OrbitCamera {
    /// Creates a camera positioned at the default framing for the PoC scene.
    pub fn new() -> Self {
        Self::default()
    }

    /// Rotates the camera around its target in response to mouse drag deltas.
    pub fn orbit(&mut self, delta_x: f32, delta_y: f32) {
        self.yaw -= delta_x * ORBIT_SENSITIVITY;
        self.pitch = (self.pitch + delta_y * ORBIT_SENSITIVITY).clamp(MIN_PITCH_RAD, MAX_PITCH_RAD);
    }

    /// Pans the target point along the camera's local right and up axes.
    pub fn pan(&mut self, delta_x: f32, delta_y: f32) {
        let eye = self.eye_position();
        let forward = (self.target - eye).normalize_or_zero();
        let right = forward.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(forward).normalize_or_zero();
        let scale = self.distance * PAN_SENSITIVITY;

        self.target += (-right * delta_x + up * delta_y) * scale;
    }

    /// Moves the camera closer to or farther from its target on wheel scroll.
    pub fn zoom(&mut self, scroll_delta: f32) {
        let factor = (scroll_delta * ZOOM_SENSITIVITY).exp();
        self.distance = (self.distance * factor).clamp(MIN_DISTANCE, MAX_DISTANCE);
    }

    /// Restores the initial framing.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Returns the world-space camera position.
    pub fn eye_position(&self) -> Vec3 {
        let cos_pitch = self.pitch.cos();
        let offset = Vec3::new(
            self.distance * cos_pitch * self.yaw.sin(),
            self.distance * self.pitch.sin(),
            self.distance * cos_pitch * self.yaw.cos(),
        );
        self.target + offset
    }

    /// Returns the combined right-handed view-projection matrix for `wgpu`.
    pub fn view_proj_matrix(&self, aspect_ratio: f32) -> Mat4 {
        let safe_aspect = aspect_ratio.max(0.01);
        let eye = self.eye_position();
        let view = glam::camera::rh::view::look_at_mat4(eye, self.target, Vec3::Y);
        let proj = glam::camera::rh::proj::directx::perspective(
            FOV_Y_RAD,
            safe_aspect,
            NEAR_PLANE,
            FAR_PLANE,
        );
        proj * view
    }

    /// Returns the current yaw angle in radians.
    pub fn yaw(&self) -> f32 {
        self.yaw
    }

    /// Returns the current pitch angle in radians.
    pub fn pitch(&self) -> f32 {
        self.pitch
    }

    /// Returns the current orbit distance from target.
    pub fn distance(&self) -> f32 {
        self.distance
    }

    /// Returns the current target point.
    pub fn target(&self) -> Vec3 {
        self.target
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orbit_updates_angles_and_clamps_pitch() {
        let mut camera = OrbitCamera::new();
        let initial_yaw = camera.yaw();

        camera.orbit(100.0, 10_000.0);
        assert!(camera.yaw() < initial_yaw);
        assert!((camera.pitch() - MAX_PITCH_RAD).abs() < f32::EPSILON);

        camera.orbit(0.0, -20_000.0);
        assert!((camera.pitch() - MIN_PITCH_RAD).abs() < f32::EPSILON);
    }

    #[test]
    fn zoom_clamps_within_bounds() {
        let mut camera = OrbitCamera::new();
        camera.zoom(-10_000.0);
        assert!((camera.distance() - MIN_DISTANCE).abs() < f32::EPSILON);

        camera.zoom(10_000.0);
        assert!((camera.distance() - MAX_DISTANCE).abs() < f32::EPSILON);
    }

    #[test]
    fn pan_and_reset_restore_default_state() {
        let mut camera = OrbitCamera::new();
        let default_target = camera.target();

        camera.pan(50.0, -20.0);
        assert_ne!(camera.target(), default_target);

        camera.orbit(40.0, 15.0);
        camera.zoom(120.0);
        camera.reset();

        assert_eq!(camera.target(), default_target);
        assert!((camera.distance() - DEFAULT_DISTANCE).abs() < f32::EPSILON);
        assert!((camera.yaw() - DEFAULT_YAW_RAD).abs() < f32::EPSILON);
    }

    #[test]
    fn view_proj_matrix_is_finite() {
        let camera = OrbitCamera::new();
        let matrix = camera.view_proj_matrix(16.0 / 9.0);
        assert!(matrix.is_finite());
    }
}
