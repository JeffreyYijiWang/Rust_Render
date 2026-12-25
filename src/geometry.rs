use crate::{
    bvh::{self, Bounds, Object},
    hittable::{HitRecord, Hittable, Interval},
    materials::{Isotropic, Material},
    math::Vec3,
    ray::Ray,
};
use glam::DMat3;
use rand::{RngExt, rngs::StdRng};
use std::sync::Arc;

pub struct Quad {
    pub triangle: bool,
    q: Vec3,
    u: Vec3,
    v: Vec3,
    normal: Vec3,
    w: Vec3,
    bounds: Bounds,
    mat: Arc<dyn Material>,
}
impl Quad {
    pub fn new(q: Vec3, u: Vec3, v: Vec3, mat: Arc<dyn Material>) -> Result<Self, &'static str> {
        let n = u.cross(v);
        let normal = n.try_normalize().ok_or("Quad edges must span a plane")?;
        let bounds = Bounds {
            min: q + u.min(Vec3::ZERO) + v.min(Vec3::ZERO) - 0.00005,
            max: q + u.max(Vec3::ZERO) + v.max(Vec3::ZERO) + 0.00005,
        };
        Ok(Self {
            triangle: false,
            q,
            u,
            v,
            normal,
            w: n / n.length_squared(),
            bounds,
            mat,
        })
    }
}
impl Hittable for Quad {
    fn bounds(&self) -> Bounds {
        self.bounds
    }
    fn hit(&self, ray: &Ray, range: Interval, _rng: &mut StdRng) -> Option<HitRecord<'_>> {
        let denom = self.normal.dot(ray.direction);
        if denom.abs() < 1e-10 {
            return None;
        }
        let t = self.normal.dot(self.q - ray.origin) / denom;
        if !range.surrounds(t) {
            return None;
        }
        let p = ray.at(t) - self.q;
        let a = self.w.dot(p.cross(self.v));
        let b = self.w.dot(self.u.cross(p));
        if !(0.0..=1.).contains(&a) || !(0.0..=1.).contains(&b) || (self.triangle && a + b > 1.) {
            return None;
        }
        let mut hit = HitRecord::new(ray, t, self.normal, self.mat.as_ref());
        hit.uv = (a, b);
        Some(hit)
    }
}

pub fn cuboid(a: Vec3, b: Vec3, mat: Arc<dyn Material>) -> Result<Object, &'static str> {
    cuboid_with(a, b, mat, crate::settings::Accel::Median, 4)
}
pub fn cuboid_with(
    a: Vec3,
    b: Vec3,
    mat: Arc<dyn Material>,
    mode: crate::settings::Accel,
    leaf: usize,
) -> Result<Object, &'static str> {
    let p = a.min(b);
    let d = a.max(b) - p;
    let (x, y, z) = (Vec3::X * d.x, Vec3::Y * d.y, Vec3::Z * d.z);
    let mut faces: Vec<Object> = Vec::new();
    for (q, u, v) in [
        (p + z, x, y),
        (p + x, -x, y),
        (p + x + z, -z, y),
        (p, z, y),
        (p + y + z, x, -z),
        (p, x, z),
    ] {
        faces.push(Box::new(Quad::new(q, u, v, mat.clone())?));
    }
    Ok(bvh::configured(faces, mode, leaf))
}

pub struct Instance {
    object: Object,
    rotation: DMat3,
    offset: Vec3,
    bounds: Bounds,
}
impl Instance {
    pub fn new(object: Object, angle: f64, offset: Vec3) -> Self {
        let rotation = DMat3::from_rotation_y(angle.to_radians());
        let b = object.bounds();
        let center = rotation * ((b.min + b.max) * 0.5) + offset;
        // Project the half-extents onto each world axis.
        let half = rotation.abs() * ((b.max - b.min) * 0.5);
        let bounds = Bounds {
            min: center - half,
            max: center + half,
        };
        Self {
            object,
            rotation,
            offset,
            bounds,
        }
    }
}
impl Hittable for Instance {
    fn bounds(&self) -> Bounds {
        self.bounds
    }
    fn hit(&self, ray: &Ray, range: Interval, rng: &mut StdRng) -> Option<HitRecord<'_>> {
        let inv = self.rotation.transpose();
        let local = Ray::new(
            inv * (ray.origin - self.offset),
            inv * ray.direction,
            ray.time,
        );
        let mut hit = self.object.hit(&local, range, rng)?;
        hit.p = ray.at(hit.t);
        hit.normal = self.rotation * hit.normal;
        Some(hit)
    }
}

pub struct Medium {
    pub boundary: Object,
    pub density: f64,
    pub phase: Isotropic,
}
impl Hittable for Medium {
    fn bounds(&self) -> Bounds {
        self.boundary.bounds()
    }
    fn hit(&self, ray: &Ray, range: Interval, rng: &mut StdRng) -> Option<HitRecord<'_>> {
        let first = self.boundary.hit(
            ray,
            Interval {
                min: f64::NEG_INFINITY,
                max: f64::INFINITY,
            },
            rng,
        )?;
        let second = self.boundary.hit(
            ray,
            Interval {
                min: first.t + 0.0001,
                max: f64::INFINITY,
            },
            rng,
        )?;
        let start = first.t.max(range.min).max(0.);
        let end = second.t.min(range.max);
        if start >= end {
            return None;
        }
        // Exponential free flight in world units, even for non-unit directions.
        let distance = -rng.random::<f64>().ln() / self.density;
        let t = start + distance / ray.direction.length();
        if t >= end {
            return None;
        }
        Some(HitRecord::new(ray, t, Vec3::X, &self.phase))
    }
}
