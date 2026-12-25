//! Seed a mesh specular chain from the light, then solve its two remaining
//! degrees of freedom for a fixed visible receiver. A finite seed set misses
//! some branches. This is a biased unique-solution estimator.
use super::*;

#[derive(Clone, Copy)]
struct Endpoint {
    hit: Hit,
    flux: V,
    chain: [usize; 2],
}

struct Config {
    iterations: usize,
    tolerance: f64,
    uniqueness: f64,
}

fn correction(x: V, y: V, error: V) -> Option<U> {
    // Least squares on the receiver tangent plane, without a UV chart seam.
    let cross = x.cross(y);
    let det = cross.length_squared();
    if det <= 1e-24 || !det.is_finite() {
        return None;
    }
    Some(U::new(error.cross(y).dot(cross), x.cross(error).dot(cross)) / det)
}

impl Shop {
    fn endpoint(&self, l: &Light, mut d: V) -> Option<Endpoint> {
        let mut flux = l.power(d);
        if flux == V::ZERO {
            return None;
        }
        let mut origin = l.p;
        let mut chain = [usize::MAX; 2];
        for (i, id) in chain
            .iter_mut()
            .take(if l.multi { 2 } else { 1 })
            .enumerate()
        {
            let h = self.trace(origin, d, true)?;
            let mat = &self.m[h.id];
            let n = mat.normal(h);
            if l.multi && mat.glass {
                if i == 1 {
                    flux *= (-self.extinction * h.z).exp();
                }
                let eta = if i == 0 { 1. / 1.504 } else { 1.504 };
                flux *= 1. - fresnel(d.dot(n).abs(), 1. / eta);
                d = scatter(-d, n, eta)?;
            } else if !l.multi && mat.gold {
                d = d.reflect(n);
                flux *= GOLD;
            } else {
                return None;
            }
            *id = h.id;
            origin = h.p;
        }
        let hit = self.trace(origin, d, true)?;
        (self.m[hit.id].receiver && hit.n.dot(d) < 0.).then_some(Endpoint { hit, flux, chain })
    }

    fn solve_receiver(
        &self,
        l: &Light,
        mut d: V,
        mut end: Endpoint,
        target: Hit,
        cfg: &Config,
    ) -> Option<(V, V)> {
        // Exact reflection/refraction at every intermediate vertex leaves
        // only the launch direction unknown. Differentiate in solid angle.
        for _ in 0..cfg.iterations {
            let u = d.any_orthonormal_vector();
            let v = d.cross(u);
            let eval = |w: V| {
                self.endpoint(l, w)
                    .filter(|p| p.hit.id == target.id && p.chain == end.chain)
            };
            let eps = 1e-6;
            let deriv = |t: V| -> Option<V> {
                Some((eval((d + t * eps).normalize())?.hit.p - end.hit.p) / eps)
            };
            let x = deriv(u)?;
            let y = deriv(v)?;
            let error = target.p - end.hit.p;
            let delta = correction(x, y, error)?;
            if error.length() <= cfg.tolerance {
                // dA/dOmega already includes receiver foreshortening.
                let value = end.flux * self.m[target.id].color(target) / (PI * x.cross(y).length());
                return value.is_finite().then_some((d, value));
            }
            let mut step = u * delta.x + v * delta.y;
            let mut next = None;
            for _ in 0..5 {
                let w = (d + step).normalize();
                if let Some(p) = eval(w)
                    && p.hit.p.distance_squared(target.p) < error.length_squared()
                {
                    next = Some((w, p));
                    break;
                }
                step *= 0.5;
            }
            (d, end) = next?;
        }
        None
    }

