//! Orbit camera supporting exterior presets, interior cabin mode, rotate, pan, zoom, and reset.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Mat4, Vec3};

const DEFAULT_YAW_RAD: f32 = 0.72;
const DEFAULT_PITCH_RAD: f32 = 0.42;
const DEFAULT_DISTANCE: f32 = 10.5;
const DEFAULT_EXTERIOR_TARGET: Vec3 = Vec3::new(0.0, 1.35, 0.0);
const DEFAULT_INTERIOR_TARGET: Vec3 = Vec3::new(0.0, 2.20, -1.65);

const EXTERIOR_MIN_PITCH_RAD: f32 = -1.35;
const EXTERIOR_MAX_PITCH_RAD: f32 = 1.48;
const EXTERIOR_MIN_DISTANCE: f32 = 2.0;
const EXTERIOR_MAX_DISTANCE: f32 = 40.0;
const EXTERIOR_FOV_Y_RAD: f32 = 45.0_f32.to_radians();
const EXTERIOR_NEAR_PLANE: f32 = 0.1;
const EXTERIOR_FAR_PLANE: f32 = 200.0;

const INTERIOR_DEFAULT_YAW_RAD: f32 = -0.24;
const INTERIOR_DEFAULT_PITCH_RAD: f32 = 0.05;
const INTERIOR_DEFAULT_DISTANCE: f32 = 0.78;
const INTERIOR_MIN_PITCH_RAD: f32 = -0.85;
const INTERIOR_MAX_PITCH_RAD: f32 = 0.90;
const INTERIOR_MIN_DISTANCE: f32 = 0.15;
const INTERIOR_MAX_DISTANCE: f32 = 2.6;
const INTERIOR_PAN_LIMIT_XZ: f32 = 1.6;
const INTERIOR_PAN_LIMIT_Y: f32 = 0.95;
const INTERIOR_FOV_Y_RAD: f32 = 72.0_f32.to_radians();
const INTERIOR_NEAR_PLANE: f32 = 0.02;
const INTERIOR_FAR_PLANE: f32 = 40.0;

const ORBIT_SENSITIVITY: f32 = 0.0075;
const PAN_SENSITIVITY: f32 = 0.002;
const ZOOM_SENSITIVITY: f32 = 0.0012;

/// Camera interaction mode (exterior truck inspection vs interior cabin preview).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraMode {
    Exterior,
    Interior,
}

/// Quick camera angle presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraPreset {
    Front,
    Rear,
    Left,
    Right,
    Top,
    Isometric,
    Interior,
}

/// Spherical orbit camera centered on a movable target point.
#[derive(Debug, Clone)]
pub struct OrbitCamera {
    mode: CameraMode,
    yaw: f32,
    pitch: f32,
    distance: f32,
    target: Vec3,
    exterior_target: Vec3,
    interior_target: Vec3,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            mode: CameraMode::Exterior,
            yaw: DEFAULT_YAW_RAD,
            pitch: DEFAULT_PITCH_RAD,
            distance: DEFAULT_DISTANCE,
            target: DEFAULT_EXTERIOR_TARGET,
            exterior_target: DEFAULT_EXTERIOR_TARGET,
            interior_target: DEFAULT_INTERIOR_TARGET,
        }
    }
}

impl OrbitCamera {
    /// Creates a camera positioned at the default framing for the scene.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the active camera mode (`Exterior` or `Interior`).
    pub fn mode(&self) -> CameraMode {
        self.mode
    }

