use glam::DVec3 as V;
use rand::{RngExt, SeedableRng, rngs::StdRng};
use render::{
    hittable::Interval,
    parser::load_scene,
    ray::Ray,
    renderer::Engine,
    settings::Integrator,
    sms::solver::{Shape, Walk},
};
use std::f64::consts::PI;

#[test]
fn clipped_mirror_and_second_blocker() {
    let mut scene = load_scene("scenes/sms/mirror.json").unwrap();
    let sms = scene.sms.as_mut().unwrap();
    sms.chain[0].shape = Shape::Plane {
        q: V::ZERO,
        u: 0.75 * V::X,
        v: V::Y,
    };
    let w = Walk {
        sms,
        x: V::Z,
        y: 2. * V::X + V::Z,
        offset: V::ZERO,
    };
    assert!(
        w.solve([0.5 * V::X, V::ZERO], &mut Default::default())
            .is_none()
    );
    // A blocker near the light cuts the reflected segment only.
    let mut doc: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string("scenes/sms/blocked.json").unwrap()).unwrap();
    doc["objects"][3] = serde_json::json!({"type":"quad","q":[1.4,-2,1.2],"u":[3,0,0],"v":[0,4,0],"material":"gray"});
    let file = std::env::temp_dir().join(format!("transport-blocker-{}.json", std::process::id()));
    std::fs::write(&file, doc.to_string()).unwrap();
    let scene = load_scene(&file).unwrap();
    std::fs::remove_file(file).unwrap();
    for k in 0..32 {
        let mut stats = Default::default();
        let value = render::integrator::trace_keyed(
            &scene,
            Ray::new(V::Z * 3., V::NEG_Z, 0.5),
            &mut rng(),
            &mut stats,
            k,
        );
        assert_eq!(value, V::ZERO);
    }
}

#[test]
fn invalid_and_equal_optics() {
    let mut s = load_scene("scenes/optics/three_ray.json").unwrap();
    let parameters = |rgb: [f64; 3]| {
        serde_json::from_value::<render::optics::Optics>(serde_json::json!({
        "lens_radius":0.4,"chromatic_aberration":{"mode":"three_ray","ior_rgb":rgb,"film_distance":0.05}
    })).unwrap()
    };
    let (_, ratio, _) = s.camera.optics.parameters(7., 0., 1.5).unwrap();
    assert!(ratio.x > ratio.y && ratio.y > ratio.z);
    s.camera.optics = parameters([1.51; 3]);
    let frame = s.camera.initialize();
    let ray = frame.get_ray(2, 3, 1, &mut rng());
    let value = frame.expose(ray, &mut rng(), |r, _| r.direction);
    assert_eq!(value, ray.direction);
    s.camera.optics = parameters([1.1, 1.5, 1.6]);
    assert!(s.camera.validate().is_err());
    s.camera.optics = serde_json::from_value(
        serde_json::json!({"distortion":{"model":"reference","kc1":-1.,"kc2":0.}}),
    )
    .unwrap();
    assert!(s.camera.validate().is_err());
}

