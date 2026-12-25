//! Periodic finite cylinder chart. Derivatives use unflipped geometric normals.
use super::{Counters, solver::Root};
use crate::{
    bvh::Bounds,
    hittable::{HitRecord, Hittable, Interval},
    materials::Material,
    ray::Ray,
    renderer::Result,
};
use glam::{DMat2 as M, DVec2 as U, DVec3 as V};
use std::{f64::consts::TAU, sync::Arc};
#[derive(Clone, Debug, serde::Deserialize)]
pub struct Spec {
    pub p0: [f64; 3],
    pub p1: [f64; 3],
    pub radius: f64,
    pub seam: Option<[f64; 3]>,
    pub normal_map: Option<String>,
}
#[derive(Debug, Copy, Clone)]
pub struct Cylinder {
    pub o: V,
    pub axis: V,
    pub e: V,
    pub f: V,
    pub r: f64,
    pub h: f64,
}
impl Spec {
    pub fn build(&self) -> std::result::Result<Cylinder, &'static str> {
        let o = V::from(self.p0);
        let d = V::from(self.p1) - o;
        let axis = d.try_normalize().ok_or("Zero cylinder length")?;
        if !(self.radius > 0. && self.radius.is_finite()) {
            return Err("Invalid cylinder radius");
        }
        let a = self
            .seam
            .map_or_else(|| axis.any_orthonormal_vector(), V::from);
        let e = (a - axis * a.dot(axis))
            .try_normalize()
            .ok_or("Invalid cylinder seam")?;
        Ok(Cylinder {
            o,
            axis,
            e,
            f: axis.cross(e),
            r: self.radius,
            h: d.length(),
        })
    }
}
#[derive(Debug)]
pub struct Slopes {
    w: usize,
    data: Vec<U>,
}
impl Slopes {
    pub fn load(path: &std::path::Path) -> Result<Self> {
        let im = image::open(path)?.into_rgb32f();
        let w = im.width() as usize;
        if im.height() != im.width() || !w.is_power_of_two() {
            return Err("Expected square power-of-two normal map".into());
        }
        let mut data = Vec::with_capacity(w * w);
        for p in im.pixels() {
            let n = V::from(p.0.map(f64::from)) * 2. - V::ONE;
            if n.z.abs() < 1e-10 || !n.is_finite() {
                return Err("Invalid normal slope".into());
            }
            data.push(n.truncate() / n.z)
        }
        Ok(Self { w, data })
    }
    pub fn moments(&self) -> (U, [f64; 3]) {
        let n = self.data.len() as f64;
        let mean = self.data.iter().copied().sum::<U>() / n;
        let mut cov = V::ZERO;
        for s in &self.data {
            let a = *s - mean;
            cov += V::new(a.x * a.x, a.y * a.y, a.x * a.y);
        }
        (mean, (cov / n).to_array())
    }
    pub fn eval(&self, uv: U) -> [U; 3] {
        let w = self.w as f64;
        let t = (uv - uv.floor()) * w - U::splat(0.5);
        let pos = t.clamp(U::ZERO, U::splat(w - 1.));
        let ij = pos.floor();
        let a = pos - ij;
        let at = |i: usize, j: usize| {
            self.data
                [(ij.y as usize + j).min(self.w - 1) * self.w + (ij.x as usize + i).min(self.w - 1)]
        };
        let (p, q, r, s) = (at(0, 0), at(1, 0), at(0, 1), at(1, 1));
        [
            p.lerp(q, a.x).lerp(r.lerp(s, a.x), a.y),
            (q - p).lerp(s - r, a.y) * if t.x == pos.x { w } else { 0. },
            (r - p).lerp(s - q, a.x) * if t.y == pos.y { w } else { 0. },
        ]
    }
}
pub struct Wall {
    pub shape: Cylinder,
    pub mat: Arc<dyn Material>,
    pub map: Option<Arc<Slopes>>,
}
impl Hittable for Wall {
    fn bounds(&self) -> Bounds {
        let c = self.shape;
        let x = c.o + c.axis * c.h;
        let pad = (V::ONE - c.axis * c.axis).max(V::ZERO).map(f64::sqrt) * c.r + V::splat(1e-7);
        Bounds {
            min: c.o.min(x) - pad,
            max: c.o.max(x) + pad,
        }
    }
    fn hit(&self, ray: &Ray, it: Interval, _: &mut rand::rngs::StdRng) -> Option<HitRecord<'_>> {
        let t = self.shape.intersect(ray, it)?;
        let uv = self.shape.uv(ray.at(t));
        let frame = self.shape.frame(uv, self.map.as_deref(), U::ZERO);
        let mut h = HitRecord::new(ray, t, frame.ng, self.mat.as_ref());
        h.uv = (uv.x, uv.y);
        h.normal = if h.front_face { frame.n } else { -frame.n };
        Some(h)
    }
}
#[derive(Copy, Clone)]
pub struct Frame {
    pub p: V,
    pub ng: V,
    pub n: V,
    pub dp: [V; 2],
    pub dn: [V; 2],
    pub s: V,
    pub t: V,
    ds: [V; 2],
}
fn unit_diff(x: V, dx: V) -> V {
    let n = x.normalize();
    (dx - n * n.dot(dx)) / x.length()
}
impl Cylinder {
    pub fn area(self) -> f64 {
        TAU * self.r * self.h
    }
    pub fn radial(self, x: V) -> V {
        x - self.axis * x.dot(self.axis)
    }
    pub fn uv(self, p: V) -> U {
        let d = p - self.o;
        U::new(
            (d.dot(self.f).atan2(d.dot(self.e)) / TAU).rem_euclid(1.),
            d.dot(self.axis) / self.h,
        )
    }
    pub fn intersect(self, ray: &Ray, it: Interval) -> Option<f64> {
        let o = ray.origin - self.o;
        let z = o.dot(self.axis);
        let dz = ray.direction.dot(self.axis);
        let d = self.radial(ray.direction);
        let c = self.radial(o);
        let a = d.length_squared();
        if a <= 1e-28 * ray.direction.length_squared() {
            return None;
        }
        let b = d.dot(c);
        let l = c.length_squared() - self.r * self.r;
        let disc = b.mul_add(b, -a * l);
        if disc < 0. {
            return None;
        }
        let q = -b - disc.sqrt().copysign(b);
        let t0 = q / a;
        let t1 = if q == 0. { t0 } else { l / q };
        [t0.min(t1), t0.max(t1)]
            .into_iter()
            .find(|t| it.surrounds(*t) && (0. ..=self.h).contains(&dz.mul_add(*t, z)))
    }
    pub fn frame(self, uv: U, map: Option<&Slopes>, offset: U) -> Frame {
        let (a, b) = (TAU * uv.x).sin_cos();
        let ng = self.e * b + self.f * a;
        let u = self.f * b - self.e * a;
        let p = self.o + ng * self.r + self.axis * (uv.y * self.h);
        let dp = [u * (TAU * self.r), self.axis * self.h];
        let Some(m) = map else {
            if offset == U::ZERO {
                return Frame {
                    p,
                    ng,
                    n: ng,
                    dp,
                    dn: [u * TAU, V::ZERO],
                    s: u,
                    t: self.axis,
                    ds: [-ng * TAU, V::ZERO],
                };
            }
            return self.perturb(ng, u, p, dp, [offset, U::ZERO, U::ZERO]);
        };
        self.perturb(ng, u, p, dp, m.eval(uv))
    }
    fn perturb(self, ng: V, u: V, p: V, dp: [V; 2], q: [U; 3]) -> Frame {
        let raw = ng + q[0].x * u + q[0].y * self.axis;
        let n = raw.normalize();
        let tangent = u - n * u.dot(n);
        let s = tangent.normalize();
        let mut dn = [V::ZERO; 2];
        let mut ds = dn;
        for j in 0..2 {
            let du = if j == 0 { -ng * TAU } else { V::ZERO };
            dn[j] = unit_diff(
                raw,
                dp[j] * if j == 0 { 1. / self.r } else { 0. }
                    + du * q[0].x
                    + u * q[j + 1].x
                    + self.axis * q[j + 1].y,
            );
            ds[j] = unit_diff(
                tangent,
                du - dn[j] * u.dot(n) - n * (du.dot(n) + u.dot(dn[j])),
            );
        }
        Frame {
            p,
            ng,
            n,
            dp,
            dn,
            s,
            t: n.cross(s),
            ds,
        }
    }
}
#[derive(Clone, Copy)]
pub struct Problem<'a> {
    pub wall: Cylinder,
    pub x: V,
    pub y: V,
    pub map: Option<&'a Slopes>,
    pub offset: U,
    pub angular: bool,
    pub project: bool,
    pub tolerance: f64,
    pub iterations: usize,
}
#[derive(Debug, Clone, Copy)]
pub struct Solution {
    pub uv: U,
    pub p: V,
    pub residual: f64,
    pub steps: usize,
    pub g: f64,
    pub condition: f64,
}
#[derive(Debug, Copy, Clone)]
pub enum Failure {
    Height,
    Degenerate,
    Side,
    Stalled,
    Limit,
    Singular,
}
#[derive(Clone, Copy)]
pub struct System {
    pub frame: Frame,
    pub c: U,
    pub j: M,
    pub jy: M,
}
impl Problem<'_> {
    pub fn new(wall: Cylinder, x: V, y: V) -> Self {
        Self {
            wall,
            x,
            y,
            map: None,
            offset: U::ZERO,
            angular: false,
            project: false,
            tolerance: 1e-10,
            iterations: 30,
        }
    }
    pub fn system(self, uv: U, axes: [V; 2]) -> Option<System> {
        let f = self.wall.frame(uv, self.map, self.offset);
        let l = self.x - f.p;
        let r = self.y - f.p;
        let a = l.try_normalize()?;
        let b = r.try_normalize()?;
        let h = (a + b).try_normalize()?;
        let mut cols = [U::ZERO; 4];
        let c = if self.angular {
            let pred = 2. * a.dot(f.n) * f.n - a;
            let z = if b.z.abs() > 0.95 { V::X } else { V::Z };
            let e = z.any_orthonormal_vector();
            let t = z.cross(e);
            let phi = |d: V| d.dot(t).atan2(d.dot(e));
            let diff = phi(pred) - phi(b);
            let angles = |d: V, dd: V| {
                let xy = 1. - d.dot(z).powi(2);
                U::new(z.dot(d.cross(dd)) / xy, -dd.dot(z) / xy.sqrt())
            };
            for (k, col) in cols.iter_mut().enumerate() {
                let (p, n, y) = if k < 2 {
                    (f.dp[k], f.dn[k], V::ZERO)
                } else {
                    (V::ZERO, V::ZERO, axes[k - 2])
                };
                let da = unit_diff(l, -p);
                let db = unit_diff(r, y - p);
                *col = angles(
                    pred,
                    2. * ((da.dot(f.n) + a.dot(n)) * f.n + a.dot(f.n) * n) - da,
                ) - angles(b, db);
            }
            U::new(
                diff.sin().atan2(diff.cos()),
                pred.dot(z).clamp(-1., 1.).acos() - b.dot(z).clamp(-1., 1.).acos(),
            )
        } else {
            for (k, col) in cols.iter_mut().enumerate() {
                let (p, ds, dt, y) = if k < 2 {
                    (
                        f.dp[k],
                        f.ds[k],
                        f.dn[k].cross(f.s) + f.n.cross(f.ds[k]),
                        V::ZERO,
                    )
                } else {
                    (V::ZERO, V::ZERO, V::ZERO, axes[k - 2])
                };
                let dh = unit_diff(a + b, unit_diff(l, -p) + unit_diff(r, y - p));
                *col = U::new(dh.dot(f.s) + h.dot(ds), dh.dot(f.t) + h.dot(dt))
            }
            U::new(h.dot(f.s), h.dot(f.t))
        };
        let j = M::from_cols(cols[0], cols[1]);
        let jy = M::from_cols(cols[2], cols[3]);
        (c.is_finite() && j.is_finite()).then_some(System { frame: f, c, j, jy })
    }
    pub fn solve(
        self,
        mut uv: U,
        axes: [V; 2],
        stats: &mut Counters,
        mut history: Option<&mut Vec<[f64; 5]>>,
    ) -> std::result::Result<Solution, Failure> {
        stats.trials += 1;
        let mut beta = 1_f64;
        for i in 0..self.iterations {
            if !(0. ..=1.).contains(&uv.y) {
                return Err(Failure::Height);
            }
            stats.evaluations += 1;
            let m = self.system(uv, axes).ok_or(Failure::Degenerate)?;
            let f = m.frame;
            let det = m.j.determinant();
            if det == 0. {
                return Err(Failure::Singular);
            }
            let inv = m.j.inverse();
            let cond = (m.j.x_axis.length_squared() + m.j.y_axis.length_squared()) / det.abs();
            let res = m.c.length();
            if let Some(log) = history.as_deref_mut() {
                log.push([uv.x, uv.y, res, cond, beta])
            }
            if res < self.tolerance {
                let a = (self.x - f.p).normalize();
                let b = (self.y - f.p).normalize();
                if a.dot(f.ng) * b.dot(f.ng) <= 0.
                    || ((-a).reflect(f.n) - b).length() > 4. * self.tolerance
                {
                    return Err(Failure::Side);
                }
                let area = (inv * m.jy).determinant().abs() * self.wall.area();
                let g = a.dot(f.ng).abs() * area / self.x.distance_squared(f.p);
                if !g.is_finite() {
                    return Err(Failure::Singular);
                }
                stats.success += 1;
                return Ok(Solution {
                    p: f.p,
                    uv,
                    residual: res,
                    steps: i,
                    g,
                    condition: cond,
                });
            }
            let d = inv * m.c;
            if self.project {
                let ray = Ray::new(
                    self.x,
                    f.p - self.x - beta * (f.dp[0] * d.x + f.dp[1] * d.y),
                    0.,
                );
                if let Some(t) = self.wall.intersect(
                    &ray,
                    Interval {
                        min: 1e-8,
                        max: f64::INFINITY,
                    },
                ) {
                    uv = self.wall.uv(ray.at(t));
                    beta = (beta * 2.).min(1.)
                } else {
                    beta *= 0.5
                }
            } else {
                let mut rate = 1.;
                let mut moved = false;
                for _ in 0..14 {
                    let next = uv - rate * d;
                    if (0. ..=1.).contains(&next.y) {
                        stats.evaluations += 1;
                        if self.system(next, axes).is_some_and(|s| s.c.length() < res) {
                            uv = U::new(next.x.rem_euclid(1.), next.y);
                            moved = true;
                            break;
                        }
                    }
                    rate *= 0.5
                }
                if !moved {
                    return Err(Failure::Stalled);
                }
            }
        }
        Err(Failure::Limit)
    }
}
impl Solution {
    pub fn root(self, tint: V) -> Root {
        Root {
            p: [self.p, V::ZERO],
            g: self.g,
            transport: tint,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        integrator::{Stats, trace_keyed},
        parser::parse_scene,
    };
    use rand::{SeedableRng, rngs::StdRng};
    use serde_json::{Value, json};
    use std::path::Path;
    #[test]
    fn scene_controls() {
        let dir = Path::new("scenes/ring");
        let mut doc: Value =
            serde_json::from_str(include_str!("../../scenes/ring/ring.json")).unwrap();
        let build = |v: &Value| parse_scene(&v.to_string(), dir).unwrap();
        let mut s = build(&doc);
        let mut rng = StdRng::seed_from_u64(2);
        let sms = s.sms.as_ref().unwrap();
        assert!((sms.area - 0.04).abs() < 1e-12);
        assert!(sms.light.at(0.5, 0.5).distance(V::new(-12., 10., 8.)) < 1e-8);
        assert!(s.camera.initialize().pixel_delta_u.x > 0.);
        let super::super::solver::Shape::Cylinder(c) = sms.chain[0].shape else {
            panic!()
        };
        let x = V::new(4.218, 0., -3.074);
        let y = V::new(-11.982, 10., 8.05);
        let p = Problem::new(c, x, y);
        let r = (0..100)
            .find_map(|i| {
                p.solve(
                    U::new(i as f64 / 100., 0.5),
                    [V::X, V::Z],
                    &mut Counters::default(),
                    None,
                )
                .ok()
            })
            .unwrap();
        let visible = |v: &crate::parser::Scene| {
            v.sms.as_ref().unwrap().visible(
                v,
                x,
                y,
                &r.root(V::ONE),
                0.,
                &mut StdRng::seed_from_u64(3),
            )
        };
        assert!(visible(&s));
        let mut rev = doc.clone();
        rev["objects"][0]["q"] = json!([-11.9, 10., 7.9]);
        rev["objects"][0]["u"] = json!([-0.2, 0., 0.]);
        assert!(!visible(&build(&rev)));
        let mut blocked = doc.clone();
        blocked["objects"].as_array_mut().unwrap().push(json!({"type":"sphere","material":"shape_2","center":((x+r.p)/2.).to_array(),"radius":0.1}));
        assert!(!visible(&build(&blocked)));
        doc["renderer"]["acceleration"] = json!("none");
        let brute = build(&doc);
        for i in 0..100 {
            let ray = Ray::new(
                s.camera.lookfrom,
                V::new((i % 10) as f64 * 3. - 15., 0., (i / 10) as f64 * 3. - 15.)
                    - s.camera.lookfrom,
                0.,
            );
            let range = Interval { min: 0., max: 100. };
            let a = s.hit(&ray, range, &mut rng).unwrap();
            let b = brute.hit(&ray, range, &mut rng).unwrap();
            assert_eq!((a.object, a.t), (b.object, b.t));
        }
        s.sms = None;
        let mut stats = Stats::default();
        let ray = Ray::new(
            s.camera.lookfrom,
            V::new(-12., 0., 8.) - s.camera.lookfrom,
            0.,
        );
        let color = trace_keyed(&s, ray, &mut rng, &mut stats, 9);
        assert_eq!(stats.sms.trials, 0);
        assert!(color.x > 0.);
    }
    #[test]
    fn flat_and_mapped_jacobians() {
        let c = Spec {
            p0: [0.; 3],
            p1: [0., 4., 0.],
            radius: 10.,
            seam: Some([1., 0., 0.]),
            normal_map: None,
        }
        .build()
        .unwrap();
        let flat = Slopes {
            w: 2,
            data: vec![U::ZERO; 4],
        };
        let real = Slopes::load(Path::new(
            "scenes/ring/input/textures/normalmap_gaussian.exr",
        ))
        .unwrap();
        let p = Problem::new(c, V::new(4., 0., -3.), V::new(-12., 10., 8.));
        let axes = [V::X, V::Z];
        let uv = U::new(0.29173, 0.55236);
        let a = p.system(uv, axes).unwrap();
        let flatp = Problem {
            map: Some(&flat),
            ..p
        };
        let b = flatp.system(uv, axes).unwrap();
        assert!((a.c - b.c).length() < 1e-12 && a.j.abs_diff_eq(b.j, 1e-10));
        for angular in [false, true] {
            for map in [None, Some(&real)] {
                let q = Problem { angular, map, ..p };
                let m = q.system(uv, axes).unwrap();
                for dir in [U::X, U::Y, 2. * U::X] {
                    for h in [1e-7, 1e-8] {
                        let at = |k: f64| q.system(uv + dir * k, axes).unwrap().c;
                        let fd = (at(h) - at(-h)) / (2. * h);
                        assert!((fd - m.j * dir).length() < 1e-5 * (1. + fd.length()));
                    }
                }
            }
        }
    }
}
