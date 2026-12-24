use crate::color::write_color;
use crate::hittable::{Hittable, Interval};
use crate::math::{Color, Point3, Real, Vec3};
use crate::ray::Ray;

use rand::{rngs::StdRng, Rng, RngExt, SeedableRng};

use std::fs::File;
use std::io::{self, BufWriter, Write};


// ============================================================
// Rendering Modes
// ============================================================

#[derive(Debug, Clone, Copy)]
pub enum Mode {
    Normals,
    Hemisphere,
    Lambertian,
}

// ============================================================
// Camera Configuration
// ============================================================

pub struct Camera {
    pub aspect_ratio: Real,
    pub image_width: usize,
    pub samples_per_pixel: usize,
    pub max_depth: u32,
    pub mode: Mode,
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
}


// ============================================================
// Sampling Utilities
// ============================================================

// Returns a random point within a unit square centered at zero.
fn sample_square(rng: &mut impl Rng) -> Vec3 {
    Vec3::new(
        rng.random::<Real>() - 0.5,
        rng.random::<Real>() - 0.5,
        0.0,
    )
}


// Returns a uniformly distributed random unit vector.
fn random_unit_vector(rng: &mut impl Rng) -> Vec3 {
    loop {
        let v = Vec3::new(
            rng.random_range(-1.0..1.0),
            rng.random_range(-1.0..1.0),
            rng.random_range(-1.0..1.0),
        );

        let len_squared = v.length_squared();

        if len_squared > 1e-160 && len_squared <= 1.0 {
            return v / len_squared.sqrt();
        }
    }
}


// Returns a random unit vector on the hemisphere
// oriented around the surface normal.
fn random_on_hemisphere(
    normal: Vec3,
    rng: &mut impl Rng,
) -> Vec3 {
    let direction = random_unit_vector(rng);

    if direction.dot(normal) > 0.0 {
        direction
    } else {
        -direction
    }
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

        let ray_origin = self.center;
        let ray_direction = pixel_sample - ray_origin;

        Ray::new(ray_origin, ray_direction)
    }
}


// ============================================================
// Camera Implementation
// ============================================================

impl Camera {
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

        let center = Point3::ZERO;

        let focal_length: Real = 1.0;
        let viewport_height: Real = 2.0;

        let viewport_width = viewport_height
            * (self.image_width as Real / image_height as Real);

        let viewport_u = viewport_width * Vec3::X;
        let viewport_v = viewport_height * Vec3::NEG_Y;

        let pixel_delta_u =
            viewport_u / self.image_width as Real;

        let pixel_delta_v =
            viewport_v / image_height as Real;

        let viewport_upper_left = center
            - focal_length * Vec3::Z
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
        rng: &mut impl Rng,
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
            let direction = match self.mode {
                Mode::Normals => {
                    return 0.5 * (hit.normal + Vec3::ONE);
                }

                Mode::Hemisphere => {
                    random_on_hemisphere(hit.normal, rng)
                }
                Mode::Lambertian => {
                    let scatter_direction =
                        hit.normal + random_unit_vector(rng);

                    // Prevent degenerate scattering directions
                    if scatter_direction.length_squared() < 1e-16 {
                        hit.normal
                    } else {
                        scatter_direction
                    }
                }
            };

            // Generate scattered ray
            let scattered = Ray::new(hit.p, direction);

            // Recursively evaluate reflected radiance
            return 0.5 * self.ray_color(
                &scattered,
                world,
                depth - 1,
                rng,
            );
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