    /// Switches between exterior orbit and interior cabin inspection modes.
    pub fn set_mode(&mut self, mode: CameraMode) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        match mode {
            CameraMode::Exterior => {
                self.target = self.exterior_target;
                self.yaw = DEFAULT_YAW_RAD;
                self.pitch = DEFAULT_PITCH_RAD;
                self.distance = DEFAULT_DISTANCE;
            }
            CameraMode::Interior => {
                self.target = self.interior_target;
                self.yaw = INTERIOR_DEFAULT_YAW_RAD;
                self.pitch = INTERIOR_DEFAULT_PITCH_RAD;
                self.distance = INTERIOR_DEFAULT_DISTANCE;
            }
        }
    }

    /// Applies one of the quick inspection camera presets.
    pub fn apply_preset(&mut self, preset: CameraPreset) {
        match preset {
            CameraPreset::Interior => {
                self.mode = CameraMode::Interior;
                self.target = self.interior_target;
                self.yaw = INTERIOR_DEFAULT_YAW_RAD;
                self.pitch = INTERIOR_DEFAULT_PITCH_RAD;
                self.distance = INTERIOR_DEFAULT_DISTANCE;
            }
            other => {
                self.mode = CameraMode::Exterior;
                self.target = self.exterior_target;
                match other {
                    CameraPreset::Front => {
                        self.yaw = PI;
                        self.pitch = 0.14;
                        self.distance = self.distance.clamp(6.0, 14.0);
                    }
                    CameraPreset::Rear => {
                        self.yaw = 0.0;
                        self.pitch = 0.16;
                        self.distance = self.distance.clamp(6.0, 14.0);
                    }
                    CameraPreset::Left => {
                        self.yaw = -FRAC_PI_2;
                        self.pitch = 0.12;
                        self.distance = self.distance.clamp(7.0, 16.0);
                    }
                    CameraPreset::Right => {
                        self.yaw = FRAC_PI_2;
                        self.pitch = 0.12;
                        self.distance = self.distance.clamp(7.0, 16.0);
                    }
                    CameraPreset::Top => {
                        self.yaw = PI;
                        self.pitch = 1.44;
                        self.distance = self.distance.clamp(9.0, 18.0);
                    }
                    CameraPreset::Isometric => {
                        self.yaw = -2.42;
                        self.pitch = 0.30;
                        self.distance = DEFAULT_DISTANCE;
                    }
                    CameraPreset::Interior => unreachable!(),
                }
            }
        }
    }

    /// Updates exterior target and framing distance to fit an axis-aligned bounding box.
    pub fn frame_bounds(&mut self, min: Vec3, max: Vec3) {
        let center = (min + max) * 0.5;
        let radius = ((max - min) * 0.5).length().max(1.5);
        self.exterior_target = center;
        if self.mode == CameraMode::Exterior {
            self.target = center;
            self.distance = (radius * 2.35).clamp(EXTERIOR_MIN_DISTANCE, EXTERIOR_MAX_DISTANCE);
        }
    }

    /// Updates the anchor point used when switching to [`CameraMode::Interior`].
    pub fn set_interior_anchor(&mut self, anchor: Vec3) {
        self.interior_target = anchor;
        if self.mode == CameraMode::Interior {
            self.target = anchor;
        }
    }

    /// Rotates the camera around its target in response to mouse drag deltas.
    pub fn orbit(&mut self, delta_x: f32, delta_y: f32) {
        let (min_pitch, max_pitch) = self.pitch_limits();
        self.yaw -= delta_x * ORBIT_SENSITIVITY;
        self.pitch = (self.pitch + delta_y * ORBIT_SENSITIVITY).clamp(min_pitch, max_pitch);
    }

    /// Pans the target point along the camera's local right and up axes.
    pub fn pan(&mut self, delta_x: f32, delta_y: f32) {
        let eye = self.eye_position();
        let forward = (self.target - eye).normalize_or_zero();
        let right = forward.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(forward).normalize_or_zero();
        let scale = self.distance * PAN_SENSITIVITY;

        self.target += (-right * delta_x + up * delta_y) * scale;
        if self.mode == CameraMode::Interior {
            let offset = self.target - self.interior_target;
            self.target = self.interior_target
                + Vec3::new(
                    offset.x.clamp(-INTERIOR_PAN_LIMIT_XZ, INTERIOR_PAN_LIMIT_XZ),
                    offset.y.clamp(-INTERIOR_PAN_LIMIT_Y, INTERIOR_PAN_LIMIT_Y),
                    offset.z.clamp(-INTERIOR_PAN_LIMIT_XZ, INTERIOR_PAN_LIMIT_XZ),
                );
        }
    }

    /// Moves the camera closer to or farther from its target on wheel scroll.
    pub fn zoom(&mut self, scroll_delta: f32) {
        let (min_dist, max_dist) = self.distance_limits();
        let factor = (scroll_delta * ZOOM_SENSITIVITY).exp();
        self.distance = (self.distance * factor).clamp(min_dist, max_dist);
    }

    /// Restores the initial framing for the active mode (or resets to default exterior).
    pub fn reset(&mut self) {
        let exterior_target = self.exterior_target;
        let interior_target = self.interior_target;
        *self = Self {
            exterior_target,
            interior_target,
            target: exterior_target,
            ..Self::default()
        };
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
        let (fov, near, far) = match self.mode {
            CameraMode::Exterior => (EXTERIOR_FOV_Y_RAD, EXTERIOR_NEAR_PLANE, EXTERIOR_FAR_PLANE),
            CameraMode::Interior => (INTERIOR_FOV_Y_RAD, INTERIOR_NEAR_PLANE, INTERIOR_FAR_PLANE),
        };
        let proj = glam::camera::rh::proj::directx::perspective(fov, safe_aspect, near, far);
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

    fn pitch_limits(&self) -> (f32, f32) {
        match self.mode {
            CameraMode::Exterior => (EXTERIOR_MIN_PITCH_RAD, EXTERIOR_MAX_PITCH_RAD),
            CameraMode::Interior => (INTERIOR_MIN_PITCH_RAD, INTERIOR_MAX_PITCH_RAD),
        }
    }

    fn distance_limits(&self) -> (f32, f32) {
        match self.mode {
            CameraMode::Exterior => (EXTERIOR_MIN_DISTANCE, EXTERIOR_MAX_DISTANCE),
            CameraMode::Interior => (INTERIOR_MIN_DISTANCE, INTERIOR_MAX_DISTANCE),
        }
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
        assert!((camera.pitch() - EXTERIOR_MAX_PITCH_RAD).abs() < f32::EPSILON);

        camera.orbit(0.0, -20_000.0);
        assert!((camera.pitch() - EXTERIOR_MIN_PITCH_RAD).abs() < f32::EPSILON);
    }

    #[test]
    fn zoom_clamps_within_bounds() {
        let mut camera = OrbitCamera::new();
        camera.zoom(-10_000.0);
        assert!((camera.distance() - EXTERIOR_MIN_DISTANCE).abs() < f32::EPSILON);

        camera.zoom(10_000.0);
        assert!((camera.distance() - EXTERIOR_MAX_DISTANCE).abs() < f32::EPSILON);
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

    #[test]
    fn presets_and_interior_mode_enforce_bounds() {
        let mut camera = OrbitCamera::new();
        camera.apply_preset(CameraPreset::Front);
        assert_eq!(camera.mode(), CameraMode::Exterior);
        assert!((camera.yaw() - PI).abs() < 1e-4);

        camera.apply_preset(CameraPreset::Top);
        assert!(camera.pitch() > 1.3);

        camera.apply_preset(CameraPreset::Interior);
        assert_eq!(camera.mode(), CameraMode::Interior);
        assert!(camera.distance() <= INTERIOR_MAX_DISTANCE);

        // Interior pan must clamp within cabin limits.
        let anchor = camera.target();
        camera.pan(100_000.0, 100_000.0);
        let delta = camera.target() - anchor;
        assert!(delta.x.abs() <= INTERIOR_PAN_LIMIT_XZ + 1e-4);
        assert!(delta.y.abs() <= INTERIOR_PAN_LIMIT_Y + 1e-4);
        assert!(delta.z.abs() <= INTERIOR_PAN_LIMIT_XZ + 1e-4);

        // Interior zoom stays tightly bounded.
        camera.zoom(10_000.0);
        assert!((camera.distance() - INTERIOR_MAX_DISTANCE).abs() < f32::EPSILON);
        camera.zoom(-10_000.0);
        assert!((camera.distance() - INTERIOR_MIN_DISTANCE).abs() < f32::EPSILON);
    }
}
