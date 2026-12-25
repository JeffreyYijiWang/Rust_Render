//! Classic MERL 90x90x180 binary layout. Preserve signed measured values.
use super::*;
use std::f64::consts::PI;
#[cfg(test)]
#[test]
fn merl_nodes_and_interpolation() {
    let mut data = vec![0u8; 12 + 90 * 90 * 180 * 24];
    for c in 0..3 {
        for (j, t) in [(89, 1000_f64), (90, 2000_f64)] {
            let i = 12 + 8 * (c * 90 * 90 * 180 + 45 * 90 * 180 + 45 * 180 + j);
            data[i..i + 8].copy_from_slice(&t.to_le_bytes());
        }
    }
    for phi in [89.5, 269.5] {
        let v = sample(&data, PI / 8., PI / 4., phi * PI / 180.);
        assert!(v.distance(V::new(1., 1.15, 1.66)) < 1e-10)
    }
}
fn sample(bytes: &[u8], h: f64, d: f64, phi: f64) -> V {
    let coords = [
        (h / FRAC_PI_2).sqrt() * 90.,
        d / FRAC_PI_2 * 90.,
        phi.rem_euclid(PI) * 180. / PI,
    ];
    let mut sum = V::ZERO;
    for corner in 0..8 {
        let mut weight = 1.;
        let mut idx = 0;
        for (k, x) in coords.iter().enumerate() {
            let hi = (corner >> k) & 1;
            weight *= if hi == 1 { x.fract() } else { 1. - x.fract() };
            let j = x.floor() as usize + hi;
            idx = if k == 2 {
                idx * 180 + j % 180
            } else {
                idx * 90 + j.min(89)
            };
        }
        for ch in 0..3 {
            let off = 12 + 8 * (idx + ch * 90 * 90 * 180);
            sum[ch] += weight
                * f64::from_le_bytes(bytes[off..off + 8].try_into().unwrap())
                * [1., 1.15, 1.66][ch]
                / 1500.;
        }
    }
    sum
}
#[path = "measured.rs"]
mod measured;
pub fn export(
    path: &Path,
    out: &Path,
    n: usize,
    rows: &mut Vec<Value>,
    lighting: Option<&Path>,
) -> Result<()> {
    let plan = lighting.map(|scene| measured::plan(scene, n)).transpose()?;
    let mut curves = std::io::BufWriter::new(fs::File::create(out.join("merl.csv"))?);
    writeln!(curves, "material,theta_d,r,g,b")?;
    let mut files = fs::read_dir(path)?
        .map(|x| x.map(|e| e.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    files.sort();
    for file in files
        .into_iter()
        .filter(|p| p.extension().is_some_and(|x| x == "binary"))
    {
        let data = fs::read(&file)?;
        if data.len() != 12 + 90 * 90 * 180 * 24
            || data[..12] != [90, 0, 0, 0, 90, 0, 0, 0, 180, 0, 0, 0]
        {
            return Err(format!("Invalid MERL dimensions {}", file.display()).into());
        }
        let folder = format!("c{:04}", rows.len());
        let dir = out.join(&folder);
        fs::create_dir_all(&dir)?;
        let pixels = (0..n * n)
            .map(|i| {
                let (h, d) = angles(i % n, i / n, n);
                sample(&data, h, d, FRAC_PI_2)
            })
            .collect::<Vec<_>>();
        write(&dir.join("total"), n, &pixels)?;
        let name = file.file_stem().unwrap().to_string_lossy();
        for angle in 0..90 {
            // Figure 10 averages native MERL bins 10..19 (theta_h = i²/90 degrees).
            // Four equally spaced angular probes overweight the outer tail.
            let rgb = (10..20)
                .map(|i| {
                    sample(
                        &data,
                        FRAC_PI_2 * (i as f64 / 90.).powi(2),
                        (angle as f64).to_radians(),
                        FRAC_PI_2,
                    )
                })
                .sum::<V>()
                / 10.;
            writeln!(curves, "{name},{angle},{},{},{}", rgb.x, rgb.y, rgb.z)?;
        }
        if let Some(plan) = &plan {
            let sphere = measured::integrate(&data, plan);
            write(&dir.join("sphere"), n, &sphere)?;
            println!("{folder} {name}");
        }
        image::GrayImage::from_pixel(n as _, n as _, image::Luma([255]))
            .save(dir.join("mask.png"))?;
        rows.push(json!({"id":format!("MERL/{name}"),"source":file,"folder":folder,"model":"measured","phi_h":0,"phi_d":90,"reference":false,"lighting":lighting,"samples":plan.as_ref().map(|_|measured::SPP)}));
    }
    Ok(())
}
