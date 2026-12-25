//! Projected-area NDFs in a right-handed local frame, normal +Z.
use glam::DVec3 as V;
use serde::Deserialize;
use std::f64::consts::{PI, TAU};
#[derive(Debug, Default, Clone, Copy, serde::Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Distribution {
    #[default]
    Ggx,
    Beckmann,
    BlinnPhong,
    Gtr1,
}
pub fn pow5(x: f64) -> f64 {
    (1. - x.clamp(0., 1.)).powi(5)
}
pub fn fresnel(c: f64, eta: f64) -> f64 {
    if eta == 1. {
        return 0.;
    }
    let c = c.abs().min(1.);
    let t = 1. - (1. - c * c) / (eta * eta);
    if t <= 0. {
        return 1.;
    }
    let t = t.sqrt();
    0.5 * (((c - eta * t) / (c + eta * t)).powi(2) + ((eta * c - t) / (eta * c + t)).powi(2))
}
pub fn schlick(f0: V, c: f64) -> V {
    f0.lerp(V::ONE, pow5(c))
}
pub fn polar(z: f64, phi: f64) -> V {
    let r = (1. - z * z).max(0.).sqrt();
    V::new(r * phi.cos(), r * phi.sin(), z)
}
#[derive(Debug, Clone, Copy)]
pub struct Ndf {
    pub dist: Distribution,
    pub x: f64,
    pub y: f64,
    pub exponent: f64,
    pub visible: bool,
}
impl Ndf {
    pub fn ggx(a: f64, anisotropy: f64, visible: bool) -> Self {
        let aspect = (1. - 0.9 * anisotropy).sqrt();
        Self {
            dist: Distribution::Ggx,
            x: (a / aspect).max(0.001),
            y: (a * aspect).max(0.001),
            exponent: 0.,
            visible,
        }
    }
    pub fn coat(gloss: f64) -> Self {
        let a = 0.1 - 0.099 * gloss;
        Self {
            dist: Distribution::Gtr1,
            x: a,
            y: a,
            exponent: 0.,
            visible: false,
        }
    }
    pub fn d(self, h: V) -> f64 {
        if h.z <= 0. {
            return 0.;
        }
        let z2 = h.z * h.z;
        let q = (h.x / self.x).powi(2) + (h.y / self.y).powi(2);
        let a = self.x * self.y;
        match self.dist {
            Distribution::Ggx => 1. / (PI * a * (q + z2).powi(2)),
            Distribution::Beckmann => {
                if z2 < 1e-24 {
                    0.
                } else {
                    (-q / z2).exp() / (PI * a * z2 * z2)
                }
            }
            Distribution::BlinnPhong => (self.exponent + 2.) * h.z.powf(self.exponent) / (2. * PI),
            Distribution::Gtr1 if a == 1. => 1. / PI,
            Distribution::Gtr1 => (a - 1.) / (PI * a.ln() * (h.x * h.x + h.y * h.y + a * z2)),
        }
    }
    pub fn lambda(self, v: V) -> f64 {
        let t = ((self.x * v.x).powi(2) + (self.y * v.y).powi(2)).sqrt()
            / v.z.abs().max(f64::MIN_POSITIVE);
        if self.dist == Distribution::Beckmann {
            if t <= 0.625 {
                return 0.;
            }
            let a = 1. / t;
            return ((1. - 1.259 * a + 0.396 * a * a) / (3.535 * a + 2.181 * a * a)).max(0.);
        }
        0.5 * ((1. + t * t).sqrt() - 1.)
    }
    pub fn g(self, v: V, l: V, correlated: bool) -> f64 {
        let a = self.lambda(v);
        let b = self.lambda(l);
        if correlated {
            1. / (1. + a + b)
        } else {
            1. / ((1. + a) * (1. + b))
        }
    }
    pub fn pdf(self, v: V, h: V) -> f64 {
        self.d(h)
            * if self.visible {
                v.dot(h).max(0.) / ((1. + self.lambda(v)) * v.z)
            } else {
                h.z.max(0.)
            }
    }
    pub fn sample(self, v: V, u: f64, w: f64) -> V {
        let phi = TAU * w;
        let stretch = V::new(self.x, self.y, 1.);
        if self.visible {
            let vh = (v * stretch).normalize();
            let t1 = V::Z.cross(vh).try_normalize().unwrap_or(V::X);
            let t2 = vh.cross(t1);
            let x = u.sqrt() * phi.cos();
            let s = 0.5 * (1. + vh.z);
            let y = (1. - s) * (1. - x * x).max(0.).sqrt() + s * u.sqrt() * phi.sin();
            let nh = x * t1 + y * t2 + (1. - x * x - y * y).max(0.).sqrt() * vh;
            return (stretch * nh).normalize();
        }
        match self.dist {
            Distribution::BlinnPhong => polar(u.powf(1. / (self.exponent + 2.)), phi),
            Distribution::Gtr1 => {
                let a = self.x * self.y;
                polar(
                    if a == 1. {
                        u.sqrt()
                    } else {
                        ((u * a.ln()).exp_m1() / (a - 1.)).sqrt()
                    },
                    phi,
                )
            }
            _ => {
                let slope = if self.dist == Distribution::Beckmann {
                    -(-u).ln_1p()
                } else {
                    u / (1. - u)
                };
                (stretch * V::new(slope.sqrt() * phi.cos(), slope.sqrt() * phi.sin(), 1.))
                    .normalize()
            }
        }
    }
}
