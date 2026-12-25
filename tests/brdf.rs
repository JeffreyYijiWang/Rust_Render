use glam::DVec3 as V;
use rand::{RngExt, SeedableRng, rngs::StdRng};
use render::brdf::{microfacet::*, *};
use std::f64::consts::{PI, TAU};
fn rng() -> StdRng {
    StdRng::seed_from_u64(25)
}
fn point(i: usize, n: usize) -> V {
    polar((i as f64 + 0.5) / n as f64, 2.399963229728653 * i as f64)
}
fn surface(m: Model) -> Surface {
    Surface::new(
        m,
        Params {
            roughness: 0.6,
            clearcoat: if m == Model::Disney { 0.6 } else { 0. },
            ..Default::default()
        },
        V::Z,
        true,
    )
}
#[test]
fn cosine_cancels_and_limits() {
    let s = surface(Model::Lambertian);
    let mut r = rng();
    for _ in 0..1000 {
        let a = s.sample(V::Z, &mut r).unwrap();
        assert!((a.value * a.direction.z / a.pdf - s.base()).length() < 1e-10);
    }
    assert!((fresnel(1., 1.5) - 0.04).abs() < 1e-12);
    assert_eq!(fresnel(0.1, 1. / 1.5), 1.);
    let mut p = Params {
        roughness: 0.,
        metallic: 1.,
        ..Default::default()
    };
    let mirror = Surface::new(Model::Pbr, p, V::Z, true);
    let a = mirror.sample(V::Z, &mut r).unwrap();
    assert_ne!(a.flags & Flags::DELTA, 0);
    assert_eq!(mirror.pdf(V::Z, a.direction), 0.);
    p.ior = 0.;
    assert!(p.validate(Model::Pbr).is_err());
    for v in [V::ZERO, V::NAN, V::INFINITY, -V::Z] {
        assert!(s.sample(v, &mut r).is_none());
        assert_eq!(s.evaluate(v, V::Z).value(), V::ZERO);
    }
}
#[test]
fn reciprocal_reflection_and_stable_grazing() {
    let mut r = rng();
    for m in [
        Model::Lambertian,
        Model::Phong,
        Model::BlinnPhong,
        Model::Pbr,
        Model::Disney,
        Model::DisneyBsdf,
    ] {
        for _ in 0..450 {
            let p = Params {
                roughness: r.random(),
                anisotropic: if matches!(m, Model::Pbr | Model::Disney) {
                    r.random()
                } else {
                    0.
                },
                ..Default::default()
            };
            let s = Surface::new(m, p, V::Z, true);
            let a = polar(r.random(), TAU * r.random::<f64>());
            let b = polar(r.random(), TAU * r.random::<f64>());
            let f = s.evaluate(a, b).value();
            assert!(f.is_finite() && f.min_element() >= 0.);
            assert!((f - s.evaluate(b, a).value()).length() < 1e-7 * (1. + f.length()));
            let e = s.evaluate(polar(1e-10, 0.), polar(1e-10, PI));
            assert!(e.pdf.is_finite() && e.value().is_finite());
        }
    }
}
#[test]
fn ndf_and_visible_normal_mass() {
    let v = polar(0.3, 0.);
    let n = 30000;
    for nd in [
        Ndf::ggx(0.32, 0.75, false),
        Ndf::ggx(0.32, 0.75, true),
        Ndf::coat(0.),
        Ndf {
            dist: Distribution::Beckmann,
            ..Ndf::ggx(0.5, 0., false)
        },
        surface(Model::BlinnPhong).ndf,
    ] {
        let mass = (0..n).map(|i| nd.pdf(v, point(i, n))).sum::<f64>() * TAU / n as f64;
        assert!((mass - 1.).abs() < 0.004, "{nd:?} {mass}");
    }
}
#[test]
fn hemispherical_energy_and_sampling_histograms() {
    let mut r = rng();
    let n = 24000;
    let v = polar(0.64, 0.7);
    for m in [
        Model::Lambertian,
        Model::Phong,
        Model::BlinnPhong,
        Model::Pbr,
        Model::Disney,
        Model::DisneyBsdf,
    ] {
        let mut s = surface(m);
        if m == Model::DisneyBsdf {
            s.p.specular_transmission = 0.75;
            s.p.diffuse_transmission = 0.3;
        }
        let mut analytic = [0.; 10];
        let mut hist = [0.; 10];
        let mut energy = V::ZERO;
        let mut mc = V::ZERO;
        let bin = |x: f64| (((x + 1.) * 5.) as usize).min(9);
        for i in 0..n {
            let a = point(i, n);
            for l in [a, -a] {
                let e = s.evaluate(v, l);
                analytic[bin(l.z)] += e.pdf * TAU / n as f64;
                energy += e.value() * l.z.abs() * TAU / n as f64;
            }
            if let Some(a) = s.sample(v, &mut r) {
                hist[bin(a.direction.z)] += 1. / n as f64;
                mc += a.value * a.direction.z.abs() / a.pdf / n as f64;
            }
        }
        println!(
            "{m:?} mass {:.5} observed {:.5} energy {:.5} sampled {:.5}",
            analytic.iter().sum::<f64>(),
            hist.iter().sum::<f64>(),
            energy.x,
            mc.x
        );
        for i in 0..10 {
            assert!(
                (analytic[i] - hist[i]).abs() < 0.018,
                "{m:?} {analytic:?} {hist:?}"
            )
        }
        assert!((energy - mc).abs().max_element() < 0.03);
        assert!(energy.max_element() <= 1.001);
    }
}
#[test]
fn transmission_jacobian_and_reciprocity() {
    let p = Params {
        specular_transmission: 1.,
        roughness: 0.4,
        ..Default::default()
    };
    let a = Surface::new(Model::DisneyBsdf, p, V::Z, true);
    let b = Surface::new(Model::DisneyBsdf, p, -V::Z, false);
    let v = polar(0.8, 0.);
    let l = (-v).refract(V::Z, 1. / 1.5);
    let x = a.evaluate(v, l);
    let y = b.evaluate(l, v);
    assert!(x.pdf > 0. && y.pdf > 0.);
    assert!((x.value() * 2.25 - y.value()).abs().max_element() < 1e-7);
}
#[test]
fn scenes_load() {
    for f in std::fs::read_dir("scenes/brdf").unwrap() {
        let path = f.unwrap().path();
        if path.ends_with("presets.json") || path.extension().unwrap() != "json" {
            continue;
        }
        render::parser::load_scene(&path).unwrap_or_else(|e| panic!("{} {e}", path.display()));
    }
}

