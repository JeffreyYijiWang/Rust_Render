use super::*;
#[cfg(test)]
#[path = "checks.rs"]
mod checks;
use glam::{DMat4 as M, DVec2 as U, DVec4 as Q};
#[derive(Clone, Copy, Debug)]
pub enum Shape {
    Cylinder(ring::Cylinder),
    Plane { q: V, u: V, v: V },
    Sphere { c: V, r: f64 },
}
impl Shape {
    pub fn normal(self, x: V) -> V {
        match self {
            Self::Cylinder(c) => c.radial(x - c.o).normalize(),
            Self::Plane { u, v, .. } => u.cross(v).normalize(),
            Self::Sphere { c, .. } => (x - c).normalize(),
        }
    }
    pub fn at(self, s: f64, t: f64) -> V {
        match self {
            Self::Cylinder(c) => c.frame(U::new(t, s), None, U::ZERO).p,
            Self::Plane { q, u, v } => q + u * s + v * t,
            Self::Sphere { c, r } => {
                let z = 2. * s - 1.;
                let a = (1. - z * z).sqrt();
                let (sn, cs) = (std::f64::consts::TAU * t).sin_cos();
                c + r * V::new(a * cs, a * sn, z)
            }
        }
    }
    fn inside(self, x: V) -> bool {
        match self {
            Self::Plane { q, u, v } => [u, v]
                .iter()
                .all(|a| (0. ..=1.).contains(&((x - q).dot(*a) / a.length_squared()))),
            _ => true,
        }
    }
    fn project(self, x: V) -> V {
        match self {
            Self::Sphere { c, r } => c + r * self.normal(x),
            _ => x,
        }
    }
    pub fn seed(self, x: V, y: V, reflect: bool, rng: &mut StdRng, guided: bool) -> V {
        if guided {
            match self {
                Self::Cylinder(c) => {
                    let d = (x - c.o).normalize() + (y - c.o).normalize();
                    return self.at(
                        rng.random(),
                        (c.uv(c.o - d).x + 0.32 * (rng.random::<f64>() - 0.5)).rem_euclid(1.),
                    );
                }
                Self::Plane { q, .. } => {
                    let n = self.normal(q);
                    let b = if reflect {
                        y - 2. * n.dot(y - q) * n
                    } else {
                        y
                    };
                    let p = x + (b - x) * n.dot(q - x) / n.dot(b - x);
                    if p.is_finite() && self.inside(p) {
                        return p;
                    }
                }
                Self::Sphere { c, r } => {
                    let a = (x - c).normalize();
                    let b = (y - c).normalize();
                    let d = if reflect {
                        (a + b).normalize_or_zero()
                    } else {
                        a
                    };
                    if d != V::ZERO {
                        return c + r * d;
                    }
                }
            }
        }
        self.at(rng.random(), rng.random())
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub shape: Shape,
    pub id: usize,
    pub eta: f64,
    pub tint: V,
}
#[derive(Clone, Copy, Debug)]
pub struct Root {
    pub p: [V; 2],
    pub g: f64,
    pub transport: V,
}
fn frame(n: V) -> [V; 2] {
    let t = n.any_orthonormal_vector();
    [t, n.cross(t)]
}
fn derivative(d: V, v: V) -> V {
    let u = d.normalize();
    (v - u * u.dot(v)) / d.length()
}
fn linear(a: M, b: Q) -> Option<Q> {
    // Block elimination with pivoted dense fallback.
    let block = |i: usize, j: usize| {
        glam::DMat2::from_cols(
            U::new(a.col(j)[i], a.col(j)[i + 1]),
            U::new(a.col(j + 1)[i], a.col(j + 1)[i + 1]),
        )
    };
    let aa = block(0, 0);
    let ab = block(0, 2);
    let ba = block(2, 0);
    let bb = block(2, 2);
    let l = U::new(b.x, b.y);
    let r = U::new(b.z, b.w);
    if aa.determinant() != 0. {
        let inv = aa.inverse();
        let schur = bb - ba * inv * ab;
        if schur.determinant() != 0. {
            let z = schur.inverse() * (r - ba * inv * l);
            let y = inv * (l - ab * z);
            let x = Q::new(y.x, y.y, z.x, z.y);
            if (a * x - b).length() <= 1e-10 * (1. + b.length()) && x.is_finite() {
                return Some(x);
            }
        }
    }
    dense(a, b)
}
fn dense(a: M, b: Q) -> Option<Q> {
    let mut rows = std::array::from_fn::<_, 4, _>(|i| a.row(i));
    let mut b = b;
    for i in 0..4 {
        let j = (i..4).max_by(|&j, &k| rows[j][i].abs().total_cmp(&rows[k][i].abs()))?;
        rows.swap(i, j);
        let t = b[i];
        b[i] = b[j];
        b[j] = t;
        let pivot = rows[i][i];
        if pivot == 0. {
            return None;
        }
        rows[i] /= pivot;
        b[i] /= pivot;
        let row = rows[i];
        for j in 0..4 {
            if i != j {
                let f = rows[j][i];
                rows[j] -= row * f;
                b[j] -= f * b[i]
            }
        }
    }
    b.is_finite().then_some(b)
}
pub struct Walk<'a> {
    pub sms: &'a Sms,
    pub x: V,
    pub y: V,
    pub offset: V,
}
impl Walk<'_> {
    fn ends(&self, p: [V; 2], i: usize) -> (V, V) {
        (
            if i == 0 { self.x } else { p[i - 1] },
            if i + 1 == self.sms.chain.len() {
                self.y
            } else {
                p[i + 1]
            },
        )
    }
    fn axes(&self, p: [V; 2]) -> [[V; 2]; 2] {
        let mut f = [[V::ZERO; 2]; 2];
        for (i, v) in self.sms.chain.iter().enumerate() {
            f[i] = frame(v.shape.normal(p[i]))
        }
        f
    }
    fn step(&self, p: [V; 2], f: [[V; 2]; 2], d: Q) -> [V; 2] {
        let mut out = p;
        for (i, v) in self.sms.chain.iter().enumerate() {
            out[i] = v
                .shape
                .project(p[i] + f[i][0] * d[2 * i] + f[i][1] * d[2 * i + 1])
        }
        out
    }
    fn residual(&self, p: [V; 2], f: [[V; 2]; 2]) -> Q {
        let mut c = Q::ZERO;
        for (i, v) in self.sms.chain.iter().enumerate() {
            let (l, r) = self.ends(p, i);
            let a = (l - p[i]).normalize();
            let b = (r - p[i]).normalize();
            let n = self.sms.normal(p[i], v.shape.normal(p[i]), self.offset);
            let eta = v.eta;
            let h = if self.sms.cfg.constraint == "angle_difference" {
                let (target, pred) = if let Some(pred) = optics::scatter(a, n, 1. / eta) {
                    (b, pred)
                } else if let Some(pred) = optics::scatter(b, n, eta) {
                    (a, pred)
                } else {
                    return Q::NAN;
                };
                let r = optics::residual(optics::chart(target, pred), target, pred);
                c[2 * i] = r.x;
                c[2 * i + 1] = r.y;
                continue;
            } else {
                (a + eta * b).normalize()
            };
            for j in 0..2 {
                c[2 * i + j] = f[i][j].dot(h - n * h.dot(n))
            }
        }
        c
    }
    fn diff(&self, p: [V; 2], f: [[V; 2]; 2], d: Q, dy: V, numeric: bool) -> Q {
        let k = self.sms.chain.len();
        if numeric {
            let eps = 1e-6 * self.sms.scale;
            let eval = |s: f64| {
                Walk {
                    sms: self.sms,
                    x: self.x,
                    y: self.y + s * dy,
                    offset: self.offset,
                }
                .residual(self.step(p, f, s * d), f)
            };
            let mut delta = eval(eps) - eval(-eps);
            if self.sms.cfg.constraint == "angle_difference" {
                for i in 0..k {
                    delta[2 * i + 1] = optics::wrap(delta[2 * i + 1]);
                }
            }
            return delta / (2. * eps);
        }
        let mut c = Q::ZERO;
        let dp = |i: usize| f[i][0] * d[2 * i] + f[i][1] * d[2 * i + 1];
        for (i, v) in self.sms.chain.iter().enumerate() {
            let (l, r) = self.ends(p, i);
            let a = l - p[i];
            let b = r - p[i];
            let n = v.shape.normal(p[i]);
            let da = derivative(a, if i == 0 { V::ZERO } else { dp(i - 1) } - dp(i));
            let db = derivative(b, if i + 1 == k { dy } else { dp(i + 1) } - dp(i));
            let h = a.normalize() + v.eta * b.normalize();
            let dh = derivative(h, da + v.eta * db);
            let dn = match v.shape {
                Shape::Sphere { r, .. } => dp(i) / r,
                _ => V::ZERO,
            };
            for j in 0..2 {
                c[2 * i + j] = f[i][j].dot(dh - dn * h.normalize().dot(n))
            }
        }
        c
    }
    pub fn solve(&self, mut p: [V; 2], stats: &mut Counters) -> Option<Root> {
        if let Shape::Cylinder(c) = self.sms.chain[0].shape {
            let mut problem = ring::Problem::new(c, self.x, self.y);
            problem.angular = self.sms.cfg.constraint == "angle_difference";
            problem.map = self.sms.slope_map.as_deref();
            problem.iterations = self.sms.cfg.max_newton_iterations;
            problem.tolerance = self.sms.cfg.residual_tolerance;
            problem.project = true;
            return problem
                .solve(c.uv(p[0]), self.sms.light_axes, stats, None)
                .ok()
                .map(|s| s.root(self.sms.chain[0].tint));
        }
        stats.trials += 1;
        let cfg = &self.sms.cfg;
        let numeric =
            cfg.constraint == "angle_difference" || cfg.wave_slope + cfg.beckmann_alpha > 0.;
        for _ in 0..cfg.max_newton_iterations {
            let f = self.axes(p);
            let c = self.residual(p, f);
            stats.evaluations += 1;
            if !c.is_finite() {
                return None;
            }
            let mut m = M::IDENTITY;
            for j in 0..2 * self.sms.chain.len() {
                *m.col_mut(j) = self.diff(p, f, M::IDENTITY.col(j), V::ZERO, numeric);
                if numeric {
                    stats.evaluations += 2
                }
            }
            if !m.is_finite() {
                return None;
            }
            if c.length() < cfg.residual_tolerance {
                let mut transport = V::ONE;
                for (i, v) in self.sms.chain.iter().enumerate() {
                    let (l, r) = self.ends(p, i);
                    let a = (l - p[i]).normalize();
                    let b = (r - p[i]).normalize();
                    let n = v.shape.normal(p[i]);
                    if !v.shape.inside(p[i]) || !a.is_finite() || !b.is_finite() {
                        return None;
                    }
                    let ca = n.dot(a);
                    let cb = n.dot(b);
                    if v.eta == 1. {
                        let m = self.sms.normal(p[i], n, self.offset);
                        if ca * cb <= 0.
                            || (2. * a.dot(m) * m - a - b).length() > cfg.residual_tolerance * 4.
                        {
                            return None;
                        }
                        transport *= v.tint * self.sms.rough_weight(n, m, a, b)
                    } else {
                        if ca * cb >= 0.
                            || ca * (v.eta - 1.) <= 0.
                            || ((a + v.eta * b).cross(n)).length()
                                > cfg.residual_tolerance * (1. + v.eta)
                        {
                            return None;
                        }
                        transport *= (1. - crate::diffusion::fresnel(ca, v.eta)) / v.eta.powi(2)
                    }
                }
                let col = |dy| {
                    let q = linear(m, -self.diff(p, f, Q::ZERO, dy, numeric))?;
                    Some(f[0][0] * q.x + f[0][1] * q.y)
                };
                let [s, t] = self.sms.light_axes;
                let d = p[0] - self.x;
                if numeric {
                    stats.evaluations += 4
                }
                let g = d.normalize().dot(col(s)?.cross(col(t)?)).abs() / d.length_squared();
                if !g.is_finite() || g <= 0. {
                    return None;
                }
                stats.success += 1;
                return Some(Root { p, g, transport });
            }
            let d = linear(m, -c)?;
            let mut rate = 1.;
            let mut found = false;
            for _ in 0..cfg.line_search {
                let next = self.step(p, f, d * rate);
                stats.evaluations += 1;
                if self.residual(next, self.axes(next)).length() < c.length() {
                    p = next;
                    found = true;
                    break;
                }
                rate *= 0.5
            }
            if !found {
                return None;
            }
        }
        None
    }
}
