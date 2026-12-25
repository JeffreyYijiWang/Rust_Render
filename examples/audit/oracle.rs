//! Validation only. Scalar equations from Burley v3 and WDAS, independent of Surface/Ndf.
use glam::DVec3 as V;
use render::brdf::{Params, Spec};
use std::f64::consts::PI;
pub fn reference(p: Params, v: V, l: V) -> [V; 8] {
    mutant(p, v, l, "")
}
pub fn mutant(p: Params, v: V, l: V, change: &str) -> [V; 8] {
    let unit = |d: V| {
        let [x, y, z] = d.to_array();
        d / (x * x + y * y + z * z).sqrt()
    };
    let v = unit(v);
    let l = unit(l);
    if !(v.z > 0. && l.z > 0.) {
        return [V::ZERO; 8];
    }
    let h = unit(l + v);
    let lh = l.x * h.x + l.y * h.y + l.z * h.z;
    let q = |x: f64| (1. - x).clamp(0., 1.).powi(5);
    let mix = |x: f64, y: f64, t: f64| (1. - t) * x + y * t;
    let fh = q(if change == "nl" { l.z } else { lh });
    let r = p.roughness;
    let a = (1. - 0.9 * p.anisotropic).sqrt();
    let (mut x, mut y) = ((r * r / a).max(0.001), (r * r * a).max(0.001));
    if change == "swap" {
        std::mem::swap(&mut x, &mut y)
    }
    let d = 1. / (PI * x * y * ((h.x / x).powi(2) + (h.y / y).powi(2) + h.z * h.z).powi(2));
    let g = |x: f64, y: f64| {
        let g1 =
            |w: V| 2. / (1. + (1. + ((x * w.x).powi(2) + (y * w.y).powi(2)) / w.z.powi(2)).sqrt());
        g1(v) * g1(l) / (4. * l.z * v.z)
    };
    let old = (0.5 + 0.5 * r).powi(2);
    let vis = if change == "legacy" {
        g(old, old)
    } else {
        g(x, y)
    };
    let b = mix(0.1, 0.001, p.clearcoat_gloss).powi(2);
    let dr = (b - 1.) / (PI * b.ln() * (1. + (b - 1.) * h.z * h.z));
    let coat = if change == "coat" {
        0.
    } else {
        0.25 * p.clearcoat * dr * mix(0.04, 1., fh) * g(0.25, 0.25)
    };
    let response = |z| mix(1., z, q(l.z)) * mix(1., z, q(v.z));
    let k = r * lh * lh;
    let ss = 1.25 * (response(k) * (1. / (l.z + v.z) - 0.5) + 0.5);
    let fd = mix(response(0.5 + 2. * k), ss, p.subsurface);
    let [red, green, blue] = p.base_color;
    let lum = 0.3 * red + 0.6 * green + 0.1 * blue;
    let mut out = [V::ZERO; 8];
    for i in 0..3 {
        let c = p.base_color[i];
        let t = if lum > 0. { c / lum } else { 1. };
        let s = match p.specular {
            None => 0.5,
            Some(Spec::Amount(s)) => s,
            Some(Spec::Color(c)) => c[i],
        };
        let f = mix(
            mix(0.08 * s * mix(1., t, p.specular_tint), c, p.metallic),
            1.,
            fh,
        );
        out[1][i] = (1. - p.metallic) * c * fd / PI;
        out[2][i] = (1. - p.metallic) * p.sheen * fh * mix(1., t, p.sheen_tint);
        out[3][i] = f * d * vis;
        out[4][i] = coat;
        out[0][i] = out[1][i] + out[2][i] + out[3][i] + coat;
        out[5][i] = d;
        out[6][i] = f;
        out[7][i] = vis;
    }
    out
}
