use crate::math::{Point3, Vec3, Real};

#[derive(Debug, Clone, Copy, Default)]
pub struct Ray {
    pub origin: Point3,
    pub direction: Vec3,
}

impl Ray {
    pub fn new(origin: Point3, direction: Vec3) -> Self {
        Self { origin, direction }
    }

    pub fn at(&self, t: Real) -> Point3 {
        self.origin + t * self.direction
    }
}