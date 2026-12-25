use super::*;
use crate::parser::load_scene;
#[test]
fn analytic_vs_numeric() {
    for name in ["mirror", "sphere", "slab", "glass"] {
        let s = load_scene(format!("scenes/sms/{name}.json")).unwrap();
        let sms = s.sms.unwrap();
        let w = Walk {
            sms: &sms,
            x: V::new(0.15, 0.05, 0.),
            y: sms.light.at(0.52, 0.6),
            offset: V::ZERO,
        };
        let mut p = [V::ZERO; 2];
        for (i, v) in sms.chain.iter().enumerate() {
            p[i] = match v.shape {
                Shape::Sphere { c, r } => {
                    c + V::new(0.13, 0.11, if i == 0 { -1. } else { 1. }).normalize() * r
                }
                _ => v.shape.at(0.51, 0.53),
            };
        }
        let axes = w.axes(p);
        for j in 0..2 * sms.chain.len() {
            let d = M::IDENTITY.col(j);
            let a = w.diff(p, axes, d, V::ZERO, false);
            let b = w.diff(p, axes, d, V::ZERO, true);
            assert!((a - b).length() < 1e-6, "{name} {a} {b}")
        }
        let mut stats = Default::default();
        let root = w.solve(p, &mut stats).unwrap();
        let delta = 1e-5;
        let [ds, dt] = sms.light_axes.map(|dy| {
            let mut at = |h: f64| {
                Walk {
                    y: w.y + h * dy,
                    ..w
                }
                .solve(root.p, &mut stats)
                .unwrap()
                .p[0]
            };
            (at(delta) - at(-delta)) / (2. * delta)
        });
        let d = root.p[0] - w.x;
        let g = d.normalize().dot(ds.cross(dt)).abs() / d.length_squared();
        assert!((g - root.g).abs() < 1e-3 * g, "{name} {g} {}", root.g)
    }
}
#[test]
fn pivoting() {
    let a = M::from_cols(Q::Z, Q::W, Q::X, Q::Y);
    let b = Q::new(2., 3., 4., 5.);
    assert_eq!(a * linear(a, b).unwrap(), b);
    assert!(linear(M::ZERO, b).is_none());
}
