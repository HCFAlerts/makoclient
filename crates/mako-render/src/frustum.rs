use glam::{Mat4, Vec3, Vec4};

#[derive(Debug, Clone, Copy)]
pub struct Frustum {
    planes: [Vec4; 6],
}

impl Frustum {
    pub fn from_view_proj(m: &Mat4) -> Self {
        let r0 = m.row(0);
        let r1 = m.row(1);
        let r2 = m.row(2);
        let r3 = m.row(3);
        Self {
            planes: [r3 + r0, r3 - r0, r3 + r1, r3 - r1, r2, r3 - r2],
        }
    }

    pub fn planes(&self) -> [[f32; 4]; 6] {
        self.planes.map(|p| p.to_array())
    }

    pub fn forward(&self) -> Vec3 {
        (self.planes[0] + self.planes[1])
            .truncate()
            .normalize_or_zero()
    }

    pub fn intersects_aabb(&self, min: Vec3, max: Vec3) -> bool {
        self.planes.iter().all(|p| {
            let n = p.truncate();
            let far = Vec3::new(
                if n.x >= 0.0 { max.x } else { min.x },
                if n.y >= 0.0 { max.y } else { min.y },
                if n.z >= 0.0 { max.z } else { min.z },
            );
            n.dot(far) + p.w >= 0.0
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Camera;

    fn frustum() -> Frustum {
        Frustum::from_view_proj(&Camera::new(Vec3::ZERO, 0.0, 0.0).view_proj(16.0 / 9.0))
    }

    fn cube(c: Vec3) -> (Vec3, Vec3) {
        (c - Vec3::splat(0.5), c + Vec3::splat(0.5))
    }

    #[test]
    fn box_ahead_is_visible() {
        let (a, b) = cube(Vec3::new(0.0, 0.0, -10.0));
        assert!(frustum().intersects_aabb(a, b));
    }

    #[test]
    fn box_behind_is_culled() {
        let (a, b) = cube(Vec3::new(0.0, 0.0, 10.0));
        assert!(!frustum().intersects_aabb(a, b));
    }

    #[test]
    fn box_far_to_the_side_is_culled() {
        let (a, b) = cube(Vec3::new(100.0, 0.0, -10.0));
        assert!(!frustum().intersects_aabb(a, b));
        let (a, b) = cube(Vec3::new(0.0, -100.0, -10.0));
        assert!(!frustum().intersects_aabb(a, b));
    }

    #[test]
    fn box_beyond_far_plane_is_culled() {
        let (a, b) = cube(Vec3::new(0.0, 0.0, -2000.0));
        assert!(!frustum().intersects_aabb(a, b));
    }

    #[test]
    fn forward_follows_the_camera() {
        let camera = Camera::new(Vec3::ZERO, 1.0, 0.3);
        let forward = Frustum::from_view_proj(&camera.view_proj(16.0 / 9.0)).forward();
        assert!(forward.dot(camera.forward()) > 0.999);
    }

    #[test]
    fn box_around_camera_is_visible() {
        assert!(frustum().intersects_aabb(Vec3::splat(-8.0), Vec3::splat(8.0)));
    }
}
