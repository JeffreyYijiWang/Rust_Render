mod camera;
mod color;
mod hittable;
mod materials;
mod math;
mod parser;
mod ray;
mod sampling;
mod sphere;


use crate::parser::load_scene;

use std::env;
use std::error::Error;
use std::time::Instant;


fn main() -> Result<(), Box<dyn Error>> {
    // Parse command-line arguments
    let mut args = env::args().skip(1);

    // Scene file
    let scene_path = args.next().ok_or(
        "Usage: cargo run --release -- <scene.json> [output.ppm]"
    )?;

    // Optional output file
    let output_path = args.next()
        .unwrap_or_else(|| String::from("image.ppm"));

    // Load scene
    println!("Loading scene: {scene_path}");

    let scene = load_scene(&scene_path)?;

    // Start timer
    let start = Instant::now();

    // Render
    scene.camera.render(&scene.world, &output_path)?;

    // Print render statistics
    let elapsed = start.elapsed();

    println!("Output: {output_path}");
    println!("Render time: {:.3} seconds", elapsed.as_secs_f64());

    Ok(())
}