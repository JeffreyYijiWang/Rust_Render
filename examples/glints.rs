//! Pinhole reference. Axis-aligned plane and emitter, no occluders.
use glam::{DMat2, DVec2 as U, DVec3 as V};
use rand::{RngExt, SeedableRng, rngs::StdRng};
use serde::Deserialize;
use std::f64::consts::TAU;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Setup {
    width: u32,
    extent: f64,
    eye_z: f64,
    light_z: f64,
    light_width: f64,
    cycles: f64,
    slope: f64,
    draws: usize,
    quadrature: usize,
    seed: u64,
}
impl Setup {
    fn trace(&self, p: U) -> Option<(U, DMat2)> {
        let k = TAU * self.cycles / self.extent;
        let slope = U::new((p.x * k).sin(), (p.y * k).sin()) * self.slope;
        let m = slope.extend(1.);
        let n = m.normalize();
        let d = p.extend(-self.eye_z);
        let b = d.reflect(n);
        if b.z <= 1e-9 {
            return None;
        }
        let t = self.light_z / b.z;
        let col = |v: V| {
            let dm = v * (k * self.slope * (k * p.dot(v.truncate())).cos());
            let dn = (dm - n * dm.dot(n)) / m.length();
            let db = v - 2. * ((v.dot(n) + d.dot(dn)) * n + d.dot(n) * dn);
            (v + t * (db - b * (db.z / b.z))).truncate()
        };
        Some((p + t * b.truncate(), DMat2::from_cols(col(V::X), col(V::Y))))
    }
    fn solve(&self, mut p: U, y: U, lo: U, size: f64) -> Option<(U, f64)> {
        for _ in 0..24 {
            let (q, j) = self.trace(p)?;
            let det = j.determinant().abs();
            if !det.is_finite() || det <= 1e-12 {
                return None;
            }
            if q.distance(y) < 1e-9 {
                return Some((p, self.light_width.powi(2) / (size * size * det)));
            }
            let step = j.inverse() * (q - y);
            let mut rate = 1.;
            let mut ok = false;
            for _ in 0..12 {
                let a = p - rate * step;
                if a.cmpge(lo).all()
                    && a.cmplt(lo + U::splat(size)).all()
                    && self
                        .trace(a)
                        .is_some_and(|(r, _)| r.distance(y) < q.distance(y))
                {
                    p = a;
                    ok = true;
                    break;
                }
                rate *= 0.5;
            }
            if !ok {
                return None;
            }
        }
        None
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let s: Setup = serde_json::from_str(&std::fs::read_to_string(
        std::env::args().nth(1).ok_or("provide glint fixture")?,
    )?)?;
    assert!(
        s.width > 0
            && s.draws > 0
            && s.quadrature > 0
            && s.eye_z > 0.
            && s.light_z > 0.
            && s.extent > 0.
            && s.light_width > 0.
    );
    let mut r = StdRng::seed_from_u64(s.seed);
    let mut im = image::GrayImage::new(s.width * 2, s.width);
    let mut total = [0.; 3];
    let size = s.extent / s.width as f64;
    for i in 0..s.width {
        for j in 0..s.width {
            let lo = size * U::new(i as f64, j as f64) - U::splat(s.extent / 2.);
            let mut mean = 0.;
            for _ in 0..s.draws {
                let y = U::new(r.random::<f64>() - 0.5, r.random::<f64>() - 0.5) * s.light_width;
                let mut trial = || s.solve(lo + size * U::new(r.random(), r.random()), y, lo, size);
                if let Some((root, w)) = trial() {
                    let mut n = 1;
                    while !trial().is_some_and(|(p, _)| p.distance(root) < 1e-7 * size) {
                        n += 1
                    }
                    mean += w * n as f64;
                }
            }
            mean /= s.draws as f64;
            let mut hits = 0;
            for a in 0..s.quadrature {
                for b in 0..s.quadrature {
                    let p =
                        lo + size * U::new(a as f64 + 0.5, b as f64 + 0.5) / s.quadrature as f64;
                    if s.trace(p)
                        .is_some_and(|(y, _)| y.abs().max_element() < s.light_width * 0.5)
                    {
                        hits += 1
                    }
                }
            }
            let refval = hits as f64 / s.quadrature.pow(2) as f64;
            total[0] += mean;
            total[1] += refval;
            total[2] += (mean - refval).powi(2);
            for (o, v) in [(0, mean), (s.width, refval)] {
                im.put_pixel(i + o, j, image::Luma([(255. * v.sqrt()) as u8]))
            }
        }
    }
    let n = s.width.pow(2) as f64;
    println!(
        "SMS {} dense {} RMSE {}",
        total[0] / n,
        total[1] / n,
        (total[2] / n).sqrt()
    );
    im.save("benchmarks/transport/glints.png")?;
    Ok(())
}
