use super::*;
use glam::DMat2;
use render::sms::optics::*;
#[derive(Clone, Copy)]
pub struct Walk<'a> {
    pub s: &'a World,
    pub x: V,
    pub y: V,
    pub half: bool,
    pub offset: Option<U>,
}
#[derive(Clone, Copy)]
pub struct Root {
    pub p: V,
    pub residual: f64,
    pub steps: usize,
}
#[derive(Default, serde::Serialize)]
pub struct Stats {
    pub trials: u64,
    pub repeats: u64,
    pub truncated: u64,
    pub max_retry: u64,
    pub visible: u64,
    pub contributing_roots: u64,
    pub reverse: u64,
    pub iterations: u64,
    pub smooth_failed: u64,
    pub miss: u64,
    pub singular: u64,
    pub limit: u64,
    pub invalid: u64,
    pub occluded: u64,
    pub peak_residual: f64,
}
impl Stats {
    pub fn merge(mut self, b: Self) -> Self {
        self.trials += b.trials;
        self.repeats += b.repeats;
        self.truncated += b.truncated;
        self.max_retry = self.max_retry.max(b.max_retry);
        self.visible += b.visible;
        self.contributing_roots += b.contributing_roots;
        self.reverse += b.reverse;
        self.iterations += b.iterations;
        self.smooth_failed += b.smooth_failed;
        self.miss += b.miss;
        self.singular += b.singular;
        self.limit += b.limit;
        self.invalid += b.invalid;
        self.occluded += b.occluded;
        self.peak_residual = self.peak_residual.max(b.peak_residual);
        self
    }
}
fn deriv(d: V, dd: V) -> V {
    let n = d.normalize();
    (dd - n * n.dot(dd)) / d.length()
}
pub(super) fn optical_diff(a: V, n: V, da: V, dn: V, r: f64) -> V {
    let c = a.dot(n);
    let dc = a.dot(dn) + da.dot(n);
    if r == 1. {
        return 2. * (n * dc + c * dn) - da;
    }
    let ct = (1. - r * r * (1. - c * c)).sqrt().copysign(c);
    (r - r * r * c / ct) * dc * n + (r * c - ct) * dn - r * da
}
impl Walk<'_> {
    pub fn gaussian(self, rng: &mut StdRng, center: bool) -> U {
        let (mean, [xx, yy, xy]) = self.s.moments;
        let a = (xx + 1e-12).sqrt();
        let b = xy / a;
        let c = (yy - b * b).max(0.).sqrt();
        let v = (-2. * (1. - rng.random::<f64>()).ln()).sqrt()
            * U::from_angle(TAU * rng.random::<f64>());
        U::new(a * v.x, b * v.x + c * v.y) + if center { U::ZERO } else { 0.5 * mean }
    }
    pub fn newton(self, start: V, stats: &mut Stats) -> Option<Root> {
        let s = self.s;
        let mut p = s.project(self.x, start).or_else(|| {
            stats.miss += 1;
            None
        })?;
        let mut beta = 1f64;
        for steps in 0..s.max_iter {
            stats.iterations += 1;
            let ng = s.caster.normal(p);
            let t = ng.any_orthonormal_vector();
            let axes = [t, ng.cross(t)];
            let n = s.normal(p, self.offset);
            let a = (self.x - p).normalize();
            let b = (self.y - p).normalize();
            let r = if s.sphere {
                if a.dot(ng) < 0. { s.ior } else { 1. / s.ior }
            } else {
                1.
            };
            let dn = |d: V| {
                if s.map.is_none() && self.offset.is_none() {
                    if s.sphere { d / s.radius } else { V::ZERO }
                } else {
                    let h = 1e-5;
                    (s.normal(p + h * d, self.offset) - s.normal(p - h * d, self.offset)) / (2. * h)
                }
            };
            let (err, cols) = if self.half {
                let raw = a + b / r;
                let h = raw.normalize();
                let k = n.any_orthonormal_vector();
                let base = [k, n.cross(k)];
                let project = |v: V| U::new(v.dot(base[0]), v.dot(base[1]));
                let cols = axes.map(|d| {
                    project(
                        deriv(raw, deriv(self.x - p, -d) + deriv(self.y - p, -d) / r)
                            - h.dot(n) * dn(d),
                    )
                });
                (project(h), cols)
            } else {
                let (incoming, outgoing, pred, ratio, from, to) = if let Some(q) = scatter(a, n, r)
                {
                    (a, b, q, r, self.x, self.y)
                } else if let Some(q) = scatter(b, n, 1. / r) {
                    stats.reverse += 1;
                    (b, a, q, 1. / r, self.y, self.x)
                } else {
                    stats.invalid += 1;
                    return None;
                };
                let frame = chart(outgoing, pred);
                let cols = axes.map(|d| {
                    let dp = optical_diff(incoming, n, deriv(from - p, -d), dn(d), ratio);
                    d_angles(frame, outgoing, deriv(to - p, -d)) - d_angles(frame, pred, dp)
                });
                (residual(frame, outgoing, pred), cols)
            };
            if !err.is_finite() {
                stats.invalid += 1;
                return None;
            }
            if err.length() < s.tol {
                if p.y < 0.
                    || a.dot(ng) * b.dot(ng) * (if s.sphere { -1. } else { 1. }) <= 0.
                    || scatter(b, n, 1. / r).is_none_or(|d| d.distance(a) > s.tol * 8.)
                {
                    stats.invalid += 1;
                    return None;
                }
                if !s.visible(self.x, p) || !s.visible(p, self.y) {
                    stats.occluded += 1;
                    return None;
                }
                stats.peak_residual = stats.peak_residual.max(err.length());
                return Some(Root {
                    p,
                    steps,
                    residual: err.length(),
                });
            }
            let j = DMat2::from_cols(cols[0], cols[1]);
            if !j.is_finite() || j.determinant().abs() < 1e-14 {
                stats.singular += 1;
                return None;
            }
            let delta = j.inverse() * err;
            let proposal = p - beta * (axes[0] * delta.x + axes[1] * delta.y);
            if let Some(q) = s.project(self.x, proposal) {
                p = q;
                beta = (2. * beta).min(1.)
            } else {
                beta *= 0.5
            }
        }
        stats.limit += 1;
        None
    }
    pub fn trial(self, mode: &Mode, g: &mut StdRng, stats: &mut Stats) -> Option<Root> {
        stats.trials += 1;
        let mut p = if mode.mnee {
            self.y
        } else {
            self.s.caster.at(g.random(), g.random())
        };
        if mode.two {
            let first = Walk {
                offset: Some(self.gaussian(g, false)),
                ..self
            };
            p = first
                .newton(p, stats)
                .or_else(|| {
                    stats.smooth_failed += 1;
                    None
                })?
                .p
        }
        let root = self.newton(p, stats)?;
        stats.visible += 1;
        Some(root)
    }
    fn same(self, p: V, q: V) -> bool {
        (1. - (p - self.x).normalize().dot((q - self.x).normalize())).abs() < self.s.unique
    }
    // Push differential incident flux through the solved branch to the horizontal receiver.
    pub fn contribution(self, p: V) -> V {
        let ng = self.s.caster.normal(p);
        let t = ng.any_orthonormal_vector();
        let step = 1e-5;
        let hit = |q: V| {
            let q = if self.s.sphere {
                self.s.center + self.s.radius * (q - self.s.center).normalize()
            } else {
                q
            };
            let d = self.s.outgoing(q, self.y)?;
            (d.y < 0.).then_some(q - d * (q.y / d.y))
        };
        let diff = |v: V| Some((hit(p + step * v)? - hit(p - step * v)?) / (2. * step));
        let (Some(dx), Some(dy)) = (diff(t), diff(ng.cross(t))) else {
            return V::ZERO;
        };
        let jac = dx.cross(dy).length();
        if jac > 1e-12 {
            self.s.flux(p, self.y) / jac
        } else {
            V::ZERO
        }
    }
    pub fn estimate(self, mode: &Mode, g: &mut StdRng, stats: &mut Stats) -> V {
        if mode.pt {
            return self.filtered(g, false, stats);
        }
        if mode.mnee || mode.biased {
            let mut distinct = [V::ZERO; 16];
            let mut count = 0;
            let mut sum = V::ZERO;
            for _ in 0..if mode.mnee { 1 } else { 16 } {
                if let Some(q) = self.trial(mode, g, stats)
                    && !distinct[..count].iter().any(|&p| self.same(p, q.p))
                {
                    distinct[count] = q.p;
                    count += 1;
                    stats.contributing_roots += 1;
                    sum += self.contribution(q.p);
                }
            }
            if mode.mnee && !mode.biased {
                sum += self.filtered(g, true, stats)
            }
            return sum;
        }
        let Some(q) = self.trial(mode, g, stats) else {
            return V::ZERO;
        };
        let value = self.contribution(q.p);
        if value == V::ZERO {
            return value;
        }
        for n in 1..=mode.cap {
            stats.repeats += 1;
            stats.max_retry = stats.max_retry.max(n);
            if self
                .trial(mode, g, stats)
                .is_some_and(|r| self.same(q.p, r.p))
            {
                stats.contributing_roots += 1;
                return value * n as f64;
            }
        }
        stats.truncated += 1;
        V::ZERO
    }
    fn filtered(self, g: &mut StdRng, exclude: bool, stats: &mut Stats) -> V {
        let u = g.random::<f64>();
        let a = U::from_angle(g.random::<f64>() * TAU) * u.sqrt();
        let d = V::new(a.x, (1. - u).sqrt(), a.y);
        let Some(p) = self.s.project(self.x, self.x + d) else {
            return V::ZERO;
        };
        let n = self.s.normal(p, None);
        let r = if self.s.sphere { self.s.ior } else { 1. };
        let Some(w) = scatter(-d, n, r) else {
            return V::ZERO;
        };
        let Some(y) = self.s.light.hit(p, w) else {
            return V::ZERO;
        };
        if !self.s.visible(p, y) || self.s.light.n().dot(w) >= 0. {
            return V::ZERO;
        }
        if exclude
            && (Walk { y, ..self })
                .newton(y, stats)
                .is_some_and(|q| self.same(p, q.p))
        {
            return V::ZERO;
        }
        self.s.le * PI * self.s.tint(p, y) * (r * r)
    }
}
