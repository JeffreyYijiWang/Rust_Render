use crate::math::{Color, Point3, Real, Vec3};
use crate::ray::Ray;

use rand::{Rng, RngExt};

use crate::sampling::sample_square;

// ============================================================
// Camera Configuration
// ============================================================

#[derive(Clone)]
pub struct Camera {
    pub clip: Option<[f64; 2]>,
    pub optics: crate::optics::Optics,
    pub shutter: [f64; 2],
    pub height: Option<usize>,
    pub sampler: crate::pdf::Sampler,
    pub stratified: bool,
    pub aspect_ratio: Real,
    pub image_width: usize,
    pub samples_per_pixel: usize,
    pub background: Option<Color>,
    pub max_depth: u32,
    pub vfov: Real,
    pub lookfrom: Point3,
    pub lookat: Point3,
    pub vup: Vec3,
    pub defocus_angle: Real,
    pub focus_dist: Real,
}

// ============================================================
// Calculated Camera Properties
// ============================================================

pub struct CameraFrame {
    distortion: Option<crate::optics::Distortion>,
    film: Vec3,
    half_height: f64,
    params: (f64, Vec3, bool),
    shutter: [f64; 2],
    strata: usize,
    pub image_height: usize,

    center: Point3,
    pub pixel00_loc: Point3,

    pub pixel_delta_u: Vec3,
    pub pixel_delta_v: Vec3,
    pub lens: Option<(Vec3, Vec3)>,
}

// ============================================================
// Camera Frame Implementation
// ============================================================

impl CameraFrame {
    pub fn expose(
        &self,
        ray: Ray,
        rng: &mut rand::rngs::StdRng,
        mut trace: impl FnMut(Ray, &mut rand::rngs::StdRng) -> Color,
    ) -> Color {
        let (_, ratios, stochastic) = self.params;
        if ratios == Vec3::ONE || self.lens.is_none() {
            return trace(ray, rng);
        }
        let channel = |k: usize| {
            Ray::new(
                ray.origin,
                (ray.origin - self.center + ray.direction) * ratios[k] + (self.center - ray.origin),
                ray.time,
            )
        };
        let mut out = Color::ZERO;
        if stochastic {
            let k = rng.random_range(0..3);
            out[k] = 3. * trace(channel(k), rng)[k]
        } else {
            for k in 0..3 {
                out[k] = trace(channel(k), rng)[k]
            }
        }
        out
    }
    pub fn get_ray(&self, i: usize, j: usize, sample: usize, rng: &mut impl Rng) -> Ray {
        let mut offset = sample_square(rng);
        if self.strata > 0 {
            let (center, size) = crate::sampling::cell(self.strata, sample);
            offset = center + size * offset;
        }

        let mut pixel_sample = self.pixel00_loc
            + (i as Real + offset.x) * self.pixel_delta_u
            + (j as Real + offset.y) * self.pixel_delta_v;

        if let Some(d) = &self.distortion {
            let delta = pixel_sample - self.film;
            let r = delta.length() / self.half_height;
            if r > 0. {
                pixel_sample += delta * (d.inverse(r, self.params.0) / r - 1.)
            }
        }
        let ray_origin = if let Some((u, v)) = self.lens {
            // Sample the lens uniformly by area.
            let radius = rng.random::<Real>().sqrt();
            let (sin, cos) = (std::f64::consts::TAU * rng.random::<Real>()).sin_cos();
            self.center + radius * (cos * u + sin * v)
        } else {
            self.center
        };
        let ray_direction = pixel_sample - ray_origin;

        Ray::new(
            ray_origin,
            ray_direction,
            self.shutter[0] + (self.shutter[1] - self.shutter[0]) * rng.random::<f64>(),
        )
    }
}

// ============================================================
// Camera Implementation
// ============================================================

