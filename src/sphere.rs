use crate::hittable::{HitRecord, Hittable, Interval};
use crate::math::{Point3, Real};
use crate::ray::Ray;

use crate::materials::Material;

use std::sync::Arc;

pub struct Sphere {
    pub center: Point3,
    pub radius: Real,
    pub mat: Arc<dyn Material>,
}

impl Sphere {
    pub fn new(center: Point3, radius: Real,mat: Arc<dyn Material>) -> Self {
        assert!(radius.is_finite());
        Self { center, radius: radius.max(0.0) , mat}
    }
}

impl Hittable for Sphere {
    fn hit(&self, ray: &Ray, range: Interval) -> Option<HitRecord<'_>> {
        let oc = self.center - ray.origin;
        let a = ray.direction.length_squared();
        let h = ray.direction.dot(oc);
        let c = oc.length_squared() - self.radius * self.radius;
        let discriminant = h * h - a * c;
        if discriminant < 0.0 || a == 0.0 {
            return None;
        }

        // The near root may be behind the camera or outside our interval.
        let delta = discriminant.sqrt();
        let mut t = (h - delta) / a;
        if !range.surrounds(t) {
            t = (h + delta) / a;
            if !range.surrounds(t) {
                return None;
            }
        }

        let outward = (ray.at(t) - self.center) / self.radius;
        Some(HitRecord::new(ray, t, outward, self.mat.as_ref()))
    }
}