#[test]
fn interactive_material_edit_reuses_geometry() {
    use clap::Parser;
    use render::brdf::edit::{Edit, Editor};
    let cli = render::settings::Cli::parse_from(["Render", "--interactive"]);
    let mut s =
        render::parser::load_with(std::path::Path::new("scenes/brdf/disney.json"), Some(&cli))
            .unwrap();
    let geometry = s.world.clone();
    let mut ed = Editor::default();
    ed.apply(&mut s, Edit::Pick(0.5, 0.5)).unwrap();
    assert_eq!(ed.index, 0);
    ed.apply(&mut s, Edit::Duplicate).unwrap();
    ed.apply(&mut s, Edit::Preset).unwrap();
    ed.apply(&mut s, Edit::Step(1.)).unwrap();
    assert!(std::sync::Arc::ptr_eq(&geometry, &s.world));
    assert!(s.bindings[0].is_some());
}
#[test]
fn disney_grid_sweeps_one_parameter_per_row() {
    let doc: serde_json::Value =
        serde_json::from_str(include_str!("../scenes/brdf/disney_grid.json")).unwrap();
    assert_eq!(doc["camera"]["image_width"], 800);
    assert_eq!(doc["camera"]["image_height"], 800);
    let mut large: serde_json::Value =
        serde_json::from_str(include_str!("../scenes/brdf/disney_grid_1600.json")).unwrap();
    for key in ["image_width", "image_height"] {
        assert_eq!(large["camera"][key], 1600);
        large["camera"][key] = 800.into();
    }
    assert_eq!(large, doc);
    let objects = doc["objects"].as_array().unwrap();
    assert_eq!(objects.len(), 110);
    for (row, key) in [
        "subsurface",
        "metallic",
        "specular",
        "specular_tint",
        "roughness",
        "anisotropic",
        "sheen",
        "sheen_tint",
        "clearcoat",
        "clearcoat_gloss",
    ]
    .iter()
    .enumerate()
    {
        let material = |col: usize| {
            let id = objects[11 * row + col]["material"].as_str().unwrap();
            doc["materials"][id].clone()
        };
        let mut expected = material(0);
        assert_eq!(expected["type"], "disney");
        for col in 0..=10 {
            expected[*key] = (col as f64 / 10.).into();
            assert_eq!(material(col), expected);
        }
    }
}

#[test]
fn disney_sheen_depends_on_light_angle_and_tint() {
    let swatch = |sheen, sheen_tint| {
        Surface::new(
            Model::Disney,
            Params {
                base_color: [0.225, 0.027, 0.006],
                roughness: 0.82,
                specular: Some(Spec::Amount(0.)),
                sheen,
                sheen_tint,
                ..Default::default()
            },
            V::Z,
            true,
        )
    };
    // Keep the camera at the same grazing angle and move the light across the sphere.
    let wo = polar(0.2, 0.);
    let wi = polar(0.2, PI);
    let white = swatch(1., 0.);
    assert!(white.evaluate(wo, wo).sheen.length() < 1e-12);
    let back = white.evaluate(wo, wi);
    assert!(back.sheen.abs_diff_eq(V::splat(0.8_f64.powi(5)), 1e-12));
    let off = swatch(0., 0.).evaluate(wo, wi);
    assert_eq!(off.sheen, V::ZERO);
    assert_eq!(off.specular, back.specular);
    assert!(off.specular.x > 0.);
    let tinted = swatch(1., 1.).evaluate(wo, wi);
    assert!(tinted.sheen.x > back.sheen.x && tinted.sheen.z < back.sheen.z);
    assert_eq!(tinted.specular, back.specular);
}
