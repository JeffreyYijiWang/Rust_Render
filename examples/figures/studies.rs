//! Imported material studies sharing the shop's OBJ loader, BVH and normal maps.
use super::*;
#[path = "rooms.rs"]
mod rooms;
use glam::DMat3 as M;
fn matrix(x: &Value) -> M {
    M::from_cols(vec3(&x[0]), vec3(&x[1]), vec3(&x[2])).transpose()
}
fn color(o: &Value, k: &str, base: f64) -> V {
    if o[k].is_null() {
        V::splat(base)
    } else {
        vec3(&o[k])
    }
}
struct Material {
    kind: String,
    base: V,
    other: V,
    abs: V,
    ior: f64,
    alpha: f64,
    eta: V,
    k: V,
    thickness: f64,
    inside: bool,
    tiles: f64,
    tex: Option<image::RgbImage>,
    map: Option<Arc<Slopes>>,
}
struct Sky {
    irradiance: [V; 9],
    im: image::Rgb32FImage,
    inv: M,
    scale: f64,
}
impl Sky {
    // Real spherical harmonics, convolved with the cosine kernel divided by pi.
    fn basis(v: V) -> [f64; 9] {
        let [x, y, z] = v.to_array();
        [
            0.28209479,
            0.48860251 * x,
            0.48860251 * y,
            0.48860251 * z,
            1.09254843 * x * y,
            1.09254843 * x * z,
            1.09254843 * y * z,
            0.31539157 * (3. * z * z - 1.),
            0.54627422 * (x * x - y * y),
        ]
    }
    fn prepare(mut self) -> Self {
        let (w, h) = self.im.dimensions();
        for y in 0..h {
            let theta = PI * (y as f64 + 0.5) / h as f64;
            let solid = TAU * PI * theta.sin() / ((w * h) as f64);
            for x in 0..w {
                let phi = TAU * (x as f64 + 0.5) / w as f64;
                let v = self.inv.transpose()
                    * V::new(
                        theta.sin() * phi.sin(),
                        theta.cos(),
                        -theta.sin() * phi.cos(),
                    );
                let rgb = V::from(self.im.get_pixel(x, y).0.map(f64::from)) * self.scale * solid;
                for (a, b) in self.irradiance.iter_mut().zip(Self::basis(v)) {
                    *a += rgb * b
                }
            }
        }
        self
    }
    fn diffuse(&self, n: V) -> V {
        self.irradiance
            .iter()
            .zip(Self::basis(n))
            .enumerate()
            .map(|(k, (l, b))| {
                *l * b
                    * match k {
                        0 => 1.,
                        1..=3 => 2. / 3.,
                        _ => 0.25,
                    }
            })
            .sum::<V>()
            .max(V::ZERO)
    }
    fn eval(&self, w: V) -> V {
        let d = self.inv * w;
        let u = (d.x.atan2(-d.z) / TAU).rem_euclid(1.);
        let v = d.y.clamp(-1., 1.).acos() / PI;
        let (w, h) = self.im.dimensions();
        let x = u * w as f64 - 0.5;
        let y = v * h as f64 - 0.5;
        let at = |i: i32, j: i32| {
            V::from(
                self.im
                    .get_pixel(
                        (x.floor() as i32 + i).rem_euclid(w as i32) as _,
                        (y.floor() as i32 + j).clamp(0, h as i32 - 1) as _,
                    )
                    .0
                    .map(f64::from),
            )
        };
        let a = x - x.floor();
        at(0, 0)
            .lerp(at(1, 0), a)
            .lerp(at(0, 1).lerp(at(1, 1), a), y - y.floor())
            * self.scale
    }
}
struct Scene {
    cam: Camera,
    faces: Vec<Tri>,
    tree: Node,
    mats: Vec<Material>,
    sky: Option<Sky>,
    light: Option<(Plane, V)>,
    slab: bool,
}
impl Scene {
    fn load(doc: &Value, dir: &Path, slab: bool) -> Result<Self> {
        let mut faces = vec![];
        let mut mats = vec![];
        let mut light = None;
        let mut maps = std::collections::HashMap::new();
        for (id, o) in doc["objects"]
            .as_array()
            .ok_or("objects")?
            .iter()
            .enumerate()
        {
            let start = faces.len();
            let m = matrix(&o["matrix"]);
            let p = vec3(&o["p"]);
            if let Some(path) = o["mesh"].as_str() {
                obj(&dir.join(path), id, &mut faces)?;
                let normal = m.inverse().transpose();
                for tri in &mut faces[start..] {
                    for v in [&mut tri.a, &mut tri.b, &mut tri.c] {
                        v.p = p + m * v.p;
                        v.n = (normal * v.n).normalize();
                    }
                    if o["face_normals"] == true {
                        let n = (tri.b.p - tri.a.p)
                            .cross(tri.c.p - tri.a.p)
                            .normalize_or_zero();
                        if n != V::ZERO {
                            tri.a.n = n;
                            tri.b.n = n;
                            tri.c.n = n;
                        }
                    }
                }
            } else if o["cube"] == true {
                for axis in 0..3 {
                    for sign in [-1., 1.] {
                        let a = m.col(axis) * sign;
                        let b = m.col((axis + 1) % 3);
                        let c = m.col((axis + 2) % 3);
                        let vertex = |u: f64, v: f64| Vertex {
                            p: p + a + b * u + c * v,
                            n: a.normalize(),
                            uv: U::new(u, v),
                        };
                        let [a, b, c, d] = [
                            vertex(-1., -1.),
                            vertex(1., -1.),
                            vertex(1., 1.),
                            vertex(-1., 1.),
                        ];
                        faces.push(Tri { a, b, c, id });
                        faces.push(Tri { a, b: c, c: d, id });
                    }
                }
            } else {
                let vertex = |x: f64, y: f64| Vertex {
                    p: p + m * V::new(x, y, 0.),
                    n: m.z_axis.normalize(),
                    uv: U::new(x, y) * 0.5 + U::splat(0.5),
                };
                let a = vertex(-1., -1.);
                let b = vertex(1., -1.);
                let c = vertex(1., 1.);
                let d = vertex(-1., 1.);
                faces.push(Tri { a, b, c, id });
                faces.push(Tri { a, b: c, c: d, id })
            }
            let kind = o["kind"].as_str().ok_or("material")?.to_owned();
            let base = if o["metal"] == "Cu" {
                V::new(0.955, 0.638, 0.538)
            } else {
                color(o, "color", 1.)
            };
            if kind == "light" {
                let t = &faces[start];
                // Supplied emitters are rectangular. Find the corner opposite the diagonal.
                let mut pts = [t.a.p, t.b.p, t.c.p];
                pts.sort_by(|a, b| {
                    let center = (faces[start + 1].centroid() + t.centroid()) * 0.5;
                    a.distance_squared(center)
                        .total_cmp(&b.distance_squared(center))
                });
                let (mut a, mut b, mut c) = (pts[0], pts[1], pts[2]);
                if (b - a).length_squared() > (c - b).length_squared() {
                    std::mem::swap(&mut a, &mut c)
                }
                if (c - a).length_squared() > (c - b).length_squared() {
                    std::mem::swap(&mut a, &mut b)
                }
                light = Some((
                    Plane {
                        p: (b + c) * 0.5,
                        u: (b - a) * 0.5,
                        v: (c - a) * 0.5,
                    },
                    base,
                ));
            }
            let map = if let Some(path) = o["map"].as_str() {
                if !maps.contains_key(path) {
                    maps.insert(path, Arc::new(Slopes::load(&dir.join(path))?));
                }
                Some(maps[path].clone())
            } else {
                None
            };
            mats.push(Material {
                kind,
                base,
                other: color(o, "other", 0.),
                abs: color(o, "absorption", 0.),
                ior: num(&o["ior"], 1.),
                alpha: num(&o["alpha"], 0.),
                eta: color(o, "eta", 0.),
                k: color(o, "k", 0.),
                thickness: num(&o["thickness"], 0.),
                inside: o["side"] == "interior",
                tiles: num(&o["tiles"], 1.),
                tex: o["texture"]
                    .as_str()
                    .map(|file| image::open(dir.join(file)).map(|v| v.into_rgb8()))
                    .transpose()?,
                map,
            });
        }
        let s = &doc["sky"];
        let sky = if let Some(path) = s["file"].as_str() {
            Some(
                Sky {
                    irradiance: [V::ZERO; 9],
                    im: image::open(dir.join(path))?.into_rgb32f(),
                    inv: matrix(&s["rotation"]).transpose(),
                    scale: num(&s["scale"], 1.),
                }
                .prepare(),
            )
        } else {
            None
        };
        Ok(Self {
            cam: Camera::new(&doc["camera"]),
            tree: Node::build(&mut faces, 0),
            faces,
            mats,
            sky,
            light,
            slab,
        })
    }
    fn trace(&self, o: V, d: V) -> Option<Hit> {
        let mut best = None;
        self.tree.trace(&self.faces, o, d, d.recip(), &mut best);
        best
    }
    fn env(&self, d: V) -> V {
        self.sky.as_ref().map_or(V::ZERO, |s| s.eval(d))
    }
}
fn atten(abs: V, t: f64) -> V {
    (-abs * t).exp()
}
fn metal(m: &Material, c: f64) -> V {
    let a = m.eta * m.eta + m.k * m.k;
    let b = 2. * c * m.eta;
    let s = a + V::splat(c * c);
    let p = a * c * c + V::ONE;
    m.base * 0.5 * ((s - b) / (s + b) + (p - b) / (p + b))
}
fn sample_dir(n: V, u: U) -> V {
    let a = n.any_orthonormal_vector();
    let b = n.cross(a);
    let t = U::from_angle(TAU * u.y) * u.x.sqrt();
    n * (1. - u.x).sqrt() + a * t.x + b * t.y
}
// Irradiance on a horizontal receiver from two successive glass transmissions.
struct Flux {
    n: usize,
    values: Vec<f64>,
}
impl Flux {
    fn index(n: usize, p: V) -> Option<usize> {
        let q = (U::new(p.x, p.z) / 8. + U::splat(0.5)) * n as f64;
        if q.min_element() < 0. || q.max_element() >= n as f64 {
            return None;
        }
        Some(q.x as usize + n * q.y as usize)
    }
    fn build(s: &Scene, a: &Args) -> Self {
        let n = a.width.clamp(256, 1600);
        let (light, le) = s.light.unwrap();
        let g = a.grid;
        let passes: Vec<_> = (0..8usize)
            .into_par_iter()
            .map(|id| {
                let mut buf = vec![0.; n * n];
                let mut rng = StdRng::seed_from_u64(a.seed + id as u64);
                for i in (id..g).step_by(8) {
                    for j in 0..g {
                        let uv = (U::new(i as _, j as _) + pair(&mut rng)) / g as f64;
                        let src = light.at(pair(&mut rng));
                        let p = V::new(2. * uv.x - 1., 2. * uv.y, -0.291);
                        let mut w = (p - src).normalize();
                        let mut energy = le.x * light.area() * 4. * w.z * w.z
                            / src.distance_squared(p)
                            * (n as f64 / (8. * g as f64)).powi(2);
                        let mut x = src;
                        for (k, r) in [1. / 1.5, 1.5].into_iter().enumerate() {
                            let Some(h) = s.trace(x, w) else { break };
                            if s.mats[h.id].kind != "dielectric" {
                                break;
                            }
                            energy *= 1. - fresnel(w.dot(h.n).abs(), 1. / r);
                            let Some(t) = scatter(-w, h.n, r) else { break };
                            x = h.p;
                            w = t;
                            if k == 1
                                && w.y < 0.
                                && w.z > 0.
                                && let Some(index) = Self::index(n, x - w * (x.y / w.y))
                            {
                                buf[index] += energy
                            }
                        }
                    }
                }
                buf
            })
            .collect();
        let mut values = vec![0.; n * n];
        for pass in passes {
            for (v, b) in values.iter_mut().zip(pass) {
                *v += b
            }
        }
        for k in [1, n, 1, n, 1, n] {
            let b = values.clone();
            for i in n..n * n - n {
                values[i] = (b[i - k] + 2. * b[i] + b[i + k]) * 0.25
            }
        }
        Self { n, values }
    }
}