    pub(super) fn manifold(&self, a: &Args, h: usize, doc: &Value) -> Result<(Vec<[V; 2]>, Value)> {
        let option = |key: &str| {
            doc["options"][key]
                .as_str()
                .ok_or("Missing shop solver setting")
        };
        let cfg = Config {
            iterations: option("caustics_max_iterations")?.parse()?,
            tolerance: option("caustics_solver_threshold")?.parse()?,
            uniqueness: option("caustics_uniqueness_threshold")?.parse()?,
        };
        let c = &self.camera;
        let w = a.width;
        let mut layers = vec![[V::ZERO; 2]; w * h];
        let mut stats = vec![];
        for (id, l) in self.lights.iter().enumerate() {
            let t = l.d.any_orthonormal_vector();
            let rows: Vec<Vec<_>> = (0..a.grid)
                .into_par_iter()
                .map(|j| {
                    let mut rng =
                        StdRng::seed_from_u64(a.seed.wrapping_add((id * a.grid + j) as u64));
                    let mut hits = Vec::new();
                    for i in 0..a.grid {
                        let uv = (U::new(i as _, j as _) + pair(&mut rng)) / a.grid as f64;
                        let z = 1. - uv.x * (1. - l.angle.cos());
                        let v = U::from_angle(uv.y * TAU) * (1. - z * z).sqrt();
                        let d = (z * l.d + v.x * t + v.y * l.d.cross(t)).normalize();
                        let Some(p) = self.endpoint(l, d) else {
                            continue;
                        };
                        let r = p.hit.p - c.eye;
                        let depth = r.dot(c.f);
                        if depth <= 0. {
                            continue;
                        }
                        let x = (1. + r.dot(c.r) / (depth * c.r.length_squared())) * 0.5 * w as f64;
                        let y = (1. - r.dot(c.u) / (depth * c.u.length_squared())) * 0.5 * h as f64;
                        if (0.0..w as f64).contains(&x) && (0.0..h as f64).contains(&y) {
                            hits.push((y as usize * w + x as usize, d));
                        }
                    }
                    hits
                })
                .collect();
            let mut seeds: Vec<_> = rows.into_iter().flatten().collect();
            seeds.par_sort_by_key(|s| s.0);
            let mut groups = Vec::new();
            let mut at = 0;
            for g in seeds.chunk_by(|a, b| a.0 == b.0) {
                groups.push((g[0].0, at..at + g.len()));
                at += g.len();
            }
            let results: Vec<_> = groups
                .par_iter()
                .filter_map(|(i, range)| {
                    let ray = c.ray(
                        ((*i % w) as f64 + 0.5) / w as f64,
                        ((*i / w) as f64 + 0.5) / h as f64,
                    );
                    let target = self.trace(c.eye, ray, true)?;
                    if !self.m[target.id].receiver {
                        return None;
                    }
                    let mut roots: Vec<V> = Vec::new();
                    let mut value = V::ZERO;
                    for &(_, d) in &seeds[range.clone()] {
                        if let Some(end) = self.endpoint(l, d)
                            && end.hit.id == target.id
                            && let Some((root, rgb)) = self.solve_receiver(l, d, end, target, &cfg)
                            && !roots.iter().any(|r| r.distance(root) < cfg.uniqueness)
                        {
                            roots.push(root);
                            value += rgb;
                        }
                    }
                    Some((*i, value, roots.len()))
                })
                .collect();
            let mut solved = 0;
            for (i, rgb, count) in results {
                layers[i][l.multi as usize] += rgb;
                solved += count;
            }
            let item = json!({"light":id,"multi":l.multi,"candidate_seeds":seeds.len(),"unique_roots":solved});
            eprintln!("{item}");
            stats.push(item);
        }
        // Same separable reconstruction kernel as the forward study,
        // keeping rows independent at the image boundaries.
        for step in [1, w, 1, w, 1, w] {
            let src = layers.clone();
            for i in w..w * (h - 1) {
                if i % w == 0 || i % w == w - 1 {
                    continue;
                }
                for k in 0..2 {
                    layers[i][k] = (src[i - step][k] + src[i][k] * 2. + src[i + step][k]) * 0.25;
                }
            }
        }
        Ok((layers, Value::Array(stats)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tangent_step() {
        let x = V::new(1., 2., 3.);
        let y = V::new(0., -1., 2.);
        assert!(
            correction(x, y, x * 0.7 - y * 0.3)
                .unwrap()
                .distance(U::new(0.7, -0.3))
                < 1e-10
        );
        assert!(correction(x, x, V::ONE).is_none());
    }
    #[test]
    fn parallel_planes_match_virtual_light_and_normal_transmission() {
        // Light at z=1, mirror at z=0, diffuse target at z=2.
        // For glass the two surfaces are at z=0 and -1, target at -2.
        for multi in [false, true] {
            let plane = |z: f64, n: V, id: usize| {
                let v = |x, y| Vertex {
                    p: V::new(x, y, z),
                    n,
                    uv: U::ZERO,
                };
                Tri {
                    a: v(-10., -10.),
                    b: v(10., -10.),
                    c: v(0., 10.),
                    id,
                }
            };
            let mut f = vec![plane(0., V::Z, 0)];
            if multi {
                f.push(plane(-1., -V::Z, 0));
            }
            f.push(plane(
                if multi { -2. } else { 2. },
                if multi { V::Z } else { -V::Z },
                1,
            ));
            let mat = |receiver: bool| Mat {
                base: V::ONE,
                tex: None,
                mask: None,
                map: None,
                tiles: 1.,
                weight: 1.,
                alpha: 0.,
                window: false,
                glass: multi && !receiver,
                gold: !multi && !receiver,
                glint: false,
                receiver,
            };
            let shop = Shop {
                extinction: 0.,
                camera: Camera {
                    eye: V::ZERO,
                    f: V::Z,
                    r: V::X,
                    u: V::Y,
                },
                m: vec![mat(false), mat(true)],
                lights: vec![],
                env: image::Rgb32FImage::new(1, 1),
                rot: V::ZERO,
                scale: V::ONE,
                tree: Node::build(&mut f, 0),
                f,
            };
            let light = Light {
                p: V::Z,
                d: -V::Z,
                angle: PI,
                i: V::ONE,
                multi,
            };
            let start = V::new(0.04, 0.02, -1.).normalize();
            let end = shop.endpoint(&light, start).unwrap();
            let target = shop.endpoint(&light, -V::Z).unwrap().hit;
            let cfg = Config {
                iterations: 20,
                tolerance: 1e-9,
                uniqueness: 1e-6,
            };
            let (direction, value) = shop
                .solve_receiver(&light, start, end, target, &cfg)
                .unwrap();
            assert!(direction.distance(-V::Z) < 1e-8);
            let expected = if multi {
                let eta = 1.504_f64;
                V::splat((1. - fresnel(1., eta)).powi(2) / (PI * (2. + 1. / eta).powi(2)))
            } else {
                GOLD / (9. * PI)
            };
            assert!(
                value.distance(expected) < 1e-7,
                "{value:?} versus {expected:?}"
            );
        }
    }
}
