//! Single scattering in the two-boundary shop pedestal. Store photon track
//! length per voxel for the point light, then integrate along camera segments.
use super::*;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

pub(super) struct Medium {
    lo: V,
    cell: f64,
    dims: [usize; 3],
    field: Vec<AtomicU32>,
    intensity: V,
    sigma: f64,
    shell: [usize; 2],
    bounds: [U; 2],
}

impl Medium {
    pub(super) fn contains_pixel(&self, x: usize, y: usize, w: usize, h: usize) -> bool {
        let uv = U::new(x as _, y as _);
        let size = U::new(w as _, h as _);
        (uv + U::ONE).cmpge(self.bounds[0] * size).all() && uv.cmple(self.bounds[1] * size).all()
    }
    pub(super) fn boundary(&self, id: usize) -> bool {
        self.shell.contains(&id)
    }

    fn index(&self, p: V) -> Option<usize> {
        let q = (p - self.lo) / self.cell;
        if q.min_element() < 0. {
            return None;
        }
        let [x, y, z] = q.to_array().map(|v| v as usize);
        let [w, h, d] = self.dims;
        (x < w && y < h && z < d).then(|| x + w * (y + h * z))
    }

    fn segment(&self, o: V, d: V, len: f64, deposit: Option<f64>) -> (V, f64) {
        let steps = (2. * len / self.cell).ceil().max(1.) as usize;
        let ds = len / steps as f64;
        let t = (-self.sigma * ds).exp();
        let mut weight = 1.;
        let mut sum = 0.;
        for i in 0..steps {
            if let Some(idx) = self.index(o + d * ((i as f64 + 0.5) * ds)) {
                let slot = &self.field[idx];
                if let Some(power) = deposit {
                    let track = (power * weight * ds * t.sqrt()) as f32;
                    let _ = slot.fetch_update(Relaxed, Relaxed, |old| {
                        Some((f32::from_bits(old) + track).to_bits())
                    });
                } else {
                    sum += weight * (1. - t) * f32::from_bits(slot.load(Relaxed)) as f64;
                }
            }
            weight *= t;
        }
        // Isotropic phase and conversion of radiance from glass to air.
        (
            self.intensity * (sum / (4. * PI * self.cell.powi(3) * 1.504_f64.powi(2))),
            weight,
        )
    }

    pub(super) fn gather(&self, o: V, d: V, len: f64) -> (V, f64) {
        self.segment(o, d, len, None)
    }

    pub(super) fn build(s: &Shop, doc: &Value, a: &Args) -> Result<Self> {
        let objects = doc["objects"].as_array().ok_or("Missing objects")?;
        let find = |name: &str| {
            objects
                .iter()
                .position(|o| {
                    o["flags"]
                        .as_array()
                        .is_some_and(|flags| flags.iter().any(|f| f == name))
                })
                .ok_or("Missing shell boundary")
        };
        let shell = [find("caustic_caster_multi")?, find("caustic_bouncer")?];
        let light = s
            .lights
            .iter()
            .find(|l| l.multi)
            .ok_or("Missing internal point source")?;
        let c = &s.camera;
        let mut lo = V::splat(f64::INFINITY);
        let mut hi = -lo;
        let mut bounds = [U::ONE, U::ZERO];
        for tri in s.f.iter().filter(|f| shell.contains(&f.id)) {
            for v in [tri.a, tri.b, tri.c] {
                lo = lo.min(v.p);
                hi = hi.max(v.p);
                let r = v.p - c.eye;
                let depth = r.dot(c.f);
                if depth <= 0. {
                    return Err("Pedestal crosses camera plane".into());
                }
                let uv = U::new(
                    1. + r.dot(c.r) / (depth * c.r.length_squared()),
                    1. - r.dot(c.u) / (depth * c.u.length_squared()),
                ) * 0.5;
                bounds[0] = bounds[0].min(uv);
                bounds[1] = bounds[1].max(uv);
            }
        }
        let cell = (hi - lo).max_element() / 192.;
        let dims = ((hi - lo) / cell).ceil().to_array().map(|v| v as usize + 2);
        let field = (0..dims.iter().product::<usize>())
            .map(|_| AtomicU32::new(0))
            .collect();
        let medium = Self {
            lo: lo - V::splat(cell),
            cell,
            dims,
            field,
            intensity: light.i,
            sigma: a.sigma_s,
            shell,
            bounds,
        };
        let power = 4. * PI / (a.grid * a.grid) as f64;
        (0..a.grid).into_par_iter().for_each(|row| {
            let mut rng = StdRng::seed_from_u64(a.seed.wrapping_add(row as u64));
            for col in 0..a.grid {
                let uv = (U::new(col as _, row as _) + pair(&mut rng)) / a.grid as f64;
                let z = 1. - 2. * uv.x;
                let xy = U::from_angle(TAU * uv.y) * (1. - z * z).sqrt();
                let incoming = V::new(xy.x, xy.y, z);
                let Some(hit) = s.trace(light.p, incoming, true) else {
                    continue;
                };
                if hit.id != shell[1] {
                    continue;
                }
                let n = s.m[hit.id].normal(hit);
                let Some(mut d) = scatter(-incoming, n, 1. / 1.504) else {
                    continue;
                };
                let mut flux = power * (1. - fresnel(incoming.dot(n).abs(), 1.504));
                let mut o = hit.p;
                for _ in 1..a.max_depth.unwrap_or(10) {
                    let Some(next) = s.trace(o, d, true) else {
                        break;
                    };
                    if !medium.boundary(next.id) {
                        break;
                    }
                    flux *= medium.segment(o, d, next.z, Some(flux)).1;
                    let normal = s.m[next.id].normal(next);
                    flux *= fresnel(d.dot(normal).abs(), 1. / 1.504);
                    if flux < power * 1e-5 {
                        break;
                    }
                    d = d.reflect(normal);
                    o = next.p;
                }
            }
        });
        if !medium.field.iter().any(|v| v.load(Relaxed) > 0) {
            return Err("No light reached the glass volume".into());
        }
        Ok(medium)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uniform_source_and_beer_lambert() {
        let medium = Medium {
            lo: V::ZERO,
            cell: 1.,
            dims: [4, 1, 1],
            field: (0..4).map(|_| AtomicU32::new(1_f32.to_bits())).collect(),
            intensity: V::splat(4. * PI * 1.504_f64.powi(2)),
            sigma: 0.2,
            shell: [0, 1],
            bounds: [U::ZERO, U::ONE],
        };
        let (glow, t) = medium.gather(V::splat(0.25), V::X, 3.);
        assert!((t - (-0.6_f64).exp()).abs() < 1e-12);
        assert!(glow.distance(V::splat(1. - t)) < 1e-12);
        let (outside, _) = medium.gather(V::splat(-1.), V::X, 1.);
        assert_eq!(outside, V::ZERO);
    }
}
