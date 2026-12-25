//! Two transmissions through an isolated spherical caster, connecting a
//! directly visible diffuse receiver to a rectangular emitter.
use super::*;
use render::sms::{
    Config, Counters, Sms,
    solver::{Vertex as Specular, Walk},
};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Pair {
    sms: Sms,
    lamp: Plane,
    center: V,
    radius: f64,
    ior: f64,
    tint: V,
}

// Impact parameter r sin(a) is conserved along the two refractions.
// The signed deflection is convex on [0,pi/2]. Bracket on both sides of
// its minimum to find the fold branches, then polish with the SMS solver.
fn deflection(a: f64, k: [f64; 3]) -> (f64, f64) {
    let (s, c) = a.sin_cos();
    let mut v = 2. * a;
    let mut dv = 2.;
    for (freq, w) in [(k[0], 2.), (k[1], 1.), (k[2], 1.)] {
        let t = s * freq;
        v -= w * t.asin();
        dv -= w * freq * c / (1. - t * t).sqrt();
    }
    (v, dv)
}
impl Pair {
    fn roots(
        &self,
        x: V,
        y: V,
        stats: &mut Counters,
        mut accept: impl FnMut(render::sms::solver::Root),
    ) {
        let a = x - self.center;
        let b = y - self.center;
        let rx = self.radius / a.length();
        let ry = self.radius / b.length();
        if rx >= 1. || ry >= 1. {
            return;
        }
        let u = a.normalize();
        let v = b.normalize();
        let delta = (-u.dot(v)).clamp(-1., 1.).acos();
        let k = [1. / self.ior, rx, ry];
        let end = PI * 0.5;
        let max = deflection(end, k).0;
        let mut mid = 0.;
        if 2. - 2. * k[0] - rx - ry < 0. {
            let (mut l, mut h) = (0., end);
            for _ in 0..20 {
                mid = (l + h) * 0.5;
                if deflection(mid, k).1 < 0. {
                    l = mid;
                } else {
                    h = mid;
                }
            }
        }
        let min = deflection(mid, k).0;
        if delta > max.max(-min) {
            return;
        }
        let Some(t) = (v - u * u.dot(v)).try_normalize() else {
            return;
        };
        let walk = Walk {
            sms: &self.sms,
            x,
            y,
            offset: V::ZERO,
        };
        let mut found = [V::ZERO; 4];
        let mut count = 0;
        for (target, sign) in [(delta, -1.), (-delta, 1.)] {
            if target < min || target > max.max(0.) {
                continue;
            }
            for (mut lo, mut hi, up) in [(0., mid, false), (mid, end, true)] {
                if lo == hi || (!up && target > 0.) || (up && target > max) {
                    continue;
                }
                let mut alpha = (lo + hi) * 0.5;
                for _ in 0..14 {
                    let (value, slope) = deflection(alpha, k);
                    if (value - target).abs() < 1e-9 {
                        break;
                    }
                    if (value < target) == up {
                        lo = alpha;
                    } else {
                        hi = alpha;
                    }
                    let next = alpha - (value - target) / slope;
                    alpha = if next > lo && next < hi {
                        next
                    } else {
                        (lo + hi) * 0.5
                    };
                }
                let theta = sign * (alpha - (alpha.sin() * rx).asin());
                let phi = theta + sign * (PI - 2. * (alpha.sin() / self.ior).asin());
                let point =
                    |angle: f64| self.center + self.radius * (u * angle.cos() + t * angle.sin());
                let Some(root) = walk.solve([point(theta), point(phi)], stats) else {
                    continue;
                };
                if found[..count]
                    .iter()
                    .any(|&p| p.distance(root.p[0]) < self.radius * 1e-6)
                {
                    continue;
                }
                found[count] = root.p[0];
                count += 1;
                stats.roots += 1;
                accept(root);
            }
        }
    }
}
struct WorldMesh {
    tree: Node,
    faces: Vec<Tri>,
}
impl WorldMesh {
    fn hit(&self, x: V, d: V) -> Option<Hit> {
        let mut h = None;
        self.tree.trace(&self.faces, x, d, d.recip(), &mut h);
        h
    }
    fn clear(&self, x: V, y: V) -> bool {
        let d = y - x;
        self.hit(x, d.normalize())
            .is_none_or(|h| h.z >= d.length() - 1e-4)
    }
}
pub(super) fn render(a: &Args, d: &Value, mut faces: Vec<Tri>, w: usize, h: usize) -> Result<()> {
    let start = Instant::now();
    let cam = Camera::new(&d["camera"]);
    let objs = d["objects"].as_array().unwrap();
    let receiver = objs
        .iter()
        .position(|o| o["name"] == d["sms"]["receiver"])
        .ok_or("unknown receiver")?;
    let albedo = vec3(&objs[receiver]["rgb"]);
    let limit = num(&d["indirect_emitter_limit"], 0.);
    let mut pairs = vec![];
    for name in d["sms"]["casters"].as_array().unwrap() {
        let id = objs
            .iter()
            .position(|o| o["name"] == *name)
            .ok_or("unknown caster")?;
        let verts: Vec<_> = faces
            .iter()
            .filter(|t| t.id == id)
            .flat_map(|t| [t.a.p, t.b.p, t.c.p])
            .collect();
        let lo = verts.iter().copied().reduce(V::min).ok_or("empty caster")?;
        let hi = verts.iter().copied().reduce(V::max).unwrap();
        let center = (lo + hi) * 0.5;
        let radius = (hi - lo).max_element() * 0.5;
        let ior = objs[id]["ior"].as_f64().ok_or("missing caster IOR")?;
        if ior <= 1.
            || radius <= 0.
            || verts
                .iter()
                .any(|p| (p.distance(center) - radius).abs() > 1e-4 * radius)
        {
            return Err("SMS TT requires a spherical dielectric".into());
        }
        let tint = vec3(&objs[id]["rgb"]);
        let shape = Shape::Sphere {
            c: center,
            r: radius,
        };
        for l in d["lights"].as_array().ok_or("no lights")? {
            let lamp = Plane::load(l);
            let sms = Sms {
                cfg: Config {
                    casters: vec![id, id],
                    events: vec!["refract".into(); 2],
                    estimator: "unique".into(),
                    receiver,
                    ..Config::default()
                },
                chain: [ior, 1. / ior]
                    .into_iter()
                    .map(|eta| Specular {
                        shape,
                        id,
                        eta,
                        tint,
                    })
                    .collect(),
                light: Shape::Plane {
                    q: lamp.p - lamp.u - lamp.v,
                    u: 2. * lamp.u,
                    v: 2. * lamp.v,
                },
                light_axes: [lamp.u.normalize(), lamp.v.normalize()],
                area: lamp.area(),
                le: vec3(&l["le"]),
                scale: radius,
                slope_map: None,
            };
            pairs.push(Pair {
                sms,
                lamp,
                center,
                radius,
                ior,
                tint,
            });
        }
    }
    let mesh = WorldMesh {
        tree: Node::build(&mut faces, 0),
        faces,
    };
    let completed = AtomicUsize::new(0);
    let mut rows = vec![[V::ZERO; 2]; w * h];
    let totals = rows
        .par_chunks_mut(w)
        .enumerate()
        .map(|(j, row)| {
            let mut stats = Counters::default();
            let mut rng =
                StdRng::seed_from_u64(a.seed ^ (j as u64).wrapping_mul(0x9e3779b97f4a7c15));
            for (i, pixel) in row.iter_mut().enumerate() {
                let shift = U::new(rng.random(), rng.random());
                let mut offsets = vec![U::ZERO; pairs.len()];
                for o in &mut offsets {
                    *o = U::new(rng.random(), rng.random());
                }
                for sample in 0..a.spp {
                    let q = U::new(
                        sample as f64 / a.spp as f64,
                        (sample as u32).reverse_bits() as f64 / 4294967296.,
                    );
                    let uv = (shift + q).fract();
                    let ray = cam.ray((i as f64 + uv.x) / w as f64, (j as f64 + uv.y) / h as f64);
                    let Some(hit) = mesh.hit(cam.eye, ray) else {
                        continue;
                    };
                    if hit.id != receiver {
                        continue;
                    }
                    let n = if hit.n.dot(ray) > 0. { -hit.n } else { hit.n };
                    let diffuse = albedo
                        * (1. - num(&objs[receiver]["metallic"], 0.))
                        * 0.96
                        * (1. - (1. + ray.dot(n)).powi(5))
                        / PI;
                    let x = hit.p;
                    for (pair, offset) in pairs.iter().zip(&offsets) {
                        let y = pair.lamp.at((q + *offset).fract());
                        let mut visible = 0;
                        pair.roots(x, y, &mut stats, |root| {
                            let [a, b] = root.p;
                            let cosine = n.dot((a - x).normalize());
                            if cosine <= 0.
                                || pair.lamp.n().dot(b - y) <= 0.
                                || !mesh.clear(x, a)
                                || !mesh.clear(b, y)
                            {
                                return;
                            }
                            visible += 1;
                            let incoming = pair.sms.le * pair.tint * pair.tint;
                            let value = diffuse
                                * incoming
                                * root.transport
                                * (cosine * root.g * pair.sms.area);
                            pixel[0] += value;
                            let peak = (albedo * incoming).max_element();
                            pixel[1] += if limit > 0. && peak > limit {
                                value * (limit / peak)
                            } else {
                                value
                            };
                        });
                        stats.visible += visible;
                    }
                }
                for v in pixel {
                    *v /= a.spp as f64;
                }
            }
            let done = completed.fetch_add(1, Ordering::Relaxed) + 1;
            if done.is_multiple_of(100) {
                println!("{done}/{h} rows {:?}", start.elapsed());
            }
            stats
        })
        .reduce(Counters::default, |mut l, r| {
            l.merge(&r);
            l
        });
    for (i, suffix) in ["sms-layer", "sms-matched-layer"].iter().enumerate() {
        let layer: Vec<_> = rows.iter().map(|p| p[i]).collect();
        save(&a.out.join(format!("{}-{suffix}", a.scene)), w, h, &layer)?;
    }
    let meta = json!({"width":w,"height":h,"samples_per_pair":a.spp,"pairs":pairs.len(),"seed":a.seed,"seconds":start.elapsed().as_secs_f64(),"stats":totals});
    fs::write(
        a.out.join(format!("{}-sms.json", a.scene)),
        serde_json::to_string_pretty(&meta)?,
    )?;
    println!("{meta}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn angular_slope_matches_finite_differences() {
        for a in [0.1, 0.65, 1.15, 1.53] {
            let k = [1. / 1.52, 0.915, 0.086];
            let slope = (deflection(a + 1e-6, k).0 - deflection(a - 1e-6, k).0) / 2e-6;
            assert!((slope - deflection(a, k).1).abs() < 1e-8);
        }
    }
    #[test]
    fn sphere_fold_has_three_distinct_snell_paths() {
        let shape = Shape::Sphere { c: V::ZERO, r: 1. };
        let lamp = Plane {
            p: V::new(-5., 0.1, 0.),
            u: V::Y,
            v: V::Z,
        };
        let ior = 1.52;
        let sms = Sms {
            cfg: Config::default(),
            chain: [ior, 1. / ior]
                .into_iter()
                .map(|eta| Specular {
                    shape,
                    id: 0,
                    eta,
                    tint: V::ONE,
                })
                .collect(),
            light: Shape::Plane {
                q: lamp.p - lamp.u - lamp.v,
                u: lamp.u * 2.,
                v: lamp.v * 2.,
            },
            light_axes: [lamp.u, lamp.v],
            area: lamp.area(),
            scale: 1.,
            le: V::ONE,
            slope_map: None,
        };
        let pair = Pair {
            sms,
            lamp,
            center: V::ZERO,
            radius: 1.,
            ior,
            tint: V::ONE,
        };
        let x = 1.05 * V::X;
        let mut paths = vec![];
        pair.roots(x, lamp.p, &mut Counters::default(), |root| {
            let [a, b] = root.p;
            let middle = (b - a).normalize();
            let refract = render::sms::optics::scatter;
            assert!(
                refract((x - a).normalize(), a, 1. / ior)
                    .unwrap()
                    .distance(middle)
                    < 1e-6
            );
            assert!(
                refract(-middle, b, ior)
                    .unwrap()
                    .distance((lamp.p - b).normalize())
                    < 1e-6
            );
            assert!(root.g > 0. && root.g.is_finite());
            assert!(paths.iter().all(|p: &V| p.distance(a) > 1e-5));
            paths.push(a);
        });
        assert_eq!(paths.len(), 3);
        // Compare the analytic solid-angle Jacobian against finite differences.
        for p in paths {
            let direction = |y: V| {
                let mut closest = f64::INFINITY;
                let mut value = (V::ZERO, 0.);
                pair.roots(x, y, &mut Counters::default(), |r| {
                    let dist = r.p[0].distance(p);
                    if dist < closest {
                        closest = dist;
                        value = ((r.p[0] - x).normalize(), r.g);
                    }
                });
                value
            };
            let eps = 1e-5;
            let diff =
                |t: V| (direction(lamp.p + eps * t).0 - direction(lamp.p - eps * t).0) / (2. * eps);
            let finite = diff(V::Y).cross(diff(V::Z)).length();
            let analytic = direction(lamp.p).1;
            assert!(
                (finite / analytic - 1.).abs() < 1e-4,
                "{finite} vs {analytic}"
            );
        }
    }
}