impl Camera {
    pub fn validate(&self) -> Result<(), &'static str> {
        if !(0.0 < self.vfov && self.vfov < 180.0) {
            return Err("Camera vfov must be between 0 and 180 degrees (exclusive)");
        }
        if !(0.0..180.0).contains(&self.defocus_angle) {
            return Err("Camera defocus_angle must be at least 0 and below 180 degrees");
        }
        if self.focus_dist <= 0.0 || !self.focus_dist.is_finite() {
            return Err("Camera focus_dist must be positive and finite");
        }
        let w = (self.lookfrom - self.lookat)
            .try_normalize()
            .ok_or("Camera lookfrom and lookat must be different")?;
        if self.vup.cross(w).try_normalize().is_none() {
            return Err("Camera vup must be nonzero and nonparallel to the view direction");
        }
        let h = self
            .height
            .unwrap_or(((self.image_width as f64 / self.aspect_ratio) as usize).max(1));
        self.optics.parameters(
            self.focus_dist,
            self.defocus_angle,
            self.image_width as f64 / h as f64,
        )?;
        Ok(())
    }

    // Calculate camera geometry and viewport properties.
    pub fn initialize(&self) -> CameraFrame {
        assert!(self.image_width > 0);
        assert!(self.samples_per_pixel > 0);
        assert!(self.aspect_ratio > 0.0);

        // Image dimensions
        let image_height = ((self.image_width as Real / self.aspect_ratio) as usize).max(1);

        let image_height = self.height.unwrap_or(image_height);

        let center = self.lookfrom;
        let w = (center - self.lookat).normalize();
        let u = self.vup.cross(w).normalize();
        let v = w.cross(u);
        let viewport_height = 2.0 * self.focus_dist * (self.vfov.to_radians() / 2.0).tan();

        let viewport_width = viewport_height * (self.image_width as Real / image_height as Real);

        let viewport_u = viewport_width * u;
        let viewport_v = -viewport_height * v;
        let radius = self
            .optics
            .lens_radius
            .unwrap_or_else(|| self.focus_dist * (self.defocus_angle.to_radians() / 2.).tan());
        let lens = (radius > 0.0).then(|| (radius * u, radius * v));

        let pixel_delta_u = viewport_u / self.image_width as Real;

        let pixel_delta_v = viewport_v / image_height as Real;

        let viewport_upper_left =
            center - self.focus_dist * w - viewport_u / 2.0 - viewport_v / 2.0;

        let pixel00_loc = viewport_upper_left + 0.5 * (pixel_delta_u + pixel_delta_v);

        CameraFrame {
            params: self
                .optics
                .parameters(
                    self.focus_dist,
                    self.defocus_angle,
                    self.image_width as f64 / image_height as f64,
                )
                .expect("validated camera"),
            distortion: self.optics.distortion.clone(),
            film: center - self.focus_dist * w,
            half_height: viewport_height * 0.5,
            strata: if self.stratified {
                self.samples_per_pixel
            } else {
                0
            },
            image_height,
            shutter: self.shutter,
            center,
            pixel00_loc,
            pixel_delta_u,
            pixel_delta_v,
            lens,
        }
    }

    // ========================================================
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::load_scene;
    use rand::{SeedableRng, rngs::StdRng};

    #[test]
    fn final_scene_uses_json_view_and_lens() {
        let camera = load_scene("scenes/bouncing_spheres.json").unwrap().camera;
        let frame = camera.initialize();
        let eye = Point3::new(13.0, 2.0, 3.0);
        assert_eq!(frame.center, eye);
        let middle = frame.pixel00_loc + 199.5 * frame.pixel_delta_u + 112.0 * frame.pixel_delta_v;
        assert!(middle.abs_diff_eq(eye - 10.0 * eye.normalize(), 1e-10));
        let height = 225.0 * frame.pixel_delta_v.length();
        assert!((height - 20.0 * 10.0_f64.to_radians().tan()).abs() < 1e-10);
        let ray = frame.get_ray(0, 0, 0, &mut StdRng::seed_from_u64(42));
        let offset = ray.origin - eye;
        assert!(offset.dot(eye).abs() < 1e-10);
        assert!(offset.length() > 0.0 && offset.length() <= 10.0 * 0.3_f64.to_radians().tan());
    }

    #[test]
    fn legacy_scene_defaults_to_pinhole() {
        let json = r#"{"camera":{"aspect_ratio":1,"image_width":100,"samples_per_pixel":1,"max_depth":5},"materials":{},"objects":[]}"#;
        let mut camera = crate::parser::parse_scene(json, std::path::Path::new("."))
            .unwrap()
            .camera;
        let frame = camera.initialize();
        assert_eq!(frame.center, Point3::ZERO);
        assert!(frame.lens.is_none());
        assert!(
            frame
                .pixel_delta_v
                .normalize()
                .abs_diff_eq(Vec3::NEG_Y, 1e-10)
        );
        camera.lookat = camera.lookfrom;
        assert!(camera.validate().is_err());
    }
}
