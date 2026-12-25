//! Direction densities are measured per unit solid angle.
use crate::{
    math::Vec3,
    sampling::{random_on_hemisphere, random_unit_vector},
};
use rand::{RngExt, rngs::StdRng};
use serde::Deserialize;
use std::f64::consts::{PI, TAU};

#[derive(Debug, Default, Deserialize, PartialEq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum Sampling {
    #[default]
    Material,
    UniformHemisphere,
    Targets,
    Mixture,
}

// Rotate a direction in the local +Z frame into the given unit axis.
fn orient(axis: Vec3, z: f64, phi: f64) -> Vec3 {
    let helper = if axis.x.abs() > 0.9 { Vec3::Y } else { Vec3::X };
    let x = helper.cross(axis).normalize();
    let y = axis.cross(x);
    let (sin, cos) = phi.sin_cos();
    axis * z + (x * cos + y * sin) * (1. - z * z).max(0.).sqrt()
}

#[derive(Clone, Copy, Debug)]
pub enum Density {
    Cosine(Vec3),
    Isotropic,
}

impl Density {
    pub fn generate(self, rng: &mut StdRng) -> Vec3 {
        match self {
            Self::Cosine(n) => orient(n, rng.random::<f64>().sqrt(), TAU * rng.random::<f64>()),
            Self::Isotropic => random_unit_vector(rng),
        }
    }
    pub fn value(self, unit: Vec3) -> f64 {
        match self {
            Self::Cosine(n) => n.dot(unit).max(0.) / PI,
            Self::Isotropic => 1. / (4. * PI),
        }
    }
}

#[derive(Clone)]
pub enum Target {
    Cylinder(crate::sms::ring::Cylinder),
    Quad { q: Vec3, u: Vec3, v: Vec3 },
    Sphere { start: Vec3, end: Vec3, radius: f64 },
}

// Rationalized 1 - cos(theta_max) avoids cancellation for distant spheres.
fn cone_width(radius: f64, d2: f64) -> f64 {
    let s = radius * radius / d2;
    s / (1. + (1. - s).max(0.).sqrt())
}

impl Target {
    fn generate(&self, p: Vec3, time: f64, rng: &mut StdRng) -> Vec3 {
        match *self {
            Self::Cylinder(c) => {
                c.frame(
                    glam::DVec2::new(rng.random(), rng.random()),
                    None,
                    glam::DVec2::ZERO,
                )
                .p - p
            }
            Self::Quad { q, u, v } => q + u * rng.random::<f64>() + v * rng.random::<f64>() - p,
            Self::Sphere { start, end, radius } => {
                let axis = start.lerp(end, time) - p;
                let d2 = axis.length_squared();
                if d2 <= radius * radius {
                    return random_unit_vector(rng);
                }
                let z = 1. - rng.random::<f64>() * cone_width(radius, d2);
                orient(axis.normalize(), z, TAU * rng.random::<f64>())
            }
        }
    }
    fn value(&self, p: Vec3, time: f64, d: Vec3) -> f64 {
        match *self {
            Self::Cylinder(c) => {
                let ray = crate::ray::Ray::new(p, d, time);
                let mut min = 1e-8;
                let mut pdf = 0.;
                for _ in 0..2 {
                    let Some(t) = c.intersect(
                        &ray,
                        crate::hittable::Interval {
                            min,
                            max: f64::INFINITY,
                        },
                    ) else {
                        break;
                    };
                    let cos = c.radial(ray.at(t) - c.o).normalize().dot(d).abs();
                    if cos > 0. {
                        pdf += t * t / (cos * c.area())
                    }
                    min = t.next_up();
                }
                pdf
            }
            Self::Sphere { start, end, radius } => {
                let axis = start.lerp(end, time) - p;
                let d2 = axis.length_squared();
                if d2 <= radius * radius {
                    return 1. / (4. * PI);
                }
                let width = cone_width(radius, d2);
                if axis.normalize().dot(d) < 1. - width {
                    0.
                } else {
                    1. / (TAU * width)
                }
            }
            Self::Quad { q, u, v } => {
                let n = u.cross(v);
                let projected_area = n.dot(d);
                if projected_area == 0. {
                    return 0.;
                }
                let t = n.dot(q - p) / projected_area;
                if t <= 0. {
                    return 0.;
                }
                let local = p + t * d - q;
                let w = n / n.length_squared();
                let a = w.dot(local.cross(v));
                let b = w.dot(u.cross(local));
                if !(0.0..=1.).contains(&a) || !(0.0..=1.).contains(&b) {
                    return 0.;
                }
                t * t / projected_area.abs()
            }
        }
    }
}

