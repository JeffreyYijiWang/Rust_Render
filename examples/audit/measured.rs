//! Orthographic sphere, direct HDR illumination. Reuse angular quadrature for all materials.
use super::*;
use glam::Vec3;
use rayon::prelude::*;
use render::environment::Environment;
const N: usize = 90 * 90 * 180;
pub const SPP: usize = 1024;
const ALPHA: [f64; 3] = [0.006, 0.055, 0.3];
pub struct Tap {
    weight: Vec3,
    h: f32,
    d: f32,
    p: f32,
}

fn coords(n: V, view: V, light: V) -> (f64, f64, f64) {
    let h = (view + light).normalize();
    let y = n
        .cross(h)
        .try_normalize()
        .unwrap_or_else(|| h.any_orthonormal_vector());
    let x = y.cross(h);
    (
        n.dot(h).clamp(0., 1.).acos(),
        view.dot(h).clamp(0., 1.).acos(),
        view.dot(y).atan2(view.dot(x)).rem_euclid(PI),
    )
}
pub fn plan(scene: &Path, size: usize) -> Result<Vec<Vec<Tap>>> {
    if size > 256 {
        return Err("Use up to 256 pixels for the shared MERL quadrature".into());
    }
    let doc: Value = serde_json::from_slice(&fs::read(scene)?)?;
    let env = Environment::load(
        serde_json::from_value(doc["environment"].clone())?,
        scene.parent().unwrap(),
    )?;
    Ok(quadrature(size, |l| env.eval(l)))
}
fn quadrature(size: usize, radiance: impl Fn(V) -> V + Sync) -> Vec<Vec<Tap>> {
    (0..size * size)
        .into_par_iter()
        .map(|i| {
            let mut taps = Vec::with_capacity(SPP);
            let t = |k: usize| (2. * (k as f64 + 0.5) / size as f64 - 1.) * 1.04;
            let x = t(i % size);
            let y = -t(i / size);
            if x * x + y * y >= 1. {
                return vec![];
            }
            let n = V::new(x, y, (1. - x * x - y * y).sqrt());
            let a = V::Y.cross(n).normalize();
            let b = n.cross(a);
            let view = V::Z;
            for k in 0..SPP {
                let u = ((k / 4) as f64 + 0.5) / (SPP / 4) as f64;
                let v = ((k / 4) as u32).reverse_bits() as f64 / 4294967296.;
                let (s, c) = ((v + 0.61803398875 * (k % 4) as f64) * 2. * PI).sin_cos();
                let axis = a * c + b * s;
                let l = if k % 4 == 0 {
                    n * (1. - u).sqrt() + axis * u.sqrt()
                } else {
                    let h = (n + axis * ALPHA[k % 4 - 1] * (u / (1. - u)).sqrt()).normalize();
                    (-view).reflect(h)
                };
                let nl = n.dot(l);
                if nl <= 0. {
                    continue;
                }
                let h = (view + l).normalize();
                let nh = n.dot(h);
                let pdf = (nl / PI
                    + ALPHA
                        .iter()
                        .map(|a| {
                            a * a * nh / (4. * PI * h.z * (1. + (a * a - 1.) * nh * nh).powi(2))
                        })
                        .sum::<f64>())
                    * 0.25;
                let (th, td, p) = coords(n, view, l);
                let weight = (radiance(l) * (nl / (pdf * SPP as f64))).as_vec3();
                taps.push(Tap {
                    weight,
                    h: ((th / FRAC_PI_2).sqrt() * 90.).min(89.) as f32,
                    d: td.to_degrees().min(89.) as f32,
                    p: p.to_degrees() as f32,
                });
            }
            taps
        })
        .collect()
}
#[test]
fn lambertian_white_environment() {
    for taps in quadrature(17, |_| V::ONE).iter().filter(|v| !v.is_empty()) {
        let energy = taps.iter().map(|t| t.weight.x as f64).sum::<f64>() / PI;
        assert!((energy - 1.).abs() < 0.025, "{energy}");
    }
}
fn interp(data: &[Vec3], tap: &Tap) -> Vec3 {
    let i = tap.h as usize;
    let j = tap.d as usize;
    let p = tap.p as usize % 180;
    let phi = |q: usize| data[q + p].lerp(data[q + (p + 1) % 180], tap.p.fract());
    let diff = |a: usize| phi(a + j * 180).lerp(phi(a + (j + 1).min(89) * 180), tap.d.fract());
    diff(i * 16200).lerp(diff((i + 1).min(89) * 16200), tap.h.fract())
}
pub fn integrate(bytes: &[u8], plan: &[Vec<Tap>]) -> Vec<V> {
    let read = |i: usize| {
        let p = 12 + i * 8;
        f64::from_le_bytes(bytes[p..p + 8].try_into().unwrap()) as f32
    };
    let data: Vec<_> = (0..N)
        .map(|i| Vec3::new(read(i), read(i + N) * 1.15, read(i + 2 * N) * 1.66) / 1500.)
        .collect();
    plan.par_iter()
        .map(|taps| {
            if taps.is_empty() {
                return V::splat(0.3);
            }
            taps.iter()
                .map(|t| t.weight * interp(&data, t).max(Vec3::ZERO))
                .sum::<Vec3>()
                .as_dvec3()
        })
        .collect()
}
#[test]
fn roundtrip() {
    for p in [0.2, 1.57, 2.9] {
        let (v, l) = pair(0.42, 0.51, 0., p);
        let (h, d, q) = coords(V::Z, v, l);
        assert!((h - 0.42).abs() + (d - 0.51).abs() + (q - p).abs() < 1e-10)
    }
}
