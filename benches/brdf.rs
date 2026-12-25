mod support;
use glam::DVec3 as V;
use render::brdf::*;
use std::hint::black_box;

fn main() {
    support::header();

    for model in [
        Model::Lambertian,
        Model::Phong,
        Model::BlinnPhong,
        Model::Pbr,
        Model::Disney,
        Model::DisneyBsdf,
    ] {
        let p = Params {
            clearcoat: if model == Model::Disney { 0.5 } else { 0. },
            sheen: if model == Model::Disney { 0.7 } else { 0. },
            specular_transmission: if model == Model::DisneyBsdf { 0.8 } else { 0. },
            ..Default::default()
        };
        let s = Surface::new(model, p, V::Z, true);
        let v = V::new(0.6, 0., 0.8);
        support::run(&format!("{model:?}"), || black_box(&s).evaluate(v, V::Z));
    }
}
