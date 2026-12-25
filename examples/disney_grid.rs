//! Render independent material swatches using the ordinary CPU path tracer.
use glam::DVec3 as V;
use image::{Rgb, Rgb32FImage, RgbImage};
use render::{
    brdf::{Advanced, Model},
    parser::load_scene,
    renderer::{Engine, Result},
    sphere::Sphere,
};
use std::{
    f64::consts::{PI, TAU},
    sync::Arc,
};

fn lighting() -> Result<()> {
    // Preserve the original studio lights, then add a sky, ground and small key.
    let folder = std::path::Path::new("scenes/optics/maps");
    let studio = image::open(folder.join("studio.exr"))?.into_rgb32f();
    let sun = V::new(-0.38, 0.56, 0.74).normalize();
    let map = Rgb32FImage::from_fn(512, 256, |x, y| {
        let phi = TAU * (x as f64 + 0.5) / 512.;
        let theta = PI * (y as f64 + 0.5) / 256.;
        let d = V::new(
            theta.sin() * phi.cos(),
            theta.cos(),
            theta.sin() * phi.sin(),
        );
        let skyline =
            0.025 * (7. * phi).sin() + 0.013 * (17. * phi).cos() + 0.008 * (39. * phi).sin();
        let ambient = if d.y > skyline {
            V::new(1.12, 1.15, 1.2).lerp(V::new(0.45, 0.6, 0.88), d.y.max(0.).sqrt())
        } else {
            let ground = 0.11
                + 0.19 * d.y.abs()
                + 0.038 * (36. * d.x).sin() * (47. * d.z).cos()
                + 0.028 * (82. * d.y).sin();
            V::new(1., 0.94, 0.87) * ground
        };
        let softbox = V::from(studio.get_pixel((x / 8 + 48) % 64, y / 8).0.map(f64::from));
        let delta = (d - sun).length_squared();
        let key = 130. * (-delta / 0.004).exp() + 2. * (-delta / 0.16).exp();
        let light = ambient + 0.095 * softbox + V::splat(key);
        Rgb(light.to_array().map(|c| c as f32))
    });
    map.save(folder.join("disney_studio.exr"))?;
    Ok(())
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    let size = args.get(3).map_or(Ok(800), |x| x.parse::<usize>())?;
    if !matches!(size, 800 | 1600) {
        return Err("Grid size must be 800 or 1600".into());
    }
    let scale = size / 800;
    let suffix = if size == 800 { "" } else { "_1600" };
    if !std::path::Path::new("scenes/optics/maps/disney_studio.exr").is_file() {
        lighting()?;
    }
    let path = args
        .get(4)
        .cloned()
        .unwrap_or_else(|| format!("scenes/brdf/disney_grid{suffix}.json"));
    let doc: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
    let mut scene = load_scene(&path)?;
    let spp = args.get(1).map_or(Ok(1024), |x| x.parse::<usize>())?;
    if spp == 0 {
        return Err("Sample count must be positive".into());
    }
    let side = 58 * scale;
    let c = &mut scene.camera;
    c.lookfrom = V::Z * 40.;
    c.lookat = V::ZERO;
    c.focus_dist = 40.;
    c.vfov = 2. * (1.06_f64 / 40.).atan().to_degrees();
    c.aspect_ratio = 1.;
    c.height = Some(side);
    c.image_width = side;
    c.samples_per_pixel = spp;
    c.validate()?;
    let available = std::thread::available_parallelism()?.get();
    scene.settings.threads = args.get(2).map_or(Ok(available), |x| x.parse::<usize>())?;
    if !(1..=available).contains(&scene.settings.threads) {
        return Err("Invalid CPU worker count".into());
    }
    scene.settings.tile_size = 6;
    scene.settings.batch_size = spp;
    let engine = Engine::new(&scene)?;
    let start = std::time::Instant::now();
    let mut atlas = RgbImage::from_pixel(size as u32, size as u32, Rgb([151; 3]));
    let objects = doc["objects"].as_array().ok_or("Missing spheres")?;
    if objects.len() != 110 {
        return Err("Expected a 10 by 11 grid".into());
    }
    for (i, o) in objects.iter().enumerate() {
        let name = o["material"].as_str().ok_or("Missing material name")?;
        let material = Advanced::parse(
            Model::Disney,
            doc["materials"][name].clone(),
            &Default::default(),
        )?;
        scene.world = Arc::new(Sphere::new(V::ZERO, 1., Arc::new(material)));
        let frame = engine.render(&scene, |_| Ok(()))?;
        let half = side as f64 / 2.;
        for y in 0..side {
            for x in 0..side {
                // Camera misses are black. Composite the neutral chart paper at the silhouette.
                let dist = (x as f64 + 0.5 - half).hypot(y as f64 + 0.5 - half);
                let radius = half / (1.06 * (1. - 1. / 1600_f64).sqrt());
                let coverage = (radius + 0.5 - dist).clamp(0., 1.);
                let rgb = frame.average(y * side + x);
                let pixel = rgb.to_array().map(|v| {
                    let a = v / coverage.max(0.001);
                    let shoulder = if a < 0.68 {
                        a
                    } else {
                        0.68 + 0.32 * (1. - (-(a - 0.68) / 0.32).exp())
                    };
                    (255. * shoulder.max(0.).sqrt() * coverage + 151. * (1. - coverage)).round()
                        as u8
                });
                atlas.put_pixel(
                    (146 * scale + side * (i % 11) + x) as u32,
                    ((56 + 74 * (i / 11)) * scale + y) as u32,
                    Rgb(pixel),
                );
            }
        }
        if i % 11 == 10 {
            println!("Row {}/10", i / 11 + 1)
        }
    }
    println!(
        "Rayon {} workers, {spp} spp, {:.5} seconds",
        scene.settings.threads,
        start.elapsed().as_secs_f64()
    );
    std::fs::create_dir_all("target")?;
    atlas.save(
        args.get(5)
            .cloned()
            .unwrap_or_else(|| format!("target/disney-swatches{suffix}.png")),
    )?;
    Ok(())
}
