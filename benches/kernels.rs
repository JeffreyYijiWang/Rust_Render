//! Dependency-free, fixed-seed CPU kernel timings. Use cargo bench --bench kernels.
use rand::{SeedableRng, rngs::StdRng};
use render::{
    bvh::{Bounds, flatten},
    hittable::{Hittable, Interval},
    materials::{Lambertian, Material},
    math::Vec3,
    parser::load_scene,
    ray::Ray,
    renderer::Engine,
    sampling::random_unit_vector,
    settings::Accel,
    sphere::Sphere,
    texture::Texture,
};
use std::{hint::black_box, sync::Arc, time::Instant};
fn measure<T>(name: &str, n: u32, mut op: impl FnMut() -> T) {
    let start = Instant::now();
    for _ in 0..n {
        black_box(op());
    }
    println!(
        "{name},{n},{:.2}",
        start.elapsed().as_secs_f64() * 1e9 / n as f64
    );
}
fn main() {
    let n = if std::env::args().any(|x| x == "--bench") {
        100_000
    } else {
        100
    };
    let mut rng = StdRng::seed_from_u64(42);
    let tex = Arc::new(Texture::Solid(Vec3::splat(0.7)));
    let mat = Arc::new(Lambertian::new(tex.clone()));
    let sphere = Sphere::new(Vec3::ZERO, 1., mat.clone());
    let ray = Ray::new(Vec3::Z * 2., Vec3::NEG_Z, 0.);
    let range = Interval {
        min: 0.001,
        max: 100.,
    };
    let hit = sphere.hit(&ray, range, &mut rng).unwrap();
    let bounds = sphere.bounds();
    println!("kernel,iterations,ns_per_op");
    measure("sphere", n, || sphere.hit(black_box(&ray), range, &mut rng));
    measure("bounds", n, || bounds.entry(black_box(&ray), range));
    measure("random", n, || random_unit_vector(&mut rng));
    measure("texture", n, || black_box(&tex).value(&hit));
    let sampler = Default::default();
    measure("scatter", n, || mat.scatter(&ray, &hit, &mut rng, &sampler));
    let boxes: Vec<_> = (0..512)
        .map(|i| Bounds {
            min: Vec3::splat(i as f64),
            max: Vec3::splat(i as f64 + 1.),
        })
        .collect();
    for mode in [Accel::Median, Accel::Sah] {
        measure(&format!("{mode:?}"), 1 + n / 1000, || {
            flatten(&boxes, mode, 4)
        });
    }
    let mut scene = load_scene("scenes/final_preview.json").unwrap();
    measure("traversal", n, || {
        scene.world.hit(black_box(&ray), range, &mut rng)
    });
    scene.camera.image_width = 32;
    scene.camera.samples_per_pixel = 1;
    scene.settings.threads = 2;
    let engine = Engine::new(&scene).unwrap();
    measure("frame", 1 + n / 10000, || {
        engine.render(&scene, |_| Ok(())).unwrap()
    });
}
