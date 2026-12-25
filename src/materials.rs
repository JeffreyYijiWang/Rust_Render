use crate::hittable::HitRecord;
use crate::math::{Color, Real};
use crate::pdf::{Density, Sampler};
use crate::ray::Ray;
use crate::sampling::random_unit_vector;
use crate::texture::Texture;
use rand::{RngExt, rngs::StdRng};
use std::sync::Arc;

// Material scattering result
pub struct ScatterRecord {
    pub attenuation: Color,
    pub scattered: Ray,
}

// Material interface
pub trait Material: Send + Sync + std::fmt::Debug {
    fn wax(&self) -> Option<&crate::diffusion::Wax> {
        None
    }
    fn surface(&self, _h: &HitRecord) -> Option<crate::brdf::Surface> {
        None
    }
    fn continuous(&self, _h: &HitRecord) -> Option<(Density, Color)> {
        None
    }
    fn emitted(&self, _hit: &HitRecord) -> Color {
        Color::ZERO
    }
    fn scatter(
        &self,
        _r_in: &Ray,
        _rec: &HitRecord<'_>,
        _rng: &mut StdRng,
        _sampler: &Sampler,
    ) -> Option<ScatterRecord> {
        None
    }
}

#[derive(Debug, Clone)]
pub struct Lambertian {
    albedo: Arc<Texture>,
}

impl Lambertian {
    pub fn new(albedo: Arc<Texture>) -> Self {
        Self { albedo }
    }
}

impl Material for Lambertian {
    fn surface(&self, h: &HitRecord) -> Option<crate::brdf::Surface> {
        use crate::brdf::*;
        Some(Surface::new(
            Model::Lambertian,
            Params {
                base_color: self.albedo.value(h).into(),
                ..Default::default()
            },
            h.normal,
            h.front_face,
        ))
    }

    fn continuous(&self, h: &HitRecord) -> Option<(Density, Color)> {
        Some((Density::Cosine(h.normal), self.albedo.value(h)))
    }
    fn scatter(
        &self,
        ray: &Ray,
        rec: &HitRecord,
        rng: &mut StdRng,
        sampler: &Sampler,
    ) -> Option<ScatterRecord> {
        let (direction, weight) =
            sampler.sample(Density::Cosine(rec.normal), rec.p, ray.time, rng)?;
        Some(ScatterRecord {
            attenuation: self.albedo.value(rec) * weight,
            scattered: Ray::new(rec.p, direction, ray.time),
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Metal {
    albedo: Color,
    fuzz: Real,
}

impl Metal {
    pub fn new(albedo: Color, fuzz: Real) -> Self {
        Self {
            albedo,
            fuzz: fuzz.clamp(0.0, 1.0),
        }
    }
}

impl Material for Metal {
    fn scatter(
        &self,
        r_in: &Ray,
        rec: &HitRecord<'_>,
        rng: &mut StdRng,
        _sampler: &Sampler,
    ) -> Option<ScatterRecord> {
        let reflected = r_in.direction.normalize().reflect(rec.normal);

        // Perturb reflection direction
        let scatter_direction = reflected + self.fuzz * random_unit_vector(rng);

        // Absorb rays scattered below the surface
        if scatter_direction.dot(rec.normal) <= 0.0 {
            return None;
        }

        Some(ScatterRecord {
            attenuation: self.albedo,
            scattered: Ray::new(rec.p, scatter_direction, r_in.time),
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Dielectric {
    refractive_index: Real,
}

impl Dielectric {
    pub fn new(refractive_index: Real) -> Self {
        assert!(refractive_index > 0.0 && refractive_index.is_finite());

        Self { refractive_index }
    }

    // Schlick's approximation for reflectance
    fn reflectance(cosine: Real, refraction_ratio: Real) -> Real {
        let r0 = (1.0 - refraction_ratio) / (1.0 + refraction_ratio);

        let r0 = r0 * r0;

        r0 + (1.0 - r0) * (1.0 - cosine).powi(5)
    }
}

impl Material for Dielectric {
    fn scatter(
        &self,
        r_in: &Ray,
        rec: &HitRecord<'_>,
        rng: &mut StdRng,
        _sampler: &Sampler,
    ) -> Option<ScatterRecord> {
        // Glass does not absorb light in this model
        let attenuation = Color::ONE;

        // Determine whether the ray enters or exits the material
        let refraction_ratio = if rec.front_face {
            1.0 / self.refractive_index
        } else {
            self.refractive_index
        };

        let unit_direction = r_in.direction.normalize();

        let cos_theta = (-unit_direction).dot(rec.normal).clamp(0.0, 1.0);

        let sin_theta = (1.0 - cos_theta * cos_theta).sqrt();

        // Total internal reflection
        let cannot_refract = refraction_ratio * sin_theta > 1.0;

        // Choose between reflection and refraction
        let direction = if cannot_refract
            || Self::reflectance(cos_theta, refraction_ratio) > rng.random::<Real>()
        {
            unit_direction.reflect(rec.normal)
        } else {
            unit_direction.refract(rec.normal, refraction_ratio)
        };

        Some(ScatterRecord {
            attenuation,
            scattered: Ray::new(rec.p, direction, r_in.time),
        })
    }
}
#[derive(Debug)]
pub struct DiffuseLight {
    pub emission: Arc<Texture>,
    pub one_sided: bool,
}
impl Material for DiffuseLight {
    fn emitted(&self, hit: &HitRecord) -> Color {
        if self.one_sided && !hit.front_face {
            Color::ZERO
        } else {
            self.emission.value(hit)
        }
    }
}

#[derive(Debug)]
pub struct Isotropic(pub Arc<Texture>);
impl Material for Isotropic {
    fn continuous(&self, h: &HitRecord) -> Option<(Density, Color)> {
        Some((Density::Isotropic, self.0.value(h)))
    }
    fn scatter(
        &self,
        ray: &Ray,
        rec: &HitRecord,
        rng: &mut StdRng,
        sampler: &Sampler,
    ) -> Option<ScatterRecord> {
        let (direction, weight) = sampler.sample(Density::Isotropic, rec.p, ray.time, rng)?;
        Some(ScatterRecord {
            attenuation: self.0.value(rec) * weight,
            scattered: Ray::new(rec.p, direction, ray.time),
        })
    }
}