#[derive(Default, Clone)]
pub struct Sampler {
    pub mode: Sampling,
    pub targets: Vec<Target>,
}
impl Sampler {
    pub fn pdf(&self, p: Vec3, time: f64, d: Vec3) -> f64 {
        self.targets
            .iter()
            .map(|t| t.value(p, time, d))
            .sum::<f64>()
            / self.targets.len().max(1) as f64
    }
    pub fn propose(&self, p: Vec3, time: f64, rng: &mut StdRng) -> Option<(Vec3, f64)> {
        if self.targets.is_empty() {
            return None;
        }
        let d = self.targets[rng.random_range(0..self.targets.len())]
            .generate(p, time, rng)
            .try_normalize()?;
        let pdf = self.pdf(p, time, d);
        (pdf > 0. && pdf.is_finite()).then_some((d, pdf))
    }

    // Return a direction and the ratio of scattering density to proposal density.
    pub fn sample(
        &self,
        law: Density,
        p: Vec3,
        time: f64,
        rng: &mut StdRng,
    ) -> Option<(Vec3, f64)> {
        let mix = match self.mode {
            Sampling::Material => return Some((law.generate(rng), 1.)),
            Sampling::UniformHemisphere => {
                return Some(match law {
                    Density::Cosine(n) => {
                        let d = random_on_hemisphere(n, rng);
                        (d, 2. * n.dot(d).max(0.))
                    }
                    Density::Isotropic => (law.generate(rng), 1.),
                });
            }
            Sampling::Targets => 1.,
            Sampling::Mixture => 0.5,
        };
        let count = self.targets.len();
        if count == 0 {
            return Some((law.generate(rng), 1.));
        }
        let d = if rng.random::<f64>() < mix {
            self.targets[rng.random_range(0..count)]
                .generate(p, time, rng)
                .try_normalize()?
        } else {
            law.generate(rng)
        };
        let scatter = law.value(d);
        if scatter <= 0. {
            return None;
        }
        // Evaluate every proposal, including ones that did not generate d.
        let target = self
            .targets
            .iter()
            .map(|t| t.value(p, time, d))
            .sum::<f64>()
            / count as f64;
        let pdf = (1. - mix) * scatter + mix * target;
        (pdf.is_finite() && pdf > 0.).then(|| (d, scatter / pdf))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    #[test]
    fn quad_change_of_variables_and_misses() {
        let q = Target::Quad {
            q: Vec3::new(-1., -1., 2.),
            u: 2. * Vec3::X,
            v: 2. * Vec3::Y,
        };
        assert_eq!(q.value(Vec3::ZERO, 0., Vec3::Z), 1.);
        for d in [Vec3::NEG_Z, Vec3::X, (Vec3::Z + Vec3::X).normalize()] {
            assert_eq!(q.value(Vec3::ZERO, 0., d), 0.);
        }
    }

    #[test]
    fn sphere_samples_stay_in_cone_at_shutter_time() {
        let s = Target::Sphere {
            start: Vec3::X * 2.,
            end: Vec3::Z * 2.,
            radius: 1.,
        };
        let mut rng = StdRng::seed_from_u64(5);
        let expected = 1. / (TAU * (1. - 0.75_f64.sqrt()));
        for _ in 0..1000 {
            let d = s.generate(Vec3::ZERO, 1., &mut rng);
            assert!(d.z >= 0.75_f64.sqrt());
            assert!((s.value(Vec3::ZERO, 1., d) - expected).abs() < 1e-10);
        }
        assert_eq!(s.value(Vec3::ZERO, 0., Vec3::Z), 0.);
        assert_eq!(s.value(Vec3::X * 2., 0., Vec3::Z), 1. / (4. * PI));
    }

    #[test]
    fn mixture_preserves_constant_radiance() {
        let mut rng = StdRng::seed_from_u64(84);
        let sampler = Sampler {
            mode: Sampling::Mixture,
            targets: vec![
                Target::Quad {
                    q: Vec3::new(-1., -1., 2.),
                    u: 2. * Vec3::X,
                    v: 2. * Vec3::Y,
                },
                Target::Sphere {
                    start: Vec3::Z * 2.,
                    end: Vec3::Z * 2.,
                    radius: 1.,
                },
            ],
        };
        for law in [Density::Cosine(Vec3::Z), Density::Isotropic] {
            let mut sum = 0.;
            for _ in 0..50000 {
                if let Some((_, weight)) = sampler.sample(law, Vec3::ZERO, 0., &mut rng) {
                    sum += weight;
                }
            }
            assert!((sum / 50000. - 1.).abs() < 0.02);
        }
    }
}
