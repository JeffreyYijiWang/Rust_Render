use crate::color::write_color;
use crate::hittable::{Hittable, Interval};
use crate::math::{Color, Point3, Real, Vec3};
use crate::ray::Ray;

use rand::{rngs::StdRng, Rng, RngExt, SeedableRng};

use std::fs::File;
use std::io::{self, BufWriter, Write};
use crate::sampling::{ sample_square};


// ============================================================
// Camera Configuration
// ============================================================

pub struct Camera {
    pub aspect_ratio: Real,
    pub image_width: usize,
    pub samples_per_pixel: usize,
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

struct CameraFrame {
    image_height: usize,
    pixel_samples_scale: Real,

    center: Point3,
    pixel00_loc: Point3,

    pixel_delta_u: Vec3,
    pixel_delta_v: Vec3,
    lens: Option<(Vec3, Vec3)>,
}



// ============================================================
// Camera Frame Implementation
// ============================================================

impl CameraFrame {
    fn get_ray(
        &self,
        i: usize,
        j: usize,
        rng: &mut impl Rng,
    ) -> Ray {
        let offset = sample_square(rng);

        let pixel_sample = self.pixel00_loc
            + (i as Real + offset.x) * self.pixel_delta_u
            + (j as Real + offset.y) * self.pixel_delta_v;

        let ray_origin = if let Some((u, v)) = self.lens {
            // Sample the lens uniformly by area.
            let radius = rng.random::<Real>().sqrt();
            let (sin, cos) = (std::f64::consts::TAU * rng.random::<Real>()).sin_cos();
            self.center + radius * (cos * u + sin * v)
        } else {
            self.center
        };
        let ray_direction = pixel_sample - ray_origin;

        Ray::new(ray_origin, ray_direction)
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
        Ok(())
    }

    // Calculate camera geometry and viewport properties.
    fn initialize(&self) -> CameraFrame {
        assert!(self.image_width > 0);
        assert!(self.samples_per_pixel > 0);
        assert!(self.aspect_ratio > 0.0);

        // Image dimensions
        let image_height =
            ((self.image_width as Real / self.aspect_ratio) as usize)
                .max(1);

        let pixel_samples_scale =
            1.0 / self.samples_per_pixel as Real;

        let center = self.lookfrom;
        let w = (center - self.lookat).normalize();
        let u = self.vup.cross(w).normalize();
        let v = w.cross(u);
        let viewport_height = 2.0 * self.focus_dist * (self.vfov.to_radians() / 2.0).tan();

        let viewport_width = viewport_height
            * (self.image_width as Real / image_height as Real);

        let viewport_u = viewport_width * u;
        let viewport_v = -viewport_height * v;
        let lens = (self.defocus_angle > 0.0).then(|| {
            let radius = self.focus_dist * (self.defocus_angle.to_radians() / 2.0).tan();
            (radius * u, radius * v)
        });

        let pixel_delta_u =
            viewport_u / self.image_width as Real;

        let pixel_delta_v =
            viewport_v / image_height as Real;

        let viewport_upper_left = center
            - self.focus_dist * w
            - viewport_u / 2.0
            - viewport_v / 2.0;

        let pixel00_loc = viewport_upper_left
            + 0.5 * (pixel_delta_u + pixel_delta_v);

        CameraFrame {
            image_height,
            pixel_samples_scale,
            center,
            pixel00_loc,
            pixel_delta_u,
            pixel_delta_v,
            lens,
        }
    }


    // ========================================================
    // Ray Shading
    // ========================================================

    fn ray_color(
        &self,
        ray: &Ray,
        world: &dyn Hittable,
        depth: u32,
        rng: &mut StdRng,
    ) -> Color {
        if depth == 0 {
            return Color::ZERO;
        }

        let range = Interval {
            min: 0.001,
            max: Real::INFINITY,
        };

        // Check for geometry intersections
        if let Some(hit) = world.hit(ray, range) {
            // Material scattering
            if let Some(scatter) =
                hit.mat.scatter(ray, &hit, rng)
            {
                return scatter.attenuation
                    * self.ray_color(
                        &scatter.scattered,
                        world,
                        depth - 1,
                        rng,
                    );
            }

            // Material absorbed the ray
            return Color::ZERO;
        }

        // Background sky gradient
        let unit_direction = ray.direction.normalize();
        let a = 0.5 * (unit_direction.y + 1.0);

        Color::ONE.lerp(
            Color::new(0.5, 0.7, 1.0),
            a,
        )
    }


    // ========================================================
    // Rendering
    // ========================================================

    pub fn render(
        &self,
        world: &dyn Hittable,
        path: &str,
    ) -> io::Result<()> {
        let frame = self.initialize();
        let mut rng = StdRng::seed_from_u64(42);

        // Create output file
        let mut out = BufWriter::new(File::create(path)?);

        // PPM header
        writeln!(out, "P3")?;

        writeln!(
            out,
            "{} {}",
            self.image_width,
            frame.image_height
        )?;

        writeln!(out, "255")?;

        // Iterate through scanlines
        for j in 0..frame.image_height {
            eprint!(
                "\rScanlines remaining: {:3}",
                frame.image_height - j
            );

            // Iterate through pixels
            for i in 0..self.image_width {
                let mut pixel_color = Color::ZERO;

                // Antialiasing through stochastic supersampling
                for _ in 0..self.samples_per_pixel {
                    let ray = frame.get_ray(i, j, &mut rng);

                    pixel_color += self.ray_color(
                        &ray,
                        world,
                        self.max_depth,
                        &mut rng,
                    );
                }

                // Average accumulated radiance
                let final_color =
                    frame.pixel_samples_scale * pixel_color;

                // Gamma correction and output handled by color.rs
                write_color(&mut out, final_color)?;
            }
        }

        // Flush remaining output
        out.flush()?;

        eprintln!("\rDone. Wrote {path}                  ");

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::load_scene;

    #[test]
    fn final_scene_uses_json_view_and_lens() {
        let camera = load_scene("scenes/final.json").unwrap().camera;
        let frame = camera.initialize();
        let eye = Point3::new(13.0, 2.0, 3.0);
        assert_eq!(frame.center, eye);
        let middle = frame.pixel00_loc + 599.5 * frame.pixel_delta_u + 337.0 * frame.pixel_delta_v;
        assert!(middle.abs_diff_eq(eye - 10.0 * eye.normalize(), 1e-10));
        let height = 675.0 * frame.pixel_delta_v.length();
        assert!((height - 20.0 * 10.0_f64.to_radians().tan()).abs() < 1e-10);
        let ray = frame.get_ray(0, 0, &mut StdRng::seed_from_u64(42));
        let offset = ray.origin - eye;
        assert!(offset.dot(eye).abs() < 1e-10);
        assert!(offset.length() > 0.0 && offset.length() <= 10.0 * 0.3_f64.to_radians().tan());
    }

    #[test]
    fn legacy_scene_defaults_to_pinhole() {
        let mut camera = load_scene("scenes/metal.json").unwrap().camera;
        let frame = camera.initialize();
        assert_eq!(frame.center, Point3::ZERO);
        assert!(frame.lens.is_none());
        assert!(frame.pixel_delta_v.normalize().abs_diff_eq(Vec3::NEG_Y, 1e-10));
        camera.lookat = camera.lookfrom;
        assert!(camera.validate().is_err());
    }
}
