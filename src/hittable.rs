use crate::math::{Point3, Real, Vec3};
use crate::ray::Ray;

#[derive(Debug, Clone, Copy)]
pub struct HitRecord {
    pub p: Point3,
    pub normal: Vec3,
    pub t: Real,
    pub front_face: bool,
}

impl HitRecord {
    pub fn new(ray: &Ray, t: Real, outward: Vec3) -> Self {
        let front_face = ray.direction.dot(outward) < 0.0;
        Self {
            p: ray.at(t),
            normal: if front_face { outward } else { -outward },
            t,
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

pub trait Hittable {
    fn hit(&self, ray: &Ray, range: Interval) -> Option<HitRecord>;
}

// The whole scene can be intersected just like a single sphere.
#[derive(Default)]
pub struct World {
    objects: Vec<Box<dyn Hittable>>,
}

impl World {
    pub fn add(&mut self, object: impl Hittable + 'static) {
        self.objects.push(Box::new(object));
    }
}

impl Hittable for World {
    fn hit(&self, ray: &Ray, mut range: Interval) -> Option<HitRecord> {
        let mut nearest = None;
        for object in &self.objects {
            if let Some(hit) = object.hit(ray, range) {
                range.max = hit.t;
                nearest = Some(hit);
            }
        }
        nearest
    }
}
