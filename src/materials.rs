use crate::hittable::HitRecord;
use crate::math::{Color,Real, near_zero};
use crate::ray::Ray;
use crate::sampling::{random_unit_vector};
use rand::{RngExt, rngs::StdRng};

// Material scattering result
pub struct ScatterRecord {
    pub attenuation: Color,
    pub scattered: Ray,
}

// Material interface
pub trait Material: Send + Sync + std::fmt::Debug {
    fn scatter(
        &self,
        _r_in: &Ray,
        _rec: &HitRecord<'_>,
        _rng: &mut StdRng,
    ) -> Option<ScatterRecord> {
        None
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Lambertian {
    albedo: Color,
}

impl Lambertian {
    pub fn new(albedo: Color) -> Self {
        Self { albedo }
    }
}

impl Material for Lambertian {
    fn scatter(
        &self,
        _r_in: &Ray,
        rec: &HitRecord<'_>,
        rng: &mut StdRng,
    ) -> Option<ScatterRecord> {

        let mut scatter_direction =
            rec.normal + random_unit_vector(rng);

        // Catch degenerate scatter direction
        if near_zero(scatter_direction) {
            scatter_direction = rec.normal;
        }

        Some(ScatterRecord {
            attenuation: self.albedo,
            scattered: Ray::new(rec.p, scatter_direction),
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
        Self { albedo, fuzz: fuzz.clamp(0.0, 1.0), }
    }
}

impl Material for Metal {
    fn scatter(
        &self,
        r_in: &Ray,
        rec: &HitRecord<'_>,
        rng: &mut StdRng,
    ) -> Option<ScatterRecord> {
        let reflected = r_in.direction.reflect(rec.normal);

         // Perturb reflection direction
        let scatter_direction =
            reflected + self.fuzz * random_unit_vector(rng);

        // Absorb rays scattered below the surface
        if scatter_direction.dot(rec.normal) <= 0.0 {
            return None;
        }

        Some(ScatterRecord {
            attenuation: self.albedo,
            scattered: Ray::new(rec.p, scatter_direction),
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Dielectric {
    refractive_index: Real,
}

impl Dielectric {
    pub fn new(refractive_index: Real) -> Self {
        assert!(
            refractive_index > 0.0
                && refractive_index.is_finite()
        );

        Self { refractive_index }
    }

    // Schlick's approximation for reflectance
    fn reflectance(cosine: Real, refraction_ratio: Real) -> Real {
        let r0 = (1.0 - refraction_ratio)
            / (1.0 + refraction_ratio);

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

        let cos_theta = (-unit_direction)
            .dot(rec.normal)
            .clamp(0.0, 1.0);

        let sin_theta =
            (1.0 - cos_theta * cos_theta).sqrt();

        // Total internal reflection
        let cannot_refract =
            refraction_ratio * sin_theta > 1.0;

        // Choose between reflection and refraction
        let direction =
            if cannot_refract
                || Self::reflectance(
                    cos_theta,
                    refraction_ratio,
                ) > rng.random::<Real>()
            {
                unit_direction.reflect(rec.normal)
            } else {
                unit_direction.refract(
                    rec.normal,
                    refraction_ratio,
                )
            };

        Some(ScatterRecord {
            attenuation,
            scattered: Ray::new(rec.p, direction),
        })
    }
}