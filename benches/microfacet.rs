mod support;
use glam::DVec3 as V;
use render::brdf::microfacet::*;
use std::hint::black_box;
fn main() {
    support::header();
    let v = V::new(0.6, 0., 0.8);
    let d = Ndf::ggx(0.3, 0.5, true);
    support::run("exact_fresnel", || fresnel(black_box(0.8), 1.5));
    support::run("schlick", || schlick(V::splat(0.04), black_box(0.8)));
    support::run("ggx", || d.d(black_box(v)));
    support::run("smith", || d.g(black_box(v), V::Z, true));
    support::run("gtr1", || Ndf::coat(0.6).d(black_box(v)));
    support::run("sheen", || V::ONE * pow5(black_box(v.z)));
    for visible in [false, true] {
        let s = Ndf { visible, ..d };
        support::run(if visible { "vndf" } else { "ndf" }, || {
            s.sample(black_box(v), black_box(0.4), black_box(0.81))
        });
    }
}
