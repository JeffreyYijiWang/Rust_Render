//! Integrate reflected radiance under a constant white sky with BSDF importance sampling.
use glam::DVec3 as V;
use rand::{SeedableRng, rngs::StdRng};
use render::brdf::{Flags, Model, Params, Surface, microfacet::polar};
fn main() {
    println!("model,cos_view,roughness,samples,mean,standard_error,loss");
    for (model, metallic, sheen, coat) in [
        (Model::Lambertian, 0., 0., 0.),
        (Model::Pbr, 1., 0., 0.),
        (Model::Disney, 0., 1., 1.),
    ] {
        for roughness in [0.15, 0.5, 1.] {
            for cos_view in [1., 0.5, 0.1] {
                let p = Params {
                    base_color: [1.; 3],
                    roughness,
                    metallic,
                    sheen,
                    clearcoat: coat,
                    ..Default::default()
                };
                let s = Surface::new(model, p, V::Z, true);
                let mut r = StdRng::seed_from_u64(2501);
                let (mut mean, mut m2) = (0., 0.);
                let n = 32768;
                for i in 1..=n {
                    let x = s.sample(polar(cos_view, 0.), &mut r).map_or(0., |a| {
                        if a.flags & Flags::DELTA != 0 {
                            a.value.x
                        } else {
                            a.value.x * a.direction.z.abs() / a.pdf
                        }
                    });
                    let d = x - mean;
                    mean += d / i as f64;
                    m2 += d * (x - mean);
                }
                println!(
                    "{model:?},{cos_view},{roughness},{n},{mean:.7},{:.7},{:.7}",
                    (m2 / (n as f64 * (n - 1) as f64)).sqrt(),
                    1. - mean
                );
            }
        }
    }
}
