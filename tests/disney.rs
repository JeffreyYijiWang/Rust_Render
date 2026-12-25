#[path = "../examples/audit/oracle.rs"]
mod oracle;
use glam::DVec3 as V;
use oracle::*;
use render::brdf::{microfacet::Ndf, *};
fn cases() -> [(&'static str, Params, V, V, [f64; 3]); 8] {
    let p = Params {
        base_color: [0.6, 0.3, 0.1],
        ..Default::default()
    };
    let off = Some(Spec::Amount(0.));
    let mix = Params {
        roughness: 0.4,
        metallic: 0.25,
        specular: Some(Spec::Amount(0.7)),
        specular_tint: 0.8,
        subsurface: 0.3,
        anisotropic: 0.75,
        sheen: 0.6,
        sheen_tint: 0.9,
        clearcoat: 0.5,
        clearcoat_gloss: 0.4,
        ..p
    };
    let a = V::new(5., 0., 1.);
    [
        (
            "normal",
            p,
            V::Z,
            V::Z,
            [0.24191551349968, 0.14642254764454, 0.082760570407786],
        ),
        (
            "coat",
            Params {
                base_color: [0.; 3],
                specular: off,
                clearcoat: 1.,
                clearcoat_gloss: 0.,
                ..p
            },
            V::Z,
            V::Z,
            [0.017107228104228; 3],
        ),
        (
            "ss",
            Params {
                specular: off,
                subsurface: 1.,
                ..p
            },
            V::Z,
            V::Z,
            [0.11936620731892, 0.059683103659461, 0.019894367886487],
        ),
        (
            "smith",
            Params {
                roughness: 0.35,
                metallic: 1.,
                ..p
            },
            V::new(3., 0., 1.),
            V::new(-3., 0., 1.),
            [32.807900598327, 20.120167101898, 11.661678104278],
        ),
        (
            "mixed",
            mix,
            V::new(3., 1., 1.),
            V::new(-2., 1., 1.),
            [0.18297866459671, 0.093073866553139, 0.033137334524093],
        ),
        (
            "rotated",
            mix,
            V::new(1., -3., 1.),
            V::new(1., 2., 1.),
            [0.27591759221718, 0.14705249253495, 0.061142426080124],
        ),
        (
            "sheen",
            Params {
                roughness: 0.9,
                sheen: 1.,
                sheen_tint: 1.,
                ..p
            },
            a,
            V::new(-5., 0., 1.),
            [0.85500145046047, 0.51293198150209, 0.28488566886317],
        ),
        (
            "retro",
            Params {
                roughness: 1.,
                specular: off,
                ..p
            },
            a,
            a,
            [0.43176488718183, 0.21588244359092, 0.071960814530306],
        ),
    ]
}
fn matches(a: V, b: V) -> bool {
    a.is_finite() && (a - b).abs().cmple(V::splat(1e-10) + b.abs() * 1e-9).all()
}
#[test]
fn frozen() {
    let mut failed = vec![];
    for (id, p, l, v, rgb) in cases() {
        let b = V::from(rgb);
        assert!(matches(reference(p, v, l)[0], b), "oracle {id}");
        let f = Surface::new(Model::Disney, p, V::Z, true)
            .evaluate(v, l)
            .value();
        println!("{id} {f} err={}", (f - b).abs().max_element());
        if !matches(f, b) {
            failed.push(id)
        }
    }
    assert!(failed.is_empty(), "{failed:?}")
}
#[test]
fn mutations() {
    for change in ["legacy", "nl", "swap", "coat"] {
        let failures: Vec<_> = cases()
            .into_iter()
            .filter(|&(_, p, l, v, b)| !matches(mutant(p, v, l, change)[0], b.into()))
            .map(|c| c.0)
            .collect();
        println!("{change} {failures:?}");
        assert!(!failures.is_empty());
    }
}
#[test]
fn gtr1_limit() {
    let mut n = Ndf::coat(0.);
    n.x = 1.;
    n.y = 1.;
    assert!((n.d(V::Z) - 1. / std::f64::consts::PI).abs() < 1e-14);
    assert!(n.sample(V::Z, 0.25, 0.3).is_finite());
}
#[test]
fn aliases() {
    let m=Advanced::parse(Model::Disney,serde_json::json!({"baseColor":[0.2,0.4,0.1],"specularTint":0.1,"sheenTint":0.3,"clearcoatGloss":0.9}),&Default::default()).unwrap();
    assert_eq!(m.params.base_color, [0.2, 0.4, 0.1]);
}

use rand::{RngExt, SeedableRng, rngs::StdRng};
use render::{hittable::HitRecord, materials::Material, ray::Ray, texture::Texture};
use std::f64::consts::{PI, TAU};
#[test]
fn random_pairs() {
    let mut g = StdRng::seed_from_u64(20140812);
    let mut max = [0f64; 5];
    let mut worst = String::new();
    for _ in 0..10000 {
        let [r, m, a, s, t, d, e, f, c, k] = g.random::<[f64; 10]>();
        let p = Params {
            base_color: g.random(),
            roughness: r,
            metallic: m,
            anisotropic: a,
            specular: Some(Spec::Amount(s)),
            specular_tint: t,
            subsurface: d,
            sheen: e,
            sheen_tint: f,
            clearcoat: c,
            clearcoat_gloss: k,
            ..Default::default()
        };
        let v = microfacet::polar(g.random(), TAU * g.random::<f64>());
        let l = microfacet::polar(g.random(), TAU * g.random::<f64>());
        let surf = Surface::new(Model::Disney, p, V::Z, true);
        let result = surf.evaluate(v, l);
        let sum = result.value();
        assert!(sum.min_element() >= 0. && matches(sum, surf.evaluate(l, v).value()));
        let rot = glam::DMat3::from_rotation_z(0.73);
        let mut rotated = surf;
        rotated.frame = rot;
        assert!(matches(sum, rotated.evaluate(rot * v, rot * l).value()));
        let iso = Surface::new(
            Model::Disney,
            Params {
                anisotropic: 0.,
                ..p
            },
            V::Z,
            true,
        );
        assert!(matches(
            iso.evaluate(v, l).value(),
            iso.evaluate(rot * v, rot * l).value()
        ));
        let oracle = reference(p, v, l);
        for (i, val) in [
            sum,
            result.diffuse + result.subsurface,
            result.sheen,
            result.specular,
            result.coat,
        ]
        .into_iter()
        .enumerate()
        {
            assert!(matches(val, oracle[i]), "{p:?} {v} {l} {val} {}", oracle[i]);
            let err = (val - oracle[i]).abs().max_element();
            if err > max[i] {
                if i == 0 {
                    worst = format!("{p:?} {v} {l}")
                }
                max[i] = err
            }
        }
    }
    println!("seed 20140812 max {max:?} worst {worst}")
}
#[test]
fn parameters_and_masks() {
    let p = cases()[4].1;
    let mut doc = serde_json::to_value(p).unwrap();
    let eval = |d: serde_json::Value| {
        let m = Advanced::parse(Model::Disney, d, &Default::default()).unwrap();
        let h = HitRecord::new(&Ray::new(V::Z, -V::Z, 0.), 1., V::Z, &m);
        let s = m.surface(&h).unwrap();
        s.evaluate(cases()[4].2, cases()[4].3).value()
    };
    let original = eval(doc.clone());
    for k in [
        "roughness",
        "specular",
        "subsurface",
        "metallic",
        "anisotropic",
        "sheen",
        "specular_tint",
        "sheen_tint",
        "clearcoat",
        "clearcoat_gloss",
    ] {
        let mut v = doc.clone();
        v[k] = 0.into();
        assert!(!matches(eval(v), original), "{k}");
        let mut bad = doc.clone();
        bad[k] = 1.2.into();
        assert!(Advanced::parse(Model::Disney, bad, &Default::default()).is_err());
    }
    doc["roughnes"] = 1.into();
    assert!(Advanced::parse(Model::Disney, doc, &Default::default()).is_err());
    assert!(
        Params {
            roughness: f64::NAN,
            ..p
        }
        .validate(Model::Disney)
        .is_err()
    );
    let map = Texture::Image(
        image::RgbImage::from_fn(2, 1, |x, _| image::Rgb([if x == 0 { 0 } else { 128 }; 3])),
        false,
        true,
    );
    let m=Advanced::parse(Model::Disney,serde_json::json!({"base_color_map":{"texture":"mask","color_space":"srgb"},"roughness_map":"mask"}),&std::collections::HashMap::from([("mask".into(),std::sync::Arc::new(map))])).unwrap();
    let mut h = HitRecord::new(&Ray::new(V::Z, -V::Z, 0.), 1., V::Z, &m);
    h.uv = (0.5, 0.5);
    let a = m.surface(&h).unwrap();
    assert!((a.p.roughness - 64. / 255.).abs() < 1e-10);
    assert!((a.base().x - 0.10793025005694963).abs() < 1e-10);
    let mut metal = Surface::new(Model::Disney, Params { metallic: 1., ..p }, V::Z, true);
    let e = metal.evaluate(V::Z, V::Z);
    assert_eq!(e.sheen + e.diffuse + e.subsurface, V::ZERO);
    assert!(e.coat.x > 0.);
    for l in [V::ZERO, V::X, -V::Z, V::NAN] {
        assert_eq!(metal.evaluate(V::Z, l).value(), V::ZERO)
    }
    metal.ng = V::X;
    assert_eq!(metal.evaluate(V::Z, V::Z).value(), V::ZERO);
}
#[cfg(all(feature = "gpu", feature = "vulkan"))]
#[test]
#[ignore = "needs hardware"]
fn device() {
    use render::{parser::load_scene, settings::RtMode};
    let path = std::path::Path::new("target/disney-device.json");
    let mut errors = [0f64; 3];
    for (id, p, l, v, expected) in cases() {
        let l = l.normalize();
        let v = v.normalize();
        let mut mat = serde_json::to_value(p).unwrap();
        mat["type"] = "disney".into();
        let doc = serde_json::json!({"camera":{"image_width":1,"aspect_ratio":1,"samples_per_pixel":1,"max_depth":2,"vfov":1e-7,"lookfrom":v.to_array(),"lookat":[0,0,0],"vup":[0,1,0]},"renderer":{"integrator":"direct"},"materials":{"probe":mat},"lights":[{"type":"directional","direction":(-l).to_array(),"radiance":[1,1,1]}],"objects":[{"type":"quad","q":[-2,-2,0],"u":[4,0,0],"v":[0,4,0],"material":"probe"}]});
        std::fs::write(path, doc.to_string()).unwrap();
        let mut scene = load_scene(path).unwrap();
        let pack = render::packed::Packed::new(&scene).unwrap();
        assert_eq!(pack.mats[0][0][3], 8.);
        assert_eq!(pack.mats[1][0][1], p.clearcoat as f32);
        for (i, name) in ["wgpu", "query", "pipeline"].iter().enumerate() {
            scene.settings.rt_mode = if i == 2 {
                RtMode::Pipeline
            } else {
                RtMode::Query
            };
            let image = if i == 0 {
                render::gpu::run(&scene)
            } else {
                render::vulkan::run(&scene)
            }
            .unwrap();
            let f = image.average(0) / l.z;
            let diff = (f - V::from(expected)).abs();
            println!("{id} {name} {f} err {diff}");
            assert!(f.is_finite());
            errors[i] =
                errors[i].max((diff / (V::splat(2e-6) + V::from(expected) * 2e-4)).max_element());
        }
    }
    assert!(errors.iter().all(|x| *x <= 1.), "{errors:?}");
}

fn density(p: Params, v: V, l: V, jac: bool) -> f64 {
    let h = (v + l).normalize();
    let a = (1. - 0.9 * p.anisotropic).sqrt();
    let x = (p.roughness.powi(2) / a).max(0.001);
    let y = (p.roughness.powi(2) * a).max(0.001);
    let d = 1. / (PI * x * y * ((h.x / x).powi(2) + (h.y / y).powi(2) + h.z * h.z).powi(2));
    let visible = if p.sampling == Strategy::Vndf {
        2. * v.dot(h) / (v.z + ((x * v.x).powi(2) + (y * v.y).powi(2) + v.z * v.z).sqrt())
    } else {
        h.z
    };
    let b = (0.1 - 0.099 * p.clearcoat_gloss).powi(2);
    let coat = (b - 1.) * h.z / (PI * b.ln() * (1. + (b - 1.) * h.z * h.z));
    let (wd, ws, wc) = (
        1. - p.metallic,
        0.25 + 0.75 * p.metallic,
        0.25 * p.clearcoat,
    );
    (wd * l.z / PI + (ws * d * visible + wc * coat) / if jac { 4. * v.dot(h) } else { 1. })
        / (wd + ws + wc)
}
#[test]
fn pdf_and_jacobian() {
    let v = V::new(0.6, 0., 0.8);
    for mode in [Strategy::Ndf, Strategy::Vndf] {
        let p = Params {
            sampling: mode,
            specular: Some(Spec::Amount(0.)),
            ..cases()[4].1
        };
        let s = Surface::new(Model::Disney, p, V::Z, true);
        let mut g = StdRng::seed_from_u64(65);
        let mut killed = 0;
        for _ in 0..2048 {
            if let Some(draw) = s.sample(v, &mut g) {
                let l = draw.direction;
                let pdf = density(p, v, l, true);
                assert!((draw.pdf - pdf).abs() < 1e-8 * pdf && pdf > 0.);
                if (draw.pdf - density(p, v, l, false)).abs() > 1e-5 {
                    killed += 1
                }
            }
        }
        assert!(killed > 1000);
        println!("{mode:?} missing Jacobian detected on {killed} draws");
    }
}
#[test]
fn projected() {
    for n in [
        Ndf::ggx(0.25, 0., false),
        Ndf::ggx(0.0001, 0.95, false),
        Ndf::ggx(0.25, 0.9, false),
        Ndf::coat(0.),
        Ndf::coat(1.),
    ] {
        // Log-slope quadrature resolves both narrow peaks and long tails.
        for steps in [128, 512] {
            let mut sum = 0.;
            for i in 0..steps {
                let t = (-25. + 40. * (i as f64 + 0.5) / steps as f64).exp();
                for j in 0..steps {
                    let angle = TAU * (j as f64 + 0.5) / steps as f64;
                    let h = V::new(t * angle.cos(), t * angle.sin(), 1.).normalize();
                    sum += n.d(h) * t * t / (1. + t * t).powi(2);
                }
            }
            sum *= 40. * TAU / (steps * steps) as f64;
            println!("{n:?} {steps} {sum}");
            assert!((sum - 1.).abs() < 1e-5);
        }
    }
}
#[test]
#[ignore = "release quadrature and Monte Carlo"]
fn furnace() {
    use render::{
        integrator::{Stats, trace},
        parser::load_scene,
    };
    let v = V::new(0.6, 0., 0.8);
    let mut ok = true;
    for (id, params) in [
        ("plastic", cases()[0].1),
        (
            "metal",
            Params {
                anisotropic: 0.7,
                metallic: 1.,
                roughness: 0.62,
                ..cases()[0].1
            },
        ),
        (
            "coat",
            Params {
                clearcoat: 1.,
                clearcoat_gloss: 0.,
                ..cases()[0].1
            },
        ),
    ] {
        for strategy in [Strategy::Ndf, Strategy::Vndf] {
            let p = Params {
                sampling: strategy,
                ..params
            };
            let s = Surface::new(Model::Disney, p, V::Z, true);
            let mut mat = serde_json::to_value(p).unwrap();
            mat["type"] = "disney".into();
            let doc = serde_json::json!({"camera":{"image_width":1,"aspect_ratio":1,"samples_per_pixel":1,"max_depth":2},"background":[1,1,1],"renderer":{"integrator":"path"},"materials":{"probe":mat},"objects":[{"type":"quad","q":[-2,-2,0],"u":[4,0,0],"v":[0,4,0],"material":"probe"}]});
            let file = "target/furnace-probe.json";
            std::fs::write(file, doc.to_string()).unwrap();
            let scene = load_scene(file).unwrap();
            let integrate = |n: usize| {
                let mut integral = V::ZERO;
                let mut mass = [0.; 9];
                let area = TAU / (n * n) as f64;
                for i in 0..n {
                    let z = (i as f64 + 0.5) / n as f64;
                    for j in 0..n {
                        let phi = TAU * (j as f64 + 0.5) / n as f64;
                        let l = V::new(
                            phi.cos() * (1. - z * z).sqrt(),
                            phi.sin() * (1. - z * z).sqrt(),
                            z,
                        );
                        integral += reference(p, v, l)[0] * z * area;
                        mass[i * 8 / n] += density(p, v, l, true) * area;
                    }
                }
                mass[8] = 1. - mass[..8].iter().sum::<f64>();
                (integral, mass)
            };
            let (q, mass) = integrate(1024);
            let (low, coarse) = integrate(512);
            let mut bins = [0usize; 9];
            let mut batches = vec![];
            for b in 0..16 {
                let mut g = StdRng::seed_from_u64(311 + b);
                let mut gr = StdRng::seed_from_u64(311 + b);
                let mut total = V::ZERO;
                let mut rendered = V::ZERO;
                for _ in 0..8192 {
                    if let Some(sample) = s.sample(v, &mut g) {
                        bins[((sample.direction.z * 8.) as usize).min(7)] += 1;
                        total += sample.value * sample.direction.z / sample.pdf;
                    } else {
                        bins[8] += 1
                    }
                    rendered += trace(&scene, Ray::new(v, -v, 0.), &mut gr, &mut Stats::default());
                }
                assert!(matches(rendered, total), "one bounce {rendered} {total}");
                batches.push(total / 8192.);
            }
            let mean = batches.iter().copied().sum::<V>() / 16.;
            let se = (batches.iter().map(|x| (*x - mean) * (*x - mean)).sum::<V>() / 240.)
                .map(f64::sqrt);
            let tol = 5. * se + (q - low).abs() + V::splat(1e-6);
            let count = 131072.;
            println!(
                "{id} {strategy:?} Q={q} mean={mean} SE={se} refinement={} bins={bins:?} expected={mass:?} batches={:?}",
                (q - low).abs(),
                batches
            );
            ok &= (mean - q).abs().cmple(tol).all() && se.cmplt(mean * 0.01).all();
            for i in 0..9 {
                ok &= (bins[i] as f64 / count - mass[i]).abs()
                    < 5. * (mass[i] * (1. - mass[i]) / count).sqrt()
                        + (mass[i] - coarse[i]).abs()
                        + 1e-5
            }
        }
    }
    assert!(ok)
}
