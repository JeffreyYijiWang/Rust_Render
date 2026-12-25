use super::{Fresnel, Geometry, Model, Strategy, Surface, V, microfacet::*};
use rand::{RngExt, rngs::StdRng};
use std::f64::consts::{PI, TAU};

pub struct Flags;
impl Flags {
    pub const DIFFUSE: u8 = 1;
    pub const GLOSSY: u8 = 2;
    pub const SPECULAR: u8 = 4;
    pub const REFLECTION: u8 = 8;
    pub const TRANSMISSION: u8 = 16;
    pub const DELTA: u8 = 32;
    pub const VOLUME: u8 = 64;
}
#[derive(Debug, Clone, Copy)]
pub struct Sample {
    pub direction: V,
    /// Raw BSDF for continuous events. For a delta event this is the
    /// discrete coefficient divided by its selection probability.
    pub value: V,
    pub pdf: f64,
    pub flags: u8,
    pub eta: f64,
}
#[derive(Debug, Clone, Copy, Default)]
pub struct Components {
    pub diffuse: V,
    pub specular: V,
    pub sheen: V,
    pub coat: V,
    pub subsurface: V,
    pub transmission: V,
    pub d: f64,
    pub f: V,
    pub g: f64,
    pub pdf: f64,
}
impl Components {
    pub fn value(self) -> V {
        self.diffuse + self.specular + self.sheen + self.coat + self.subsurface + self.transmission
    }
}
impl Surface {
    pub fn ambient(self) -> V {
        if self.p.normalized {
            V::ZERO
        } else {
            self.base() * V::from(self.p.ambient) * self.p.ka
        }
    }
    pub fn cosine(self, wi: V) -> f64 {
        if self.p.normalized {
            self.frame.z_axis.dot(wi).abs()
        } else {
            1.
        }
    }
    fn weights(self) -> [f64; 5] {
        let p = self.p;
        if self.model == Model::Lambertian {
            return [1., 0., 0., 0., 0.];
        }
        if matches!(self.model, Model::Phong | Model::BlinnPhong) {
            let d = self.base().max_element() * p.kd;
            let s = p.spec(self.model).max_element() * p.ks;
            let k = if s + d > 0. { s / (d + s) } else { 0. };
            return [1. - k, k, 0., 0., 0.];
        }
        let t = (1. - p.metallic) * p.specular_transmission;
        let d = (1. - p.metallic) * (1. - p.specular_transmission);
        let mut weights = [
            d * (1. - p.diffuse_transmission),
            0.25 + 0.75 * p.metallic,
            0.25 * p.clearcoat,
            t,
            d * p.diffuse_transmission,
        ];
        let sum = weights.iter().sum::<f64>();
        for a in &mut weights {
            *a /= sum;
        }
        weights
    }
    fn mirror(self) -> bool {
        self.model == Model::Pbr && self.p.metallic == 1. && self.p.roughness == 0.
    }
    pub fn evaluate(self, wo: V, wi: V) -> Components {
        let mut out = Components::default();
        let Some(wo) = wo.try_normalize() else {
            return out;
        };
        let Some(wi) = wi.try_normalize() else {
            return out;
        };
        let v = self.frame.transpose() * wo;
        let l = self.frame.transpose() * wi;
        if v.z <= 0. || wo.dot(self.ng) <= 0. || l.z * wi.dot(self.ng) <= 0. || self.mirror() {
            return out;
        }
        let p = self.p;
        let base = self.base();
        let m = self.model;
        let [wd, ws, wc, wt, wb] = self.weights();
        let nl = l.z.abs();
        let nv = v.z;
        let back = l.z < 0.;
        let strategy = match p.sampling {
            Strategy::Cosine => Some(nl / PI),
            Strategy::Uniform => Some(0.5 / PI),
            _ => None,
        };
        let side = if back { wt + wb } else { wd + ws + wc };
        out.pdf = strategy.map_or(if back { wb } else { wd } * nl / PI, |q| q * side);
        if back {
            if m != Model::DisneyBsdf {
                return Components::default();
            }
            out.transmission = base.sqrt()
                * (1. - p.metallic)
                * (1. - p.specular_transmission)
                * p.diffuse_transmission
                / PI;
            if wt == 0. {
                return out;
            }
            let eta = self.eta;
            let mut h = if p.thin {
                v + V::new(l.x, l.y, nl)
            } else {
                v + eta * l
            };
            h = h.normalize_or_zero();
            if h.z < 0. {
                h = -h
            }
            let a = v.dot(h);
            let b = l.dot(h);
            if a <= 0. || (!p.thin && b >= 0.) {
                return out;
            }
            let f = fresnel(a, eta);
            let jac = if p.thin {
                1. / (4. * a)
            } else {
                eta.powi(2) * b.abs() / (a + eta * b).powi(2)
            };
            if !jac.is_finite() {
                return out;
            }
            let factor = if p.thin { 0.25 } else { a * jac / (eta * eta) };
            out.d = self.ndf.d(h);
            out.g = self.ndf.g(v, l, true);
            out.f = V::splat(f);
            out.transmission += base.sqrt()
                * (1. - p.metallic)
                * p.specular_transmission
                * (1. - f)
                * out.d
                * out.g
                * factor
                / (nv * nl);
            if strategy.is_none() {
                out.pdf += wt * self.ndf.pdf(v, h) * jac;
            }
            return out;
        }
        if m == Model::Lambertian {
            out.diffuse = base / PI;
            return out;
        }
        let h = (v + l).normalize_or_zero();
        let vh = v.dot(h).clamp(0., 1.);
        if vh <= 0. {
            return Components::default();
        }
        let spec = p.spec(m);
        let r = V::new(-v.x, -v.y, v.z).dot(l).max(0.);
        if m == Model::Phong {
            let power = r.powf(p.shininess);
            if strategy.is_none() {
                out.pdf += ws * (p.shininess + 1.) * power / TAU;
            }
            out.diffuse = base * p.kd * if p.normalized { 1. / PI } else { nl };
            out.specular = spec
                * p.ks
                * power
                * if p.normalized {
                    (p.shininess + 2.) / TAU
                } else {
                    1.
                };
            return out;
        }
        let coat = Ndf::coat(p.clearcoat_gloss);
        if strategy.is_none() {
            out.pdf += (ws * self.ndf.pdf(v, h) + wc * coat.pdf(v, h)) / (4. * vh);
        }
        if !p.normalized {
            out.diffuse = p.kd * base * nl;
            out.specular = p.ks * spec * h.z.powf(p.shininess);
            return out;
        }
        out.d = self.ndf.d(h);
        let tint = base.dot(V::new(0.3, 0.6, 0.1));
        let tint = if tint > 0. { base / tint } else { V::ONE };
        let f0 = match m {
            Model::BlinnPhong => spec * p.ks,
            Model::Disney => 0.08 * spec * V::ONE.lerp(tint, p.specular_tint),
            Model::DisneyBsdf => {
                V::splat(((p.ior - 1.) / (p.ior + 1.)).powi(2)) * V::ONE.lerp(tint, p.specular_tint)
            }
            _ => spec,
        };
        let dielectric = if m == Model::DisneyBsdf || p.fresnel == Fresnel::Exact {
            V::splat(fresnel(vh, self.eta))
        } else {
            schlick(f0, vh)
        };
        out.f = dielectric.lerp(schlick(base, vh), p.metallic);
        out.g = if m == Model::Disney && p.geometry == Geometry::DisneyLegacy {
            Ndf::ggx((0.5 + 0.5 * p.roughness).powi(2), 0., false).g(v, l, false)
        } else {
            self.ndf.g(
                v,
                l,
                m != Model::Disney && p.geometry == Geometry::SmithCorrelated,
            )
        };
        out.specular = out.f * (out.d * out.g / (4. * nv * nl));
        if matches!(m, Model::BlinnPhong | Model::Pbr) {
            let loss = |x| {
                if p.fresnel == Fresnel::Exact {
                    V::splat(1. - fresnel(x, self.eta))
                } else {
                    V::ONE - schlick(f0, x)
                }
            };
            out.diffuse = base * p.kd * (1. - p.metallic) * loss(nl) * loss(nv) / PI;
            return out;
        }
        let fl = pow5(nl);
        let fv = pow5(nv);
        let retro = p.roughness * vh * vh;
        let blend = |x: f64| (1. + (x - 1.) * fl) * (1. + (x - 1.) * fv);
        let fd = blend(0.5 + 2. * retro);
        let ss = 1.25 * (blend(retro) * (1. / (nl + nv) - 0.5) + 0.5);
        let k = (1. - p.metallic) * (1. - p.specular_transmission);
        out.diffuse = base * k * (1. - p.diffuse_transmission) * (1. - p.subsurface) * fd / PI;
        out.subsurface = base * k * (1. - p.diffuse_transmission) * p.subsurface * ss / PI;
        out.sheen = V::ONE.lerp(tint, p.sheen_tint) * k * p.sheen * pow5(vh);
        let gc = Ndf::ggx(0.25, 0., false).g(v, l, false);
        out.coat = V::splat(
            0.25 * p.clearcoat * coat.d(h) * (0.04 + 0.96 * pow5(vh)) * gc / (4. * nv * nl),
        );
        out
    }
    pub fn pdf(self, wo: V, wi: V) -> f64 {
        self.evaluate(wo, wi).pdf
    }
    pub fn sample(self, wo: V, rng: &mut StdRng) -> Option<Sample> {
        let wo = wo.try_normalize()?;
        let v = self.frame.transpose() * wo;
        if v.z <= 0. || wo.dot(self.ng) <= 0. {
            return None;
        }
        if self.mirror() {
            let direction = (-wo).reflect(self.frame.z_axis);
            return (direction.dot(self.ng) > 0.).then_some(Sample {
                direction,
                value: schlick(self.base(), v.z),
                pdf: 1.,
                eta: 1.,
                flags: Flags::REFLECTION | Flags::DELTA | Flags::SPECULAR,
            });
        }
        let p = self.p;
        let weights = self.weights();
        let mut choice = rng.random::<f64>();
        let mut k = 0;
        while k < 4 && choice >= weights[k] {
            choice -= weights[k];
            k += 1;
        }
        let (u, w) = (rng.random::<f64>(), rng.random::<f64>());
        let back = k >= 3;
        let dir = if k == 0 || k == 4 || matches!(p.sampling, Strategy::Uniform | Strategy::Cosine)
        {
            polar(
                if p.sampling == Strategy::Uniform {
                    u
                } else {
                    u.sqrt()
                } * if back { -1. } else { 1. },
                TAU * w,
            )
        } else if self.model == Model::Phong {
            let r = V::new(-v.x, -v.y, v.z);
            super::basis(r, V::X, 0.) * polar(u.powf(1. / (p.shininess + 1.)), TAU * w)
        } else {
            let ndf = if k == 2 {
                Ndf::coat(p.clearcoat_gloss)
            } else {
                self.ndf
            };
            let h = ndf.sample(v, u, w);
            if v.dot(h) <= 0. {
                return None;
            }
            if k == 3 && !p.thin {
                (-v).refract(h, 1. / self.eta)
            } else {
                let mut l = (-v).reflect(h);
                if back {
                    l.z = -l.z;
                }
                l
            }
        };
        if dir.z == 0. || (dir.z < 0.) != back {
            return None;
        }
        let direction = (self.frame * dir).try_normalize()?;
        let eval = self.evaluate(wo, direction);
        if eval.pdf <= 0. || !eval.pdf.is_finite() || !eval.value().is_finite() {
            return None;
        }
        Some(Sample {
            direction,
            value: eval.value(),
            pdf: eval.pdf,
            eta: if back && !p.thin { self.eta } else { 1. },
            flags: if back {
                Flags::TRANSMISSION
            } else {
                Flags::REFLECTION
            } | if k == 0 || k == 4 {
                Flags::DIFFUSE
            } else {
                Flags::GLOSSY
            },
        })
    }
}
