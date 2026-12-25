use glam::DVec3 as V;
use rand::{SeedableRng, rngs::StdRng};
use render::{
    integrator::{Stats, trace_keyed},
    parser::load_scene,
    ray::Ray,
};
#[test]
fn virtual_emitter() {
    let mut s = load_scene("scenes/sms/mirror.json").unwrap();
    let ray = Ray::new(3. * V::Z, V::NEG_Z, 0.5);
    // Reflection in z=4 moves the light at z=1 to z=7.
    let mut reference = 0.;
    for i in 0..96 {
        for j in 0..96 {
            let x = 1.6 + 1.3 * (i as f64 + 0.5) / 96.;
            let y = -0.65 + 1.3 * (j as f64 + 0.5) / 96.;
            let r2 = x * x + y * y + 49.;
            reference +=
                0.6 * 0.94 * 9. * 49. * 1.3 * 1.3 / (r2 * r2 * std::f64::consts::PI * 96. * 96.);
        }
    }
    for mode in ["sms_only", "filtered_pt"] {
        s.sms.as_mut().unwrap().cfg.mode = mode.into();
        let n = if mode == "filtered_pt" { 120000 } else { 2000 };
        let mut sum = 0.;
        let mut stats = Stats::default();
        let mut g = StdRng::seed_from_u64(17);
        for i in 0..n {
            sum += trace_keyed(&s, ray, &mut g, &mut stats, i).x
        }
        let mean = sum / n as f64;
        println!("{mode} {mean}, virtual {reference}");
        assert!((mean / reference - 1.).abs() < if mode == "filtered_pt" { 0.13 } else { 0.06 })
    }
}
#[test]
fn other_camera_paths() {
    let mut scene = load_scene("scenes/sms/mirror.json").unwrap();
    scene.sms.as_mut().unwrap().cfg.mode = "combined".into();
    let ray = Ray::new(V::new(2., 0., 3.), V::NEG_Z, 0.5);
    let eval = |s: &render::parser::Scene| {
        trace_keyed(
            s,
            ray,
            &mut StdRng::seed_from_u64(17),
            &mut Stats::default(),
            0,
        )
    };
    let combined = eval(&scene);
    scene.sms = None;
    assert_eq!(combined, V::new(9., 8., 7.));
    assert_eq!(combined, eval(&scene))
}