impl Scene {
    fn area(&self, h: Hit, n: V, d: V, m: &Material) -> V {
        let (light, le) = self.light.unwrap();
        let c = (-n.dot(d)).max(0.001);
        let mut sum = V::ZERO;
        for i in 0..4 {
            for j in 0..4 {
                let l = light.at(U::new(i as f64 + 0.5, j as f64 + 0.5) / 4.) - h.p;
                let w = l.normalize();
                let nl = n.dot(w);
                if nl <= 0. {
                    continue;
                }
                let mid = (w - d).normalize();
                let cos = mid.dot(n);
                let a = m.alpha;
                let dist = a * a / (PI * (1. + (a * a - 1.) * cos * cos).powi(2));
                let g = |x: f64| 2. * x / (x + (a * a + (1. - a * a) * x * x).sqrt());
                sum += metal(m, mid.dot(w))
                    * (dist * g(c) * g(nl) * w.dot(light.n()).abs() / (4. * c * l.length_squared()))
            }
        }
        sum * le * light.area() / 16.
    }
    fn ray(&self, mut x: V, mut d: V, g: &mut StdRng, flux: Option<&Flux>) -> V {
        let mut sum = V::ZERO;
        let mut weight = V::ONE;
        let mut abs = V::ZERO;
        for depth in 0..28 {
            let Some(h) = self.trace(x, d) else {
                return sum + weight * self.env(d);
            };
            weight *= atten(abs, h.z);
            let m = &self.mats[h.id];
            let entering = h.n.dot(d) < 0.;
            let n = if entering { h.n } else { -h.n };
            let c = -n.dot(d);
            x = h.p;
            match m.kind.as_str() {
                "light" => return sum + weight * m.base,
                "dielectric" => {
                    let r = if entering { 1. / m.ior } else { m.ior };
                    if let Some(t) = scatter(-d, n, r) {
                        let f = fresnel(c, 1. / r);
                        if self.slab {
                            weight *= 1. - f
                        } else if self.sky.is_some()
                            && depth == 0
                            && self.trace(x, d.reflect(n)).is_none()
                        {
                            sum += weight * self.env(d.reflect(n)) * f;
                            weight *= 1. - f;
                        } else if g.random::<f64>() < f {
                            d = d.reflect(n);
                            continue;
                        }
                        if m.abs != V::ZERO {
                            abs = if m.inside == entering { m.abs } else { V::ZERO }
                        }
                        d = t;
                    } else {
                        d = d.reflect(n)
                    }
                }
                "wood" => {
                    let albedo = rgb(m.tex.as_ref().unwrap(), h.uv * m.tiles);
                    let cache = flux.unwrap();
                    let e = Flux::index(cache.n, x).map_or(0., |i| cache.values[i]);
                    let (light, le) = self.light.unwrap();
                    let l = light.at(pair(g)) - x;
                    let direct = if self
                        .trace(x, l.normalize())
                        .is_some_and(|v| self.mats[v.id].kind == "light")
                    {
                        le * (light.area() * l.normalize().dot(light.n()).abs() * l.normalize().y
                            / l.length_squared())
                    } else {
                        V::ZERO
                    };
                    return sum + weight * albedo * (V::splat(e) + direct) / PI;
                }
                "roughconductor" => {
                    sum += weight * self.area(h, n, d, m);
                    if n.y < 0.8 || depth > 5 {
                        return sum;
                    }
                    weight *= metal(m, c);
                    d = d.reflect(n);
                }
                "glint" => {
                    let slope = m.map.as_ref().unwrap().eval(h.uv * m.tiles)[0];
                    let norm = (n + h.s * slope.x + n.cross(h.s) * slope.y).normalize();
                    d = d.reflect(norm);
                    if d.dot(n) <= 0. {
                        return sum;
                    }
                    weight *= m.base.lerp(V::ONE, (1. - c).powi(5));
                    if depth >= 2 {
                        return sum + weight * self.env(d);
                    }
                }
                "coating" => {
                    let f = fresnel(c, m.ior);
                    let reflected = d.reflect(n);
                    let air = self.trace(x, reflected);
                    let clear = match air {
                        None => self.env(reflected),
                        Some(q) => self.base(q) * self.sky.as_ref().unwrap().diffuse(q.n),
                    };
                    sum += weight * clear * f;
                    let ct = (1. - (1. - c * c) / m.ior.powi(2)).sqrt();
                    let uv = pair(g);
                    let w = U::from_angle(TAU * uv.y) * (-(1. - uv.x).ln()).sqrt() * m.alpha;
                    let micro = (n + h.s * w.x + n.cross(h.s) * w.y).normalize();
                    let transmitted = scatter(-d, n, 1. / m.ior).unwrap();
                    let bounce = transmitted.reflect(micro);
                    let Some(out) = scatter(-bounce, n, m.ior) else {
                        return sum;
                    };
                    weight *= metal(m, -transmitted.dot(micro))
                        * atten(
                            m.abs,
                            m.thickness * (1. / ct + 1. / bounce.dot(n).max(0.01)),
                        )
                        * (1. - f)
                        * (1. - fresnel(bounce.dot(n), 1. / m.ior));
                    d = out;
                }
                _ => {
                    if self.slab {
                        return sum;
                    }
                    let albedo = self.base(h);
                    let l = sample_dir(n, pair(g));
                    let occ = self.trace(x, l).map_or(1., |q| {
                        if self.mats[q.id].kind == "dielectric" {
                            0.74
                        } else {
                            0.14
                        }
                    });
                    let diffuse = self.sky.as_ref().unwrap().diffuse(n);
                    sum += weight * albedo * diffuse * occ;
                    if m.kind != "roughplastic" || depth > 1 {
                        return sum;
                    }
                    let uv = pair(g);
                    let w = U::from_angle(TAU * uv.y) * (-(1. - uv.x).ln()).sqrt() * m.alpha;
                    let normal = (n + h.s * w.x + n.cross(h.s) * w.y).normalize();
                    weight *= fresnel(c, 1.5);
                    d = d.reflect(normal);
                    if d.dot(n) <= 0. {
                        return sum;
                    }
                }
            }
            if weight.max_element() < 0.0001 {
                break;
            }
        }
        sum
    }
    fn base(&self, h: Hit) -> V {
        let m = &self.mats[h.id];
        let q = (h.uv * (2. * m.tiles)).floor();
        if m.kind == "checker" && (q.x + q.y).rem_euclid(2.) >= 1. {
            m.other
        } else {
            m.base
        }
    }
}
pub fn render(a: &Args, doc: &Value) -> Result<()> {
    if a.variant != "beauty" {
        return Err("Mesh studies use the beauty variant".into());
    }
    let start = Instant::now();
    let dir = Path::new(doc["source"].as_str().ok_or("source")?)
        .parent()
        .unwrap();
    let s = Scene::load(doc, dir, a.scene == "slab")?;
    if doc["transport"].is_string() {
        return rooms::render(&s, a, doc, start);
    }
    let flux = s.slab.then(|| Flux::build(&s, a));
    let w = a.width;
    let h = (w as f64 * num(&doc["camera"]["height"], 1.) / num(&doc["camera"]["width"], 1.))
        .round() as usize;
    let pixels: Vec<_> = (0..w * h)
        .into_par_iter()
        .map(|i| {
            let mut g = StdRng::seed_from_u64(a.seed ^ (i as u64).wrapping_mul(0x9e3779b97f4a7c15));
            let mut total = V::ZERO;
            let offset = pair(&mut g);
            for k in 0..a.spp {
                let jitter = (offset
                    + U::new(
                        k as f64 / a.spp as f64,
                        (k as u32).reverse_bits() as f64 / 4294967296.,
                    ))
                .fract();
                let uv = (U::new((i % w) as _, (i / w) as _) + jitter) / U::new(w as _, h as _);
                let v = s.ray(s.cam.eye, s.cam.ray(uv.x, uv.y), &mut g, flux.as_ref());
                total += if s.sky.is_some() {
                    v.min(V::splat(16.))
                } else {
                    v
                }
            }
            total / a.spp as f64
        })
        .collect();
    let path = a.out.join(&a.scene);
    save(&path, w, h, &pixels)?;
    let meta = json!({"scene":a.scene,"width":w,"height":h,"samples":a.spp,"threads":a.threads,"seed":a.seed,"triangles":s.faces.len(),"source":doc["source"],"seconds":start.elapsed().as_secs_f64(),"light_paths":if s.slab{a.grid*a.grid}else{0},"mean":(pixels.iter().sum::<V>()/(w*h)as f64).to_array()});
    fs::write(
        path.with_extension("json"),
        serde_json::to_string_pretty(&meta)?,
    )?;
    println!("{meta}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn constant_sky_retains_diffuse_energy() {
        let s = Sky {
            im: image::Rgb32FImage::from_pixel(128, 64, image::Rgb([0.5; 3])),
            inv: M::IDENTITY,
            scale: 2.,
            irradiance: [V::ZERO; 9],
        }
        .prepare();
        for n in [V::X, -V::Y, V::Z, V::ONE.normalize()] {
            assert!((s.diffuse(n) - V::ONE).length() < 0.002);
            assert_eq!(s.eval(n), V::ONE)
        }
    }
    #[test]
    fn camera_and_transforms() {
        for name in [
            "curved", "water", "teapot", "testball", "slab", "shoes", "kettle",
        ] {
            let d: Value =
                serde_json::from_slice(&fs::read(format!("scenes/studies/{name}.json")).unwrap())
                    .unwrap();
            let c = Camera::new(&d["camera"]);
            assert!(c.f.dot(c.r).abs() < 1e-5 && c.f.dot(c.u).abs() < 1e-5);
            for o in d["objects"].as_array().unwrap() {
                assert!(matrix(&o["matrix"]).determinant().abs() > 1e-9);
                if o["kind"] == "dielectric" {
                    assert!(num(&o["ior"], 0.) > 0.)
                }
            }
        }
    }
    #[test]
    fn tea_boundaries() {
        let d: Value =
            serde_json::from_str(include_str!("../../scenes/studies/teapot.json")).unwrap();
        let objects = d["objects"].as_array().unwrap();
        for side in ["interior", "exterior"] {
            let o = objects.iter().find(|o| o["side"] == side).unwrap();
            let w = atten(vec3(&o["absorption"]), 3.);
            assert!(w.x > w.y && w.y > w.z && w.z > 0.);
        }
    }
}
