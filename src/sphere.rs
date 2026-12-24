use crate::hittable::{HitRecord, Hittable, Interval};
use crate::math::{Point3, Real};
use crate::ray::Ray;

pub struct Sphere {
    center: Point3,
    radius: Real,
}

impl Sphere {
    pub fn new(center: Point3, radius: Real) -> Self {
        assert!(radius > 0.0 && radius.is_finite());
        Self { center, radius }
    }
}

impl Hittable for Sphere {
    fn hit(&self, ray: &Ray, range: Interval) -> Option<HitRecord> {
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
        Some(HitRecord::new(ray, t, outward))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{hittable::World, math::Vec3};

    const RANGE: Interval = Interval { min: 0.0, max: Real::INFINITY };

    #[test]
    fn inside_ray_uses_far_root() {
        let sphere = Sphere::new(Point3::ZERO, 1.0);
        let ray = Ray::new(Point3::ZERO, Vec3::X);
        let hit = sphere.hit(&ray, RANGE).unwrap();
        assert!(!hit.front_face);
        assert_eq!(hit.normal, -Vec3::X);
        assert_eq!(hit.t, 1.0);
    }

    #[test]
    fn ignores_sphere_behind_camera() {
        let sphere = Sphere::new(Point3::Z, 0.5);
        assert!(sphere.hit(&Ray::new(Point3::ZERO, -Vec3::Z), RANGE).is_none());
    }

    #[test]
    fn nearest_hit_wins_in_both_orders() {
        for depths in [[1.0, 3.0], [3.0, 1.0]] {
            let mut world = World::default();
            for z in depths {
                world.add(Sphere::new(-Vec3::Z * z, 0.5));
            }
            let ray = Ray::new(Point3::ZERO, -Vec3::Z);
            let hit = world.hit(&ray, RANGE).unwrap();
            assert_eq!(hit.t, 0.5);
            assert!(hit.front_face);
            assert_eq!(hit.normal, Vec3::Z);
        }
    }
}