#[test]
fn scaled_regions_and_zero_extinction() {
    let mut doc: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string("scenes/optics/backlit_wax.json").unwrap())
            .unwrap();
    let mut values = Vec::new();
    for scale in [1., 3.] {
        doc["objects"] =
            serde_json::json!([{"type":"sphere","center":[0,0,0],"radius":scale,"material":"wax"}]);
        doc["materials"]["wax"]["distance_scale"] = scale.into();
        doc["materials"]["wax"]["sigma_s"] = serde_json::json!([2.5, 0, 0]);
        doc["materials"]["wax"]["sigma_a"] = serde_json::json!([0.07, 0, 1]);
        let file =
            std::env::temp_dir().join(format!("transport-scale-{}.json", std::process::id()));
        std::fs::write(&file, doc.to_string()).unwrap();
        let scene = load_scene(&file).unwrap();
        std::fs::remove_file(file).unwrap();
        let mut r = rng();
        let h = scene
            .hit(
                &Ray::new(V::Z * scale * 3., V::NEG_Z, 0.5),
                Interval { min: 0., max: 100. },
                &mut r,
            )
            .unwrap();
        let wax = h.mat.wax().unwrap();
        let mut sum = V::ZERO;
        for _ in 0..2048 {
            if let Some((_, w)) = wax.exit(&scene, &h, 0.5, &mut r) {
                sum += w
            }
        }
        assert!(sum.x > 0. && sum.y == 0. && sum.z == 0.);
        values.push(sum.x)
    }
    assert!((values[0] / values[1] - 1.).abs() < 1e-6)
}
fn rng() -> StdRng {
    StdRng::seed_from_u64(42)
}
#[test]
fn white_mis() {
    let mut s = load_scene("scenes/optics/white.json").unwrap();
    s.camera.image_width = 6;
    s.camera.samples_per_pixel = 1500;
    s.settings.threads = 2;
    let e = Engine::new(&s).unwrap();
    for m in [Integrator::Mis, Integrator::Nee, Integrator::Bsdf] {
        s.settings.integrator = m;
        let im = e.render(&s, |_| Ok(())).unwrap();
        let mean =
            (0..im.pixels.len()).map(|i| im.average(i).x).sum::<f64>() / im.pixels.len() as f64;
        println!("{m:?} white {mean}");
        assert!((mean - 0.6).abs() < 0.02)
    }
}
#[test]
fn maps() {
    use render::environment::{Config, Environment};
    let mut r = rng();
    for name in [
        "black.hdr",
        "white.hdr",
        "studio.exr",
        "seam.hdr",
        "compass.hdr",
    ] {
        let cfg: Config = serde_json::from_value(
            serde_json::json!({"type":"latlong","path":name,"rotation_y_degrees":90}),
        )
        .unwrap();
        let e = Environment::load(cfg, std::path::Path::new("scenes/optics/maps")).unwrap();
        let mut mass = 0.;
        let mut patch = 0.;
        let mut hits = 0;
        for j in 0..32 {
            let y = ((PI * j as f64 / 32.).cos() + (PI * (j + 1) as f64 / 32.).cos()) * 0.5;
            let area =
                (PI / 32.) * ((PI * j as f64 / 32.).cos() - (PI * (j + 1) as f64 / 32.).cos());
            for i in 0..64 {
                let phi = PI * ((i as f64 + 0.5) / 32. + 0.5);
                let s = (1. - y * y).sqrt();
                let d = V::new(s * phi.cos(), y, s * phi.sin());
                mass += e.pdf(d) * area;
                if e.pdf(d) > 1. {
                    patch += e.pdf(d) * area
                }
            }
        }
        assert!((mass - 1.).abs() < 1e-10);
        for _ in 0..10000 {
            let (d, p) = e.sample(&mut r);
            assert!(p > 0. && p == e.pdf(d) && e.eval(d).is_finite());
            if p > 1. {
                hits += 1
            }
        }
        assert!((hits as f64 / 10000. - patch).abs() < 0.02);
        assert!(
            e.eval(V::Z + 1e-10 * V::X)
                .abs_diff_eq(e.eval(V::Z - 1e-10 * V::X), 1e-6)
        );
        if name == "compass.hdr" {
            assert!(e.eval(V::Z - V::X).abs_diff_eq(V::X, 1e-6))
        }
        if name == "black.hdr" {
            assert_eq!(e.eval(V::Y), V::ZERO)
        }
    }
}
#[test]
fn optics() {
    let mut r = rng();
    for name in ["identity", "barrel", "pincushion"] {
        let s = load_scene(format!("scenes/optics/{name}.json")).unwrap();
        let hi = s.camera.optics.parameters(7., 0., 1.5).unwrap().0;
        let d = s.camera.optics.distortion.unwrap();
        for i in 0..=100 {
            let x = 1.5_f64.hypot(1.) * i as f64 / 100.;
            assert!((d.map(d.inverse(x, hi)) - x).abs() < 1e-10)
        }
    }
    let mut s = load_scene("scenes/optics/stochastic.json").unwrap();
    let frame = s.camera.initialize();
    let mut sum = V::ZERO;
    let mut disk = 0.;
    for i in 0..12000 {
        let ray = frame.get_ray(120, 80, i, &mut r);
        disk += ray.origin.distance_squared(s.camera.lookfrom);
        sum += frame.expose(ray, &mut r, |_, _| V::ONE)
    }
    assert!((disk / 12000. - 0.08).abs() < 0.002);
    assert!((sum / 12000.).abs_diff_eq(V::ONE, 0.04));
    s.camera.optics.chromatic_aberration = None;
    let frame = s.camera.initialize();
    let a = frame.get_ray(80, 80, 1, &mut rng());
    s.camera.optics.lens_radius = None;
    let b = s.camera.initialize().get_ray(80, 80, 1, &mut rng());
    assert!(a.at(1.).abs_diff_eq(b.at(1.), 1e-12));
}
#[test]
fn region() {
    let s = load_scene("scenes/optics/thickness.json").unwrap();
    let mut r = rng();
    let ray = Ray::new(V::new(-0.9, 0.52, 3.), V::NEG_Z, 0.4);
    let h = s.hit(&ray, Interval { min: 0., max: 9. }, &mut r).unwrap();
    let wax = h.mat.wax().unwrap();
    let mut n = 0;
    for _ in 0..500 {
        if let Some((q, w)) = wax.exit(&s, &h, ray.time, &mut r) {
            assert_eq!(q.object, h.object);
            assert!(w.is_finite());
            n += 1
        }
    }
    assert!(n > 0 && n < 500);
}
#[test]
fn analytic_mirror() {
    let mut s = load_scene("scenes/sms/mirror.json").unwrap();
    let sms = s.sms.as_mut().unwrap();
    let mut r = rng();
    let mut stats = Default::default();
    for scale in [1e-3, 1., 1e3] {
        let o = V::new(2., 3., -1.);
        sms.scale = scale;
        sms.chain[0].shape = Shape::Plane {
            q: o - V::splat(scale) * V::new(1., 1., 0.),
            u: V::X * 4. * scale,
            v: V::Y * 2. * scale,
        };
        for method in ["half_vector", "angle_difference"] {
            sms.cfg.constraint = method.into();
            let walk = Walk {
                sms,
                x: o + scale * V::Z,
                y: o + scale * V::new(2., 0., 1.),
                offset: V::ZERO,
            };
            let mut success = 0;
            for _ in 0..32 {
                let seed = sms.chain[0].shape.at(r.random(), r.random());
                if let Some(root) = walk.solve([seed, V::ZERO], &mut stats) {
                    assert!(root.p[0].abs_diff_eq(o + scale * V::X, 1e-6 * scale));
                    assert!((root.g * scale * scale - 1. / (8. * 2_f64.sqrt())).abs() < 1e-6);
                    success += 1
                }
            }
            assert!(success > 10)
        }
    }
}
#[test]
fn scheduling_and_visibility() {
    for name in ["mirror", "blocked", "sphere", "interface", "slab", "glass"] {
        let mut s = load_scene(format!("scenes/sms/{name}.json")).unwrap();
        s.camera.image_width = 12;
        s.camera.samples_per_pixel = 2;
        let mut images = vec![];
        for n in [1, 2] {
            s.settings.threads = n;
            let im = Engine::new(&s).unwrap().render(&s, |_| Ok(())).unwrap();
            assert_eq!(
                im.pixels.iter().all(|v| *v == V::ZERO),
                name == "blocked",
                "{name}"
            );
            images.push(im.pixels)
        }
        assert_eq!(images[0], images[1])
    }
}
