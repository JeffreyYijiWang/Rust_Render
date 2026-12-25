pub use glam::DVec3 as Vec3;

pub type Real = f64;
pub type Point3 = Vec3;
pub type Color = Vec3;

//using glam library 

pub fn near_zero(v: Vec3) -> bool {
    const EPSILON: Real = 1e-8;
    v.abs().max_element() < EPSILON
}