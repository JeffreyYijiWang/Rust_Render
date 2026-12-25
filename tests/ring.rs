use glam::{DVec2 as U, DVec3 as V};
use render::{
    hittable::Interval,
    ray::Ray,
    sms::{Counters, ring::*},
};
use std::f64::consts::{PI, TAU};
fn fixture() -> Problem<'static> {
    let a = 140_f64.to_radians();
    Problem::new(
        Spec {
            p0: [0.; 3],
            p1: [0., 4., 0.],
            radius: 10.,
            seam: Some([a.cos(), 0., -a.sin()]),
            normal_map: None,
        }
        .build()
        .unwrap(),
        V::new(4.218, 0., -3.074),
        V::new(-11.982, 10., 8.050),
    )
}
fn segment(p: Problem, a: V, b: V) -> bool {
    p.wall
        .intersect(
            &Ray::new(a, b - a, 0.),
            Interval {
                min: 1e-7,
                max: 1. - 1e-7,
            },
        )
        .is_none()
}
fn roots(p: Problem) -> Vec<Solution> {
    let mut out: Vec<Solution> = vec![];
    let mut stats = Counters::default();
    for k in 0..2048 {
        let seed = U::new(
            ((k % 128) as f64 + 0.5) / 128.,
            ((k / 128) as f64 + 0.5) / 16.,
        );
        if let Ok(q) = p.solve(seed, [V::X, V::Z], &mut stats, None) {
            let a = (p.x - q.p).normalize();
            let b = (p.y - q.p).normalize();
            let n = p.wall.radial(q.p - p.wall.o).normalize();
            assert!(((-a).reflect(n) - b).length() < 1e-8);
            if segment(p, p.x, q.p)
                && segment(p, q.p, p.y)
                && out.iter().all(|r| r.p.distance(q.p) > 1e-5)
            {
                out.push(q)
            }
        }
    }
    out
}
#[test]
fn three_mirrors() {
    let mut p = fixture();
    let expected = [
        V::new(9.475976359, 2.710808970, 3.194663057),
        V::new(0.731318072, 2.595236620, -9.973222843),
        V::new(7.806655392, 1.640700235, -6.249490506),
    ];
    for (angular, project) in [(false, false), (false, true), (true, true)] {
        p.angular = angular;
        p.project = project;
        let found = roots(p);
        println!("angular={angular} project={project} {found:?}");
        assert_eq!(found.len(), 3);
        for v in expected {
            assert_eq!(found.iter().filter(|q| q.p.distance(v) < 1e-5).count(), 1)
        }
    }
}
#[test]
fn independent_oracle() {
    let p = fixture();
    let roots = roots(p);
    let q = |t: f64| V::new(10. * t.cos(), 0., 10. * t.sin());
    let d = |t: f64| {
        let (s, c) = t.sin_cos();
        let u = V::new(-s, 0., c);
        u.dot((q(t) - p.x).normalize() + (q(t) - p.y * V::new(1., 0., 1.)).normalize())
    };
    let mut n = 0;
    let mut clipped = 0;
    for i in 0..2048 {
        let mut a = TAU * i as f64 / 2048.;
        let mut b = a + TAU / 2048.;
        if d(a) * d(b) >= 0. {
            continue;
        }
        for _ in 0..50 {
            let m = (a + b) * 0.5;
            if d(a) * d(m) <= 0. { b = m } else { a = m }
        }
        let x = q(a);
        let l = x.distance(p.x);
        let v = x + V::Y * (10. * l / (l + p.wall.radial(x - p.y).length()));
        if v.y > 4. {
            clipped += 1;
            continue;
        }
        assert!(roots.iter().any(|r| r.p.distance(v) < 1e-5));
        n += 1;
    }
    assert_eq!((n, clipped), (3, 1))
}
#[test]
fn cylinder_and_response() {
    let mut p = fixture();
    let c = p.wall;
    assert!((c.area() - 80. * PI).abs() < 1e-10);
    for (x, y, d, t) in [
        (0., 1., V::X * 2., Some(5.)),
        (-12., 2., V::X, Some(2.)),
        (-12., -1., V::new(1., 0.1, 0.), Some(22.)),
        (0., 2., V::Y, None),
        (-12., 5., V::X, None),
    ] {
        let hit = c.intersect(
            &Ray::new(V::new(x, y, 0.), d, 0.),
            Interval { min: 0., max: 100. },
        );
        assert_eq!(hit, t)
    }
    let solved = roots(p);
    for r in &solved {
        let h = 1e-4;
        let [a, b] = [V::X, V::Z].map(|v| {
            let at = |s: f64| {
                Problem {
                    y: p.y + s * v,
                    ..p
                }
                .solve(r.uv, [V::X, V::Z], &mut Counters::default(), None)
                .unwrap()
                .p
            };
            (at(h) - at(-h)) / (2. * h)
        });
        let d = r.p - p.x;
        let g = d.normalize().dot(a.cross(b)).abs() / d.length_squared();
        assert!((r.g / g - 1.).abs() < 1e-4)
    }
    let delta = V::new(3., -4., 2.);
    p.wall.o += delta;
    p.x += delta;
    p.y += delta;
    let translated = roots(p);
    assert_eq!(translated.len(), 3);
    for r in solved {
        assert!(translated.iter().any(|q| q.p.distance(r.p + delta) < 1e-5))
    }
    p.wall.h = 2.;
    assert_eq!(roots(p).len(), 1);
}
