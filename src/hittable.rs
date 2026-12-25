use crate::materials::Material;
use crate::math::{Point3, Real, Vec3};
use crate::ray::Ray;

#[derive(Debug, Clone)]
pub struct HitRecord<'a> {
    pub object: Option<usize>,
    pub uv: (Real, Real),
    pub p: Point3,
    pub normal: Vec3,
    pub t: Real,
    pub mat: &'a dyn Material,
    pub front_face: bool,
}

impl<'a> HitRecord<'a> {
    pub fn new(ray: &Ray, t: Real, outward: Vec3, mat: &'a dyn Material) -> Self {
        let front_face = ray.direction.dot(outward) < 0.0;
        Self {
            object: None,
            uv: (0.0, 0.0),
            p: ray.at(t),
            normal: if front_face { outward } else { -outward },
            t,
            mat,
            front_face,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Interval {
    pub min: Real,
    pub max: Real,
}

impl Interval {
    pub fn surrounds(self, t: Real) -> bool {
        self.min < t && t < self.max
    }
}

pub trait Hittable: Send + Sync {
    fn occluded(&self, r: &Ray, range: Interval, rng: &mut rand::rngs::StdRng) -> bool {
        self.hit(r, range, rng).is_some()
    }
    fn bounds(&self) -> crate::bvh::Bounds;
    fn hit(
        &self,
        ray: &Ray,
        range: Interval,
        rng: &mut rand::rngs::StdRng,
    ) -> Option<HitRecord<'_>>;
}
