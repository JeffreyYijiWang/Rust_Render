//! Homogeneous photon-beam diffusion in optical distance units.
use crate::{
    hittable::{HitRecord, Interval},
    materials::Material,
    parser::Scene,
    ray::Ray,
};
use glam::DVec3 as V;
use rand::{RngExt, rngs::StdRng};
use std::f64::consts::{PI, TAU};
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    method: String,
    sigma_a: [f64; 3],
    sigma_s: [f64; 3],
    g: f64,
    eta: f64,
    distance_scale: f64,
}
pub fn fresnel(c: f64, eta: f64) -> f64 {
    let c = c.abs().min(1.);
    let t = 1. - (1. - c * c) / (eta * eta);
    if t <= 0. {
        return 1.;
    }
    let t = t.sqrt();
    0.5 * (((eta * c - t) / (eta * c + t)).powi(2) + ((c - eta * t) / (c + eta * t)).powi(2))
}
fn moment(eta: f64, k: i32) -> f64 {
    (0..512)
        .map(|i| {
            let x = (i as f64 + 0.5) / 512.;
            x.powi(k) * fresnel(x, eta)
        })
        .sum::<f64>()
        / 512.
}
#[derive(Debug)]
struct Profile {
    r: Vec<f64>,
    sr: Vec<f64>,
    cdf: Vec<f64>,
}
impl Profile {
    fn new(rho: f64, g: f64, eta: f64) -> Self {
        let a = 1. - rho;
        let s = rho * (1. - g);
        let t = a + s;
        let d = (2. * a + s) / (3. * t * t);
        let tr = (a / d).sqrt();
        let p = 1. - 2. * moment(1. / eta, 1);
        let e = 3. * moment(1. / eta, 2);
        let ze = -2. * d * (1. + e) / p;
        let mut r = vec![0.];
        let mut sr = vec![0.];
        let mut cdf = vec![0.];
        for j in 1..=128 {
            let x = 0.0001 * 1.13_f64.powi(j - 1);
            let crit = x * (eta * eta - 1.).sqrt();
            let mut sum = 0.;
            for i in 0..96 {
                let tau = -((i as f64 + 0.5) / 96.).ln();
                let z = crit + tau;
                let l = x.hypot(z);
                let c = z / l;
                let phase = (1. - g * g) / (1. + g * g + 2. * g * c).powf(1.5);
                let single =
                    rho * (-l - crit).exp() * phase * c * (1. - fresnel(c, 1. / eta)) / (l * l);
                let z = tau / t;
                let zv = 2. * ze - z;
                let l = x.hypot(z);
                let v = x.hypot(zv);
                let kernel = |q: f64| (-tr * q).exp() / q;
                let flux = |q: f64, b: f64| b * (1. + q * tr) * kernel(q) / (q * q);
                let fluence = (kernel(l) - kernel(v)) / d;
                let multi = (1. - (-2. * t * (l + z)).exp())
                    * (s / t).powi(2)
                    * (0.25 * p * fluence + 0.5 * (1. - e) * (flux(l, z) - flux(v, zv)));
                sum += single + multi;
            }
            let y = (sum / (96. * 4. * PI)).max(0.);
            if j == 1 {
                sr[0] = y
            }
            // Piecewise constant area density on each annulus.
            let k = r.len() - 1;
            let avg = (sr[k] + y) * 0.5;
            cdf.push(cdf[k] + PI * (x * x - r[k] * r[k]) * avg);
            sr.push(y);
            r.push(x);
        }
        Self { r, sr, cdf }
    }
    fn mass(&self) -> f64 {
        *self.cdf.last().unwrap()
    }
    fn at(&self, x: f64) -> f64 {
        let k = self.r.partition_point(|&a| a <= x);
        if k == 0 || k == self.r.len() {
            0.
        } else {
            (self.sr[k - 1] + self.sr[k]) * 0.5
        }
    }
    fn draw(&self, u: f64) -> Option<f64> {
        let v = u * self.mass();
        let k = self.cdf.partition_point(|&a| a <= v);
        if k >= self.r.len() {
            return None;
        }
        let f = (v - self.cdf[k - 1]) / (self.cdf[k] - self.cdf[k - 1]);
        Some(((1. - f) * self.r[k - 1].powi(2) + f * self.r[k].powi(2)).sqrt())
    }
}
#[derive(Debug)]
pub struct Wax {
    pub eta: f64,
    t: V,
    profile: [Profile; 3],
    norm: f64,
}
impl Material for Wax {
    fn wax(&self) -> Option<&Wax> {
        Some(self)
    }
}
impl Wax {
    pub fn new(c: Config) -> Result<Self, &'static str> {
        let a = V::from(c.sigma_a) / c.distance_scale;
        let s = V::from(c.sigma_s) / c.distance_scale;
        let t = a + s;
        if c.method != "photon_beam_diffusion"
            || c.distance_scale <= 0.
            || !c.distance_scale.is_finite()
            || !t.is_finite()
            || a.min_element() < 0.
            || s.min_element() < 0.
            || c.g.abs() >= 1.
            || !(1.0..=3.).contains(&c.eta)
        {
            return Err("Invalid photon beam coefficients");
        }
        let profile = std::array::from_fn(|k| {
            Profile::new(if t[k] > 0. { s[k] / t[k] } else { 0. }, c.g, c.eta)
        });
        Ok(Self {
            eta: c.eta,
            t,
            profile,
            norm: 1. - 2. * moment(c.eta, 1),
        })
    }
    pub fn angular(&self, c: f64) -> f64 {
        (1. - fresnel(c, self.eta)) / self.norm
    }
    pub fn exit<'s>(
        &self,
        scene: &'s Scene,
        h: &HitRecord,
        time: f64,
        rng: &mut StdRng,
    ) -> Option<(HitRecord<'s>, V)> {
        let id = h.object?;
        let k = rng.random_range(0..3usize);
        let radius = self.profile[k].draw(rng.random())? / self.t[k];
        let u = h.normal.any_orthonormal_vector();
        let axes = [u, h.normal.cross(u), h.normal];
        let probs = [0.25, 0.25, 0.5];
        let i = rng.random_range(0..4usize).min(2);
        let (sn, cs) = (TAU * rng.random::<f64>()).sin_cos();
        let b = h.p + radius * (axes[(i + 1) % 3] * sn + axes[(i + 2) % 3] * cs);
        let max = *self.profile[k].r.last()? / self.t[k];
        let half = (max * max - radius * radius).sqrt();
        let ray = Ray::new(b - half * axes[i], axes[i], time);
        let mut interval = Interval {
            min: 0.,
            max: 2. * half,
        };
        let mut chosen = None;
        let mut count = 0u32;
        while let Some(mut q) = scene.hit(&ray, interval, rng) {
            if q.t <= interval.min {
                return None;
            }
            interval.min = q.t.next_up();
            if q.object != Some(id) {
                continue;
            }
            count += 1;
            if rng.random_range(0..count) == 0 {
                if !q.front_face {
                    q.normal = -q.normal;
                    q.front_face = true
                }
                chosen = Some(q);
            }
        }
        let q = chosen?;
        let delta = q.p - h.p;
        let mut pdf = 0.;
        let mut sr = V::ZERO;
        for k in 0..3 {
            let pr = &self.profile[k];
            let t = self.t[k];
            if pr.mass() == 0. || delta.length() * t >= *pr.r.last()? {
                continue;
            }
            sr[k] = pr.at(delta.length() * t) * t * t;
            for j in 0..3 {
                let r = delta.cross(axes[j]).length();
                pdf += probs[j] * axes[j].dot(q.normal).abs() * pr.at(r * t) * t * t
                    / (3. * pr.mass());
            }
        }
        if pdf <= 0. {
            return None;
        }
        Some((q, sr * (count as f64 / pdf)))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_mass() {
        let p = Profile::new(0.97, 0.3, 1.3);
        assert!(p.mass() > 0. && p.mass() < 1.);
        assert!(p.cdf.windows(2).all(|w| w[1] >= w[0]));
        assert!(p.sr.iter().all(|x| x.is_finite() && *x >= 0.));
        let sum: f64 =
            p.r.windows(2)
                .map(|w| PI * (w[1] * w[1] - w[0] * w[0]) * p.at((w[0] + w[1]) * 0.5))
                .sum();
        assert!((sum - p.mass()).abs() < 1e-10);
        for k in 1..100 {
            let f = k as f64 / 100.;
            let r = p.draw(f).unwrap();
            let i = p.r.partition_point(|x| *x <= r);
            let v = p.cdf[i - 1] + PI * (r * r - p.r[i - 1].powi(2)) * p.at(r);
            assert!((v / p.mass() - f).abs() < 1e-10)
        }
        assert!(Profile::new(0., 0., 1.3).draw(0.3).is_none());
    }
}
