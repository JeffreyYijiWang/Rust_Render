//! Common spherical chart for a pair of unit directions. Coordinates are (theta, phi).
use glam::{DMat3 as M, DVec2 as U, DVec3 as V};
pub fn wrap(a: f64) -> f64 {
    a.sin().atan2(a.cos())
}
pub fn chart(a: V, b: V) -> M {
    if a.z.abs().max(b.z.abs()) < 0.999 {
        return M::IDENTITY;
    }
    if a.y.abs().max(b.y.abs()) < 0.999 {
        M::from_cols(V::Z, V::X, V::Y)
    } else {
        M::from_cols(V::Y, V::Z, V::X)
    }
}
pub fn residual(m: M, observed: V, predicted: V) -> U {
    let (a, b) = (m * observed, m * predicted);
    U::new(
        a.z.clamp(-1., 1.).acos() - b.z.clamp(-1., 1.).acos(),
        wrap(a.y.atan2(a.x) - b.y.atan2(b.x)),
    )
}
pub fn d_angles(m: M, v: V, d: V) -> U {
    let (v, d) = (m * v, m * d);
    let r = v.x * v.x + v.y * v.y;
    U::new(-d.z / r.sqrt(), (v.x * d.y - v.y * d.x) / r)
}
/// Directions point away from the interface. Ratio is incident / outgoing IOR.
/// Exactly one denotes a mirror in these reflective/refractive SMS fixtures.
pub fn scatter(a: V, n: V, ratio: f64) -> Option<V> {
    let c = n.dot(a);
    let b = if ratio == 1. {
        2. * c * n - a
    } else {
        let k = 1. - ratio * ratio * (1. - c * c);
        if k <= 0. {
            return None;
        }
        (c * ratio - k.sqrt().copysign(c)) * n - ratio * a
    };
    b.is_finite().then_some(b)
}
