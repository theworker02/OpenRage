// The camera never blinks. Legal asked us to mention the blind spots.
use glam::{Mat4, Vec3};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraMode {
    Orbit,
    Fly,
    /// Third-person follow for Z-up worlds (character controller).
    FollowZUp,
}

#[derive(Debug, Clone)]
pub struct Camera {
    pub mode: CameraMode,
    pub eye: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub fov_y_deg: f32,
    pub z_near: f32,
    pub z_far: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            mode: CameraMode::Orbit,
            eye: Vec3::new(0.0, 0.0, 3.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            yaw: 0.0,
            pitch: 0.2,
            distance: 3.0,
            fov_y_deg: 50.0,
            z_near: 0.05,
            z_far: 500.0,
        }
    }
}

impl Camera {
    pub fn sync_orbit_eye(&mut self) {
        let cp = self.pitch.cos();
        self.eye = self.target
            + Vec3::new(
                self.distance * self.yaw.cos() * cp,
                self.distance * self.pitch.sin(),
                self.distance * self.yaw.sin() * cp,
            );
    }

    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        let view = Mat4::look_at_rh(self.eye, self.target, self.up);
        let proj = Mat4::perspective_rh(
            self.fov_y_deg.to_radians(),
            aspect.max(0.01),
            self.z_near,
            self.z_far,
        );
        proj * view
    }

    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw += dx;
        self.pitch = (self.pitch + dy).clamp(-1.4, 1.4);
        self.sync_orbit_eye();
    }

    pub fn zoom(&mut self, delta: f32) {
        self.distance = (self.distance * (1.0 + delta)).clamp(0.2, 200.0);
        self.sync_orbit_eye();
    }

    pub fn fly(&mut self, forward: f32, right: f32, up: f32) {
        let forward_dir = (self.target - self.eye).normalize_or_zero();
        let right_dir = forward_dir.cross(self.up).normalize_or_zero();
        let move_v = forward_dir * forward + right_dir * right + self.up * up;
        self.eye += move_v;
        self.target += move_v;
    }

    /// Third-person follow for Z-up characters (`beh.aabb-character-controller`).
    ///
    /// `target` is the look-at point (typically feet + eye height). `yaw` is
    /// radians around +Z; `pitch` elevates the camera from the XY plane.
    pub fn follow_character_z_up(&mut self, target: Vec3, yaw: f32, pitch: f32, distance: f32) {
        self.mode = CameraMode::FollowZUp;
        self.up = Vec3::Z;
        self.target = target;
        self.yaw = yaw;
        self.pitch = pitch.clamp(-1.35, 1.35);
        self.distance = distance.clamp(0.5, 40.0);
        let cp = self.pitch.cos();
        self.eye = target
            + Vec3::new(
                self.distance * self.yaw.sin() * cp,
                self.distance * -self.yaw.cos() * cp,
                self.distance * self.pitch.sin(),
            );
    }

    /// Planar forward (+XY) from current follow/orbit yaw (Z-up).
    pub fn wish_forward_xy(&self) -> Vec3 {
        Vec3::new(self.yaw.sin(), -self.yaw.cos(), 0.0)
    }

    /// Planar right (+XY) from current follow/orbit yaw (Z-up).
    pub fn wish_right_xy(&self) -> Vec3 {
        Vec3::new(self.yaw.cos(), self.yaw.sin(), 0.0)
    }

    /// Frame an AABB so the mesh fills most of the view (orbit mode).
    pub fn frame_aabb(&mut self, min: [f32; 3], max: [f32; 3]) {
        let center = Vec3::new(
            (min[0] + max[0]) * 0.5,
            (min[1] + max[1]) * 0.5,
            (min[2] + max[2]) * 0.5,
        );
        let extent = Vec3::new(max[0] - min[0], max[1] - min[1], max[2] - min[2]);
        let radius = (extent.length() * 0.5).max(0.01);
        self.target = center;
        let half_fov = (self.fov_y_deg.to_radians() * 0.5).tan().max(0.01);
        self.distance = (radius / half_fov) * 1.35;
        self.distance = self.distance.clamp(0.2, 200.0);
        self.mode = CameraMode::Orbit;
        self.sync_orbit_eye();
    }
}
