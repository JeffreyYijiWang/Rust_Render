use rand::{RngExt, SeedableRng, rngs::StdRng};
use render::{
    bvh::{self, Bounds, Object},
    hittable::{Hittable, Interval},
    materials::Dielectric,
    math::Vec3,
    parser::load_scene,
    ray::Ray,
    renderer::{CANCEL, Engine},
    settings::{Accel, Backend},
    sphere::Sphere,
};
use std::sync::{Arc, atomic::Ordering};
#[test]
fn intersections() {
    let ball = Sphere::new(Vec3::ZERO, 1., Arc::new(Dielectric::new(1.5)));
    let range = Interval { min: 0., max: 9. };
    let mut rng = StdRng::seed_from_u64(8);
    for (origin, direction, t, front) in [
        (Vec3::ZERO, Vec3::X, 1., false),
        (Vec3::Z * 3., -Vec3::Z, 2., true),
        (Vec3::Z * 3. + Vec3::X, -Vec3::Z, 3., false),
    ] {
        let ray = Ray::new(origin, direction, 0.);
        let hit = ball.hit(&ray, range, &mut rng).unwrap();
        assert_eq!(hit.t, t);
        assert_eq!(hit.front_face, front);
        assert_eq!(hit.p, ray.at(t));
        assert!(hit.normal.dot(direction) <= 0.);
    }
    assert!(
        ball.hit(&Ray::new(Vec3::Z * 3., Vec3::Z, 0.), range, &mut rng)
            .is_none()
    );
    assert!(!range.surrounds(0.) && !range.surrounds(9.));
}
#[test]
fn slabs_and_random_bvh() {
    let b = Bounds {
        min: -Vec3::ONE,
        max: Vec3::ONE,
    };
    let r = Interval {
        min: 0.001,
        max: 1000.,
    };
    assert_eq!(
        b.entry(&Ray::new(Vec3::new(1., 0., 3.), Vec3::NEG_Z, 0.), r),
        Some(2.)
    );
    assert!(
        b.entry(&Ray::new(Vec3::new(2., 0., 3.), Vec3::NEG_Z, 0.), r)
            .is_none()
    );
    let make = |mode| {
        let mat = Arc::new(Dielectric::new(1.5));
        let objects = (0..96)
            .map(|i| {
                Box::new(Sphere::new(
                    Vec3::new((i % 8) as f64, (i / 8) as f64, 0.),
                    0.48,
                    mat.clone(),
                )) as Object
            })
            .collect();
        bvh::configured(objects, mode, 2)
    };
    let worlds = [make(Accel::None), make(Accel::Median), make(Accel::Sah)];
    let mut rng = StdRng::seed_from_u64(92);
    for _ in 0..2000 {
        let ray = Ray::new(
            Vec3::new(4., 5., 10.),
            Vec3::new(
                rng.random_range(-6.0..6.0),
                rng.random_range(-8.0..8.0),
                -10.,
            ),
            0.,
        );
        let t = worlds[0].hit(&ray, r, &mut rng).map(|h| h.t);
        for obj in &worlds[1..] {
            assert_eq!(obj.hit(&ray, r, &mut rng).map(|h| h.t), t);
            assert_eq!(obj.occluded(&ray, r, &mut rng), t.is_some());
        }
    }
}
#[test]
fn odd_tiles_are_reproducible_and_cancellable() {
    let mut s = load_scene("scenes/cornell_glass_preview.json").unwrap();
    s.camera.image_width = 19;
    s.camera.height = Some(13);
    s.camera.samples_per_pixel = 5;
    s.camera.max_depth = 6;
    s.settings.backend = Backend::Sequential;
    let reference = Engine::new(&s).unwrap().render(&s, |_| Ok(())).unwrap();
    assert!(reference.pixels.iter().any(|c| c.max_element() > 0.));
    for mode in [
        Backend::Sequential,
        Backend::Rayon,
        Backend::Crossbeam,
        Backend::Hybrid,
    ] {
        for n in [1, 2] {
            s.settings.backend = mode;
            s.settings.threads = n;
            s.settings.tile_size = if n == 1 { 8 } else { 16 };
            s.settings.progressive = true;
            s.settings.batch_size = 2;
            let mut counts = vec![];
            let image = Engine::new(&s)
                .unwrap()
                .render(&s, |i| {
                    counts.push(i.samples);
                    Ok(())
                })
                .unwrap();
            assert_eq!(counts, [2, 4, 5]);
            assert_eq!(image.pixels, reference.pixels);
        }
    }
    let err = Engine::new(&s).unwrap().render(&s, |_| {
        CANCEL.store(true, Ordering::Relaxed);
        Ok(())
    });
    CANCEL.store(false, Ordering::Relaxed);
    assert!(err.is_err());
}
#[test]
fn output_bounds() {
    assert_eq!(
        render::output::rgb(Vec3::new(f64::INFINITY, f64::NAN, -1.), 1, false),
        [0, 0, 0]
    );
    assert_eq!(
        render::output::rgb(Vec3::new(0.5, 2., 0.), 2, false),
        [127, 255, 0]
    );
}
#[test]
fn cosine_integral() {
    let mut rng = StdRng::seed_from_u64(11);
    let law = render::pdf::Density::Cosine(Vec3::Z);
    let sum: f64 = (0..25000)
        .map(|_| {
            let d = law.generate(&mut rng);
            d.z.powi(3) / law.value(d)
        })
        .sum();
    assert!((sum / 25000. - std::f64::consts::FRAC_PI_2).abs() < 0.02);
}
