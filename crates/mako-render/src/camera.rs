use glam::{Mat4, Vec3};

const MAX_PITCH: f32 = std::f32::consts::FRAC_PI_2 - 0.01;
const MOUSE_SENSITIVITY: f32 = 0.0025;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MoveInput {
    pub forward: f32,
    pub right: f32,
    pub up: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub position: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub fov_y: f32,
}

impl Camera {
    pub fn new(position: Vec3, yaw: f32, pitch: f32) -> Self {
        Self {
            position,
            yaw,
            pitch: pitch.clamp(-MAX_PITCH, MAX_PITCH),
            fov_y: 70.0_f32.to_radians(),
        }
    }

    pub fn forward(&self) -> Vec3 {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        Vec3::new(-sin_yaw * cos_pitch, sin_pitch, -cos_yaw * cos_pitch)
    }

    fn flat_forward(&self) -> Vec3 {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        Vec3::new(-sin_yaw, 0.0, -cos_yaw)
    }

    fn flat_right(&self) -> Vec3 {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        Vec3::new(cos_yaw, 0.0, -sin_yaw)
    }

    pub fn rotate(&mut self, dx: f32, dy: f32) {
        self.yaw -= dx * MOUSE_SENSITIVITY;
        self.pitch = (self.pitch - dy * MOUSE_SENSITIVITY).clamp(-MAX_PITCH, MAX_PITCH);
    }

    pub fn translate(&mut self, input: MoveInput, dt: f32, speed: f32) {
        let mut flat = self.flat_forward() * input.forward + self.flat_right() * input.right;
        if flat.length_squared() > 1.0 {
            flat = flat.normalize();
        }
        self.position += (flat + Vec3::Y * input.up.clamp(-1.0, 1.0)) * speed * dt;
    }

    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        let view = Mat4::look_to_rh(self.position, self.forward(), Vec3::Y);
        let proj = Mat4::perspective_rh(self.fov_y, aspect.max(0.01), 0.05, 1000.0);
        proj * view
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-5
    }

    #[test]
    fn default_yaw_looks_north() {
        let camera = Camera::new(Vec3::ZERO, 0.0, 0.0);
        assert!(close(camera.forward(), Vec3::NEG_Z));
    }

    #[test]
    fn mouse_right_turns_right() {
        let mut camera = Camera::new(Vec3::ZERO, 0.0, 0.0);
        camera.rotate(100.0, 0.0);
        assert!(camera.forward().x > 0.0);
    }

    #[test]
    fn pitch_is_clamped() {
        let mut camera = Camera::new(Vec3::ZERO, 0.0, 0.0);
        camera.rotate(0.0, -1.0e6);
        assert!(camera.pitch <= MAX_PITCH);
        camera.rotate(0.0, 1.0e6);
        assert!(camera.pitch >= -MAX_PITCH);
    }

    #[test]
    fn forward_moves_along_the_ground_plane() {
        let mut camera = Camera::new(Vec3::ZERO, 0.0, 0.5);
        camera.translate(
            MoveInput {
                forward: 1.0,
                ..Default::default()
            },
            1.0,
            2.0,
        );
        assert!(close(camera.position, Vec3::new(0.0, 0.0, -2.0)));
    }

    #[test]
    fn diagonal_movement_is_not_faster() {
        let mut camera = Camera::new(Vec3::ZERO, 0.0, 0.0);
        camera.translate(
            MoveInput {
                forward: 1.0,
                right: 1.0,
                up: 0.0,
            },
            1.0,
            3.0,
        );
        assert!((camera.position.length() - 3.0).abs() < 1e-5);
    }

    #[test]
    fn vertical_movement_ignores_pitch() {
        let mut camera = Camera::new(Vec3::ZERO, 1.0, 0.7);
        camera.translate(
            MoveInput {
                up: -1.0,
                ..Default::default()
            },
            0.5,
            2.0,
        );
        assert!(close(camera.position, Vec3::new(0.0, -1.0, 0.0)));
    }

    #[test]
    fn point_ahead_projects_inside_clip_volume() {
        let camera = Camera::new(Vec3::ZERO, 0.0, 0.0);
        let clip = camera.view_proj(16.0 / 9.0) * Vec3::new(0.0, 0.0, -5.0).extend(1.0);
        let ndc = clip.truncate() / clip.w;
        assert!(ndc.x.abs() < 1e-5 && ndc.y.abs() < 1e-5);
        assert!((0.0..1.0).contains(&ndc.z));
    }

    #[test]
    fn point_behind_is_clipped() {
        let camera = Camera::new(Vec3::ZERO, 0.0, 0.0);
        let clip = camera.view_proj(1.0) * Vec3::new(0.0, 0.0, 5.0).extend(1.0);
        assert!(clip.w < 0.0);
    }
}
