use std::io;
mod camera;
mod color;
pub mod hittable;
mod math;
mod ray;
mod sphere;

use camera::{Camera, Mode};
use hittable::World;
use math::Point3;
use sphere::Sphere;


fn main() -> io::Result<()> {
     let arg = std::env::args().nth(1);
    let mode = match arg.as_deref() {
        Some("normals") => Mode::Normals,
        Some("hemisphere") => Mode::Hemisphere,
        Some("lambertian") | None => Mode::Lambertian,
        _ => return Err(io::Error::new(io::ErrorKind::InvalidInput,
            "Choose normals, hemisphere or lambertian")),
    };

    let mut world = World::default();
    world.add(Sphere::new(Point3::new(0.0, 0.0, -1.0), 0.5));
    world.add(Sphere::new(Point3::new(0.0, -100.5, -1.0), 100.0));

    let camera = Camera {
        aspect_ratio: 16.0 / 9.0,
        image_width: 400,
        samples_per_pixel: 100,
        max_depth: 50,
        mode,
    };
    let path = format!("{}.ppm", arg.as_deref().unwrap_or("lambertian"));
    camera.render(&world, &path)
}