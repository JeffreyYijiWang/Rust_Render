use glam::DVec3 as V;
use optics::*;
use render::sms::optics;
use std::f64::consts::PI;
#[test]
fn angle_seam() {
    for (a, b, w) in [
        (359., 1., -2.),
        (1., 359., 2.),
        (3., 3., 0.),
        (180., 0., 180.),
        (0., 180., -180.),
    ] {
        assert!((wrap((a - b) * PI / 180.).to_degrees() - w).abs() < 1e-10)
    }
}
#[test]
fn cardinal_jacobians() {
    for axis in [V::X, V::Y, V::Z, -V::X, -V::Y, -V::Z] {
        for e in [0., 1e-10, -1e-5] {
            let a = (axis + V::splat(e)).normalize();
            let m = chart(a, a);
            for d in [V::X, V::Y, V::Z] {
                let t = d - a * a.dot(d);
                let b = |s: f64| residual(m, (a + t * s).normalize(), a);
                assert!(((b(1e-6) - b(-1e-6)) / 2e-6 - d_angles(m, a, t)).length() < 1e-7)
            }
        }
    }
    assert!((d_angles(glam::DMat3::IDENTITY, V::Y, V::X).y + 1.).abs() < 1e-12)
}
#[test]
fn reversible() {
    let n = V::Y;
    for k in [0., 0.35, 0.99999] {
        let a = V::new(k, 1., 0.).normalize();
        let b = scatter(a, n, 1. / 1.5).unwrap();
        assert!(scatter(b, n, 1.5).unwrap().distance(a) < 1e-10);
        assert!((a.x + 1.5 * b.x).abs() < 1e-10);
        assert!(scatter(a, n, 1.).unwrap().distance((-a).reflect(n)) < 1e-10);
    }
    assert!(scatter(V::new(0.9, -0.1, 0.).normalize(), n, 1.5).is_none());
    assert!(scatter(V::NAN, n, 1.).is_none());
}
