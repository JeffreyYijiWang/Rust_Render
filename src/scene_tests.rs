use crate::{
    bvh,
    geometry::{Instance, Medium, Quad},
    hittable::{Hittable, Interval},
    materials::{Dielectric, Isotropic, Material},
    math::Vec3,
    parser::load_scene,
    ray::Ray,
    sphere::Sphere,
    texture::Texture,
};
use rand::{SeedableRng, rngs::StdRng};
use std::sync::Arc;

const RANGE: Interval = Interval {
    min: 0.001,
    max: 1000.,
};

#[test]
fn book_scenes_load() {
    for name in [
        "bouncing_spheres",
        "checkered_spheres",
        "earth",
        "perlin_spheres",
        "quads",
        "simple_light",
        "cornell_box",
        "cornell_smoke",
        "final_scene",
        "final_scene_preview",
    ] {
        let scene = load_scene(format!("scenes/{name}.json")).unwrap();
        let b = scene.world.bounds();
        assert!(
            b.min.is_finite() && b.max.is_finite() && b.min.cmple(b.max).all(),
            "{name}"
        );
    }
}

#[test]
fn moving_sphere_remains_in_bvh_and_scatter_keeps_time() {
    let mut rng = StdRng::seed_from_u64(9);
    let glass: Arc<dyn Material> = Arc::new(Dielectric::new(1.5));
    let mut moving = Sphere::new(Vec3::new(0., 0., -3.), 1., glass.clone());
    moving.end.x = 6.;
    let far = Sphere::new(Vec3::new(6., 0., -8.), 1., glass);
    let world = bvh::build(vec![Box::new(far), Box::new(moving)]);
    for time in [0., 0.5, 1.] {
        let ray = Ray::new(Vec3::X * 6. * time, Vec3::NEG_Z, time);
        let hit = world.hit(&ray, RANGE, &mut rng).unwrap();
        assert_eq!(hit.t, 2.);
        assert_eq!(
            hit.mat
                .scatter(&ray, &hit, &mut rng, &Default::default())
                .unwrap()
                .scattered
                .time,
            time
        );
    }
}

#[test]
fn rotated_quad_reports_world_hit_and_local_uv() {
    let mut rng = StdRng::seed_from_u64(5);
    let face = Quad::new(Vec3::ZERO, Vec3::X, Vec3::Y, Arc::new(Dielectric::new(1.5))).unwrap();
    let object = Instance::new(Box::new(face), 90., Vec3::X);
    let ray = Ray::new(Vec3::new(2., 0.25, -0.75), Vec3::NEG_X, 0.);
    let hit = object.hit(&ray, RANGE, &mut rng).unwrap();
    assert!((hit.t - 1.).abs() < 1e-10);
    assert!(hit.normal.abs_diff_eq(Vec3::X, 1e-10));
    assert!((hit.uv.0 - 0.75).abs() < 1e-10 && (hit.uv.1 - 0.25).abs() < 1e-10);
}

#[test]
fn medium_samples_inside_boundary_from_inside_camera() {
    let mut rng = StdRng::seed_from_u64(5);
    let medium = Medium {
        boundary: Box::new(Sphere::new(Vec3::ZERO, 2., Arc::new(Dielectric::new(1.5)))),
        density: 100.,
        phase: Isotropic(Arc::new(Texture::Solid(Vec3::ONE))),
    };
    let ray = Ray::new(Vec3::ZERO, Vec3::Z * 3., 0.7);
    let hit = medium.hit(&ray, RANGE, &mut rng).unwrap();
    assert!(hit.t > RANGE.min && hit.p.length() < 2.);
    assert_eq!(
        hit.mat
            .scatter(&ray, &hit, &mut rng, &Default::default())
            .unwrap()
            .scattered
            .time,
        ray.time
    );
}

#[test]
fn stratification_covers_exact_sample_count() {
    for count in [1, 2, 10, 64, 250, 1000] {
        let cells = crate::sampling::strata(count);
        assert_eq!(cells.len(), count);
        for (center, size) in cells {
            assert!((size.x * size.y * count as f64 - 1.).abs() < 1e-12);
            assert!((center.abs() + size * 0.5).max_element() <= 0.5 + 1e-12);
        }
    }
}

#[test]
fn importance_names_and_directional_emission() {
    let scene = load_scene("scenes/cornell_glass_final.json").unwrap();
    assert_eq!(scene.camera.sampler.targets.len(), 2);
    let mut rng = StdRng::seed_from_u64(3);
    for (y, d, expected) in [(500., Vec3::Y, 15.), (554.5, Vec3::NEG_Y, 0.)] {
        let ray = Ray::new(Vec3::new(278., y, 278.), d, 0.);
        let h = scene.world.hit(&ray, RANGE, &mut rng).unwrap();
        assert_eq!(h.mat.emitted(&h), Vec3::splat(expected));
    }
}

#[test]
fn unknown_target_returns_clear_error() {
    let json = include_str!("../scenes/cornell_glass_final.json")
        .replace("[\"light\", \"glass\"]", "[\"missing\"]");
    let error = crate::parser::parse_scene(&json, std::path::Path::new("."))
        .err()
        .unwrap();
    assert!(error.to_string().contains("missing"));
}
