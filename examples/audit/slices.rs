use super::{Result, oracle};
use glam::DVec3 as V;
use render::brdf::Surface;
use std::{f64::consts::FRAC_PI_2 as H, fs, io::Write, path::Path};
pub const NAMES: [&str; 8] = [
    "total",
    "diffuse",
    "sheen",
    "primary",
    "coat",
    "D",
    "F",
    "visibility",
];
pub fn angles(x: usize, y: usize, n: usize) -> (f64, f64) {
    (
        (x as f64 + 0.5) / n as f64 * H,
        (1. - (y as f64 + 0.5) / n as f64) * H,
    )
}
pub fn pair(h: f64, d: f64, ph: f64, pd: f64) -> (V, V) {
    let (s, c) = h.sin_cos();
    let (a, b) = ph.sin_cos();
    let m = V::new(s * b, s * a, c) * d.cos();
    let t = (V::new(c * b, c * a, -s) * pd.cos() + V::new(-a, b, 0.) * pd.sin()) * d.sin();
    (m - t, m + t)
}
pub fn production(s: Surface, v: V, l: V) -> [V; 8] {
    let e = s.evaluate(v, l);
    let den = 4. * v.dot(s.frame.z_axis) * l.dot(s.frame.z_axis);
    [
        e.value(),
        e.diffuse + e.subsurface,
        e.sheen,
        e.specular,
        e.coat,
        V::splat(e.d),
        e.f,
        V::splat(if den > 0. { e.g / den } else { 0. }),
    ]
}
pub fn compare(s: Surface, v: V, l: V) -> [V; 8] {
    let t = s.frame.transpose();
    if v.dot(s.ng) <= 0. || l.dot(s.ng) <= 0. {
        return [V::ZERO; 8];
    }
    oracle::reference(s.p, t * v, t * l)
}
pub fn write(path: &Path, n: usize, a: &[V]) -> Result<()> {
    let mut f = std::io::BufWriter::new(fs::File::create(path.with_extension("pfm"))?);
    write!(f, "PF\n{n} {n}\n-1.0\n")?;
    for row in a.chunks_exact(n).rev() {
        for v in row {
            for x in v.to_array() {
                let t = x as f32;
                if !t.is_finite() {
                    return Err("Nonfinite PFM pixel".into());
                }
                f.write_all(&t.to_le_bytes())?
            }
        }
    }
    f.flush()?;
    image::RgbImage::from_fn(n as _, n as _, |x, y| {
        image::Rgb(a[y as usize * n + x as usize].to_array().map(|x| {
            let v = x.clamp(0., 1.);
            (255.
                * if v <= 0.0031308 {
                    12.92 * v
                } else {
                    1.055 * v.powf(1. / 2.4) - 0.055
                })
            .round() as u8
        }))
    })
    .save(path.with_extension("png"))?;
    Ok(())
}
pub fn read(path: &Path, n: usize) -> Result<Vec<V>> {
    let bytes = fs::read(path.with_extension("pfm"))?;
    let head = format!("PF\n{n} {n}\n-1.0\n");
    let a = bytes
        .strip_prefix(head.as_bytes())
        .ok_or("PFM header or grid mismatch")?;
    if a.len() != 12 * n * n {
        return Err("PFM length mismatch".into());
    }
    Ok(a.chunks_exact(12 * n)
        .rev()
        .flat_map(|row| {
            row.chunks_exact(12).map(|p| {
                V::from(std::array::from_fn::<_, 3, _>(|i| {
                    f32::from_le_bytes(p[4 * i..4 * i + 4].try_into().unwrap()) as f64
                }))
            })
        })
        .collect())
}
#[cfg(test)]
mod tests {
    use super::*;
    use render::brdf::{Model, Params};
    #[test]
    fn geometry() {
        let (h, d) = angles(0, 0, 128);
        assert!(h < 0.01 && d > 1.56);
        for (a, b) in [(0., 0.), (0.3, 0.), (0., 0.8), (0.3, 1.2)] {
            let (v, l) = pair(a, b, 0., H);
            assert!((v.length() - 1.).abs() < 1e-12 && (l.length() - 1.).abs() < 1e-12);
            let m = (v + l).normalize();
            assert!(m.distance(V::new(a.sin(), 0., a.cos())) < 1e-12);
            assert!((m.dot(v) - b.cos()).abs() < 1e-12 && (m.dot(l) - b.cos()).abs() < 1e-12);
            assert!((v.z - a.cos() * b.cos()).abs() < 1e-12 && (v.z - l.z).abs() < 1e-12);
            let s = Surface::new(Model::Lambertian, Params::default(), V::Z, true);
            assert!(production(s, v, l)[0].distance(s.base() / std::f64::consts::PI) < 1e-12)
        }
        assert!(pair(1., 1., 0., 0.).1.z < 0.);
        let f = |x, y| {
            let (a, b) = angles(x, y, 64);
            let (v, l) = pair(a, b, 0., H);
            production(
                Surface::new(Model::Disney, Params::default(), V::Z, true),
                v,
                l,
            )[0]
        };
        assert!(f(0, 49).distance(f(49, 0)) > 0.1 && f(0, 49).distance(f(0, 14)) > 0.1)
    }
    #[test]
    fn hdr() {
        let p = Path::new("target/audit-roundtrip");
        let a = [V::X * 12., V::Y, V::Z, V::ZERO];
        write(p, 2, &a).unwrap();
        let b = fs::read(p.with_extension("pfm")).unwrap();
        write(p, 2, &a).unwrap();
        assert_eq!(b, fs::read(p.with_extension("pfm")).unwrap());
        assert_eq!(read(p, 2).unwrap(), a);
        assert!(read(p, 3).is_err())
    }
}
