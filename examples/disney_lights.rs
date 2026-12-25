//! Isolate a single light, a broad cap and latlong rotation on analytic spheres.
use glam::DVec3 as V;
use rayon::prelude::*;
use render::{
    brdf::{Model, Params, Surface, basis},
    environment::Environment,
    renderer::Result,
};
use std::{
    f64::consts::{PI, TAU},
    path::Path,
};
#[path = "audit/oracle.rs"]
mod oracle;
fn main() -> Result<()> {
    let root = Path::new("benchmarks/disney");
    let load = |angle| {
        Environment::load(
            serde_json::from_value(
                serde_json::json!({"type":"latlong","path":"disney_studio.exr","rotation_y_degrees":angle}),
            )?,
            Path::new("scenes/optics/maps"),
        )
    };
    let env = load(0)?;
    let rotated = load(90)?;
    let sun = V::new(-0.4, 0.6, 0.7).normalize();
    let s = 128usize;
    let p = Params {
        base_color: [0.62, 0.03, 0.012],
        roughness: 0.37,
        clearcoat: 0.4,
        clearcoat_gloss: 0.25,
        ..Default::default()
    };
    let mut yaw = 0f64;
    for i in 0..4096 {
        let phi = TAU * i as f64 / 4096.;
        let a = V::new(phi.cos(), 0.1, phi.sin()).normalize();
        yaw = yaw.max(rotated.eval(a).distance(env.eval(V::new(a.z, a.y, -a.x))));
    }
    println!("yaw max {yaw}");
    assert!(yaw < 1e-8);
    let mut imgs = vec![[V::splat(0.3); 7]; s * s];
    imgs.par_iter_mut().enumerate().for_each(|(k, out)| {
        let x = 2. * ((k % s) as f64 + 0.5) / s as f64 - 1.;
        let y = 1. - 2. * ((k / s) as f64 + 0.5) / s as f64;
        if x * x + y * y >= 1. {
            return;
        }
        let n = V::new(x, y, (1. - x * x - y * y).sqrt());
        let a = Surface::new(Model::Disney, p, n, true);
        let r = (-V::Z).reflect(n);
        out[0] = env.eval(r);
        out[1] = rotated.eval(r);
        out[2] = a.evaluate(V::Z, sun).value() * 3. * sun.dot(n).max(0.);
        let m = a.frame.transpose();
        out[3] = oracle::reference(p, m * V::Z, m * sun)[0] * 3. * sun.dot(n).max(0.);
        assert!(out[2].distance(out[3]) < 1e-7);
        out[4] = V::ZERO;
        out[5] = V::ZERO;
        out[6] = V::ZERO;
        let cap = basis(sun, V::X, 0.);
        let matte = Surface::new(
            Model::Lambertian,
            Params {
                base_color: [0.5; 3],
                ..Default::default()
            },
            n,
            true,
        );
        for i in 0..512 {
            let w = (i as f64 + 0.5) / 512.;
            let (u, v) = (i as f64 * 2.399963229728653).sin_cos();
            let z = 1. - 0.06 * w;
            let t = (1. - z * z).sqrt();
            let l = cap * V::new(t * u, t * v, z);
            out[4] += a.evaluate(V::Z, l).value() * (3. * n.dot(l).max(0.) / 512.);
            let d = a.frame * V::new(w.sqrt() * u, w.sqrt() * v, (1. - w).sqrt());
            let brdf = matte.evaluate(V::Z, d).value() * PI / 512.;
            out[5] += env.eval(d) * brdf;
            out[6] += rotated.eval(d) * brdf;
        }
    });
    for (i, key) in [
        "mirror",
        "mirror90",
        "sun",
        "sun-oracle",
        "cap",
        "matte",
        "matte90",
    ]
    .into_iter()
    .enumerate()
    {
        let pixels = image::Rgb32FImage::from_fn(s as _, s as _, |x, y| {
            image::Rgb(
                imgs[y as usize * s + x as usize][i]
                    .to_array()
                    .map(|c| c as f32),
            )
        });
        pixels.save(root.join(format!("{key}.exr")))?;
    }
    Ok(())
}
