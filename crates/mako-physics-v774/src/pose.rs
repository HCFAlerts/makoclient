use crate::aabb::Aabb;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pose {
    #[default]
    Standing,
    Crouching,
    Swimming,
    FallFlying,
    SpinAttack,
    Sleeping,
    Dying,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dimensions {
    pub width: f32,
    pub height: f32,
    pub eye_height: f32,
}

impl Pose {
    pub const fn dimensions(self) -> Dimensions {
        match self {
            Self::Standing => Dimensions {
                width: 0.6,
                height: 1.8,
                eye_height: 1.62,
            },
            Self::Crouching => Dimensions {
                width: 0.6,
                height: 1.5,
                eye_height: 1.27,
            },
            Self::Swimming | Self::FallFlying | Self::SpinAttack => Dimensions {
                width: 0.6,
                height: 0.6,
                eye_height: 0.4,
            },
            Self::Sleeping | Self::Dying => Dimensions {
                width: 0.2,
                height: 0.2,
                eye_height: 0.2,
            },
        }
    }

    pub fn aabb_at(self, x: f64, y: f64, z: f64) -> Aabb {
        let dims = self.dimensions();
        Aabb::from_feet(x, y, z, dims.width, dims.height)
    }
}
