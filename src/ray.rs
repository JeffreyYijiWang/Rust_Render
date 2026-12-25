use crate::math::{Point3, Real, Vec3};

#[derive(Debug, Clone, Copy, Default)]
pub struct Ray {
    pub time: Real,
    pub origin: Point3,
    pub direction: Vec3,
}

impl Ray {
    pub fn new(origin: Point3, direction: Vec3, time: Real) -> Self {
        Self {
            origin,
            direction,
            time,
        }
    }

    pub fn at(&self, t: Real) -> Point3 {
        self.origin + t * self.direction
    }
}
