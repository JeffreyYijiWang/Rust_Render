use glam::DVec3 as V;
use serde::Deserialize;
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Optics {
    pub lens_radius: Option<f64>,
    pub distortion: Option<Distortion>,
    pub chromatic_aberration: Option<Chromatic>,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Distortion {
    model: String,
    kc1: f64,
    kc2: f64,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chromatic {
    mode: String,
    ior_rgb: [f64; 3],
    film_distance: f64,
    reference_channel: Option<usize>,
}
impl Distortion {
    pub fn map(&self, r: f64) -> f64 {
        r + self.kc1 * r * r + self.kc2 * r.powi(4)
    }
    fn slope(&self, r: f64) -> f64 {
        1. + 2. * self.kc1 * r + 4. * self.kc2 * r.powi(3)
    }
    fn limit(&self, r: f64) -> Option<f64> {
        let mut hi = r;
        for _ in 0..32 {
            let m = (-self.kc1 / (6. * self.kc2)).sqrt();
            if self.slope(hi) <= 0. || (m < hi && self.slope(m) <= 0.) {
                return None;
            }
            if self.map(hi) >= r && self.map(hi).is_finite() {
                return Some(hi);
            }
            hi *= 1.1;
        }
        None
    }
    pub fn inverse(&self, r: f64, mut hi: f64) -> f64 {
        if r == 0. {
            return 0.;
        }
        let mut x = r;
        let mut lo = 0.;
        for _ in 0..60 {
            let v = self.map(x) - r;
            if v.abs() < 1e-13 {
                return x;
            }
            if v > 0. {
                hi = x
            } else {
                lo = x
            }
            let y = x - v / self.slope(x);
            x = if y > lo && y < hi { y } else { (hi + lo) * 0.5 };
        }
        x
    }
}
impl Optics {
    pub fn advanced(&self) -> bool {
        self.distortion.is_some()
            || self.chromatic_aberration.is_some()
            || self.lens_radius.is_some()
    }
    pub fn parameters(
        &self,
        focus: f64,
        angle: f64,
        aspect: f64,
    ) -> Result<(f64, V, bool), &'static str> {
        if self
            .lens_radius
            .is_some_and(|r| !r.is_finite() || r < 0. || angle != 0.)
        {
            return Err("Use nonnegative lens_radius or defocus_angle, not both");
        }
        let max = aspect.hypot(1.);
        let hi = if let Some(d) = &self.distortion {
            if d.model != "reference" {
                return Err("Expected reference distortion");
            }
            d.limit(max)
                .ok_or("Non-monotone distortion or unreachable image corner")?
        } else {
            max
        };
        let mut ratios = V::ONE;
        let mut stochastic = false;
        if let Some(c) = &self.chromatic_aberration {
            if c.mode == "off" {
                return Ok((hi, ratios, false));
            }
            stochastic = match c.mode.as_str() {
                "three_ray" => false,
                "stochastic" => true,
                _ => return Err("Unknown chromatic mode"),
            };
            let b = c.film_distance;
            let n = c.ior_rgb;
            let j = c.reference_channel.unwrap_or(1);
            if j >= 3 || b <= 0. || !b.is_finite() || n.iter().any(|x| *x <= 1. || !x.is_finite()) {
                return Err("Invalid RGB lens parameters");
            }
            for k in 0..3 {
                if n[k] != n[j] {
                    ratios[k] =
                        1. / (focus * ((1. / b + 1. / focus) * (n[k] - 1.) / (n[j] - 1.) - 1. / b));
                }
            }
            if !ratios.is_finite() || ratios.min_element() <= 0. {
                return Err("Singular or virtual chromatic focus");
            }
        }
        Ok((hi, ratios, stochastic))
    }
}
