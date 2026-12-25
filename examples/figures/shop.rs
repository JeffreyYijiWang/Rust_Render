use super::*;
#[cfg(feature = "gpu")]
#[path = "optical.rs"]
pub(super) mod optical;
#[path = "shop_sms.rs"]
mod shop_sms;
#[path = "shop_volume.rs"]
mod shop_volume;
use shop_volume::Medium;
#[path = "studies.rs"]
pub(super) mod studies;

use std::sync::Arc;
#[derive(Clone, Copy)]
struct Vertex {
    p: V,
    n: V,
    uv: U,
}
struct Tri {
    a: Vertex,
    b: Vertex,
    c: Vertex,
    id: usize,
}
impl Tri {
    fn centroid(&self) -> V {
        (self.a.p + self.b.p + self.c.p) / 3.
    }
    fn intersect(&self, o: V, d: V, t: f64) -> Option<Hit> {
        let e = self.b.p - self.a.p;
        let f = self.c.p - self.a.p;
        let h = d.cross(f);
        let det = h.dot(e);
        if det.abs() < 1e-12 {
            return None;
        }
        let q = o - self.a.p;
        let u = q.dot(h) / det;
        if !(0. ..=1.).contains(&u) {
            return None;
        }
        let k = q.cross(e);
        let v = k.dot(d) / det;
        if v < 0. || u + v > 1. {
            return None;
        }
        let z = f.dot(k) / det;
        if z < 0.0001 || z >= t {
            return None;
        }
        let w = 1. - u - v;
        let n = (self.a.n * w + self.b.n * u + self.c.n * v).normalize();
        let uv = self.a.uv * w + self.b.uv * u + self.c.uv * v;
        let b = self.b.uv - self.a.uv;
        let c = self.c.uv - self.a.uv;
        let tangent = (e * c.y - f * b.y) * b.perp_dot(c).signum();
        let s = (tangent - n * n.dot(tangent))
            .try_normalize()
            .unwrap_or_else(|| n.any_orthonormal_vector());
        Some(Hit {
            p: o + d * z,
            n,
            s,
            uv,
            id: self.id,
            z,
        })
    }
}
#[derive(Clone, Copy)]
struct Hit {
    p: V,
    n: V,
    s: V,
    uv: U,
    id: usize,
    z: f64,
}
fn obj(path: &Path, id: usize, faces: &mut Vec<Tri>) -> Result<()> {
    let (mut p, mut n, mut uv) = (vec![], vec![], vec![]);
    for line in fs::read_to_string(path)?.lines() {
        let mut words = line.split_whitespace();
        let op = words.next();
        match op {
            Some("v" | "vn" | "vt") => {
                let mut val =
                    || -> Result<f64> { Ok(words.next().ok_or("invalid vertex")?.parse()?) };
                let (x, y) = (val()?, val()?);
                match op {
                    Some("vt") => uv.push(U::new(x, 1. - y)),
                    Some("vn") => n.push(V::new(x, y, val()?)),
                    _ => p.push(V::new(x, y, val()?)),
                }
            }
            Some("f") => {
                let verts = words
                    .map(|v| -> Result<Vertex> {
                        let mut it = v.split('/');
                        let mut next = || -> Result<usize> {
                            Ok(it
                                .next()
                                .ok_or("missing index")?
                                .parse::<usize>()?
                                .checked_sub(1)
                                .ok_or("zero index")?)
                        };
                        Ok(Vertex {
                            p: *p.get(next()?).ok_or("position")?,
                            uv: *uv.get(next()?).ok_or("uv")?,
                            n: *n.get(next()?).ok_or("normal")?,
                        })
                    })
                    .collect::<Result<Vec<_>>>()?;
                for c in 2..verts.len() {
                    faces.push(Tri {
                        a: verts[0],
                        b: verts[c - 1],
                        c: verts[c],
                        id,
                    })
                }
            }
            _ => {}
        }
    }
    Ok(())
}
struct Node {
    lo: V,
    hi: V,
    range: std::ops::Range<usize>,
    children: Option<Box<[Node; 2]>>,
}
impl Node {
    fn build(f: &mut [Tri], start: usize) -> Self {
        let (mut lo, mut hi) = (V::splat(f64::INFINITY), V::splat(f64::NEG_INFINITY));
        for t in f.iter() {
            for v in [t.a, t.b, t.c] {
                lo = lo.min(v.p);
                hi = hi.max(v.p)
            }
        }
        let range = start..start + f.len();
        let children = if f.len() <= 6 {
            None
        } else {
            let k = (hi - lo).max_position();
            let m = f.len() / 2;
            f.select_nth_unstable_by(m, |a, b| a.centroid()[k].total_cmp(&b.centroid()[k]));
            let (a, b) = f.split_at_mut(m);
            Some(Box::new([Self::build(a, start), Self::build(b, start + m)]))
        };
        Self {
            lo: lo - V::splat(1e-7),
            hi: hi + V::splat(1e-7),
            range,
            children,
        }
    }
    fn trace(&self, f: &[Tri], o: V, d: V, inv: V, best: &mut Option<Hit>) {
        let a = (self.lo - o) * inv;
        let b = (self.hi - o) * inv;
        let far = |h: &Option<Hit>| h.map_or(f64::INFINITY, |x| x.z);
        if a.min(b).max_element().max(0.) > a.max(b).min_element().min(far(best)) {
            return;
        }
        if let Some(c) = &self.children {
            for child in c.iter() {
                child.trace(f, o, d, inv, best)
            }
        } else {
            for t in &f[self.range.clone()] {
                if let Some(h) = t.intersect(o, d, far(best)) {
                    *best = Some(h)
                }
            }
        }
    }
}
struct Mat {
    base: V,
    tex: Option<image::RgbImage>,
    mask: Option<image::RgbImage>,
    map: Option<Arc<Slopes>>,
    tiles: f64,
    weight: f64,
    alpha: f64,
    window: bool,
    glass: bool,
    gold: bool,
    glint: bool,
    receiver: bool,
}
impl Mat {
    fn color(&self, h: Hit) -> V {
        self.tex.as_ref().map_or(self.base, |t| rgb(t, h.uv))
    }
    fn normal(&self, h: Hit) -> V {
        let Some(m) = &self.map else { return h.n };
        let q = m.eval(h.uv * self.tiles)[0];
        (h.n + h.s * q.x + h.n.cross(h.s) * q.y).normalize()
    }
}
struct Light {
    p: V,
    d: V,
    angle: f64,
    i: V,
    multi: bool,
}
impl Light {
    fn power(&self, w: V) -> V {
        if self.multi {
            return self.i;
        }
        let a = self.d.dot(w);
        if a < self.angle.cos() {
            return V::ZERO;
        }
        self.i * ((1. - a.min(1.).acos() / self.angle) * 4.).clamp(0., 1.)
    }
}
struct Shop {
    extinction: f64,
    camera: Camera,
    m: Vec<Mat>,
    lights: Vec<Light>,
    env: image::Rgb32FImage,
    rot: V,
    scale: V,
    tree: Node,
    f: Vec<Tri>,
}
const GOLD: V = V::new(1., 0.766, 0.336);
impl Shop {
    fn load(doc: &Value, dir: &Path) -> Result<Self> {
        let mut f = vec![];
        let mut m = vec![];
        let mut maps = std::collections::HashMap::new();
        for (id, o) in doc["objects"].as_array().unwrap().iter().enumerate() {
            obj(&dir.join(o["mesh"].as_str().unwrap()), id, &mut f)?;
            let flag = |key: &str| o["flags"].as_array().unwrap().iter().any(|v| v == key);
            let texture = |key: &str| -> Result<_> {
                Ok(o[key]
                    .as_str()
                    .map(|p| image::open(dir.join(p)).map(|im| im.into_rgb8()))
                    .transpose()?)
            };
            let map = if let Some(p) = o["normal"].as_str() {
                if !maps.contains_key(p) {
                    maps.insert(p, Arc::new(Slopes::load(&dir.join(p))?));
                }
                Some(maps[p].clone())
            } else {
                None
            };
            let glass = o["layers"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v == "dielectric");
            m.push(Mat {
                tex: texture("texture")?,
                mask: texture("mask")?,
                map,
                glass,
                window: glass && o["flags"].as_array().unwrap().is_empty(),
                gold: flag("caustic_caster_single"),
                glint: flag("glinty"),
                receiver: flag("caustic_receiver"),
                base: if o["base"].is_array() {
                    vec3(&o["base"])
                } else {
                    V::splat(0.5)
                },
                tiles: num(&o["tiles"], 1.),
                weight: num(&o["weight"], 0.),
                alpha: num(&o["alpha"], 0.),
            })
        }
        let lights = doc["lights"].as_array().unwrap();
        let e = &lights[0];
        let env = image::open(dir.join(e["properties"]["filename"].as_str().ok_or("env")?))?
            .into_rgb32f();
        let lights = lights[1..]
            .iter()
            .map(|l| Light {
                p: vec3(&l["p"]),
                d: vec3(&l["d"]),
                angle: num(&l["angle"], 180.).to_radians(),
                i: vec3(&l["color"]),
                multi: l["kind"] == "point",
            })
            .collect();
        Ok(Self {
            extinction: 0.,
            camera: Camera::new(&doc["camera"]),
            tree: Node::build(&mut f, 0),
            m,
            f,
            lights,
            env,
            rot: vec3(&e["d"]),
            scale: vec3(&e["color"]),
        })
    }
    fn sky(&self, d: V) -> V {
        let u = (d.x * self.rot.z - d.z * self.rot.x).atan2(-d.dot(self.rot)) / TAU;
        let v = d.y.clamp(-1., 1.).acos() / PI;
        self.scale
            * V::from(
                self.env
                    .get_pixel(
                        ((u.rem_euclid(1.) * self.env.width() as f64) as u32) % self.env.width(),
                        ((v * self.env.height() as f64) as u32).min(self.env.height() - 1),
                    )
                    .0
                    .map(f64::from),
            )
    }
    fn trace(&self, mut o: V, d: V, skip: bool) -> Option<Hit> {
        for _ in 0..12 {
            let mut best = None;
            self.tree.trace(&self.f, o, d, d.recip(), &mut best);
            let h = best?;
            let m = &self.m[h.id];
            if !(skip && m.window || m.mask.as_ref().is_some_and(|t| rgb(t, h.uv).x < 0.5)) {
                return Some(h);
            }
            o = h.p;
        }
        None
    }
    fn visible(&self, o: V, p: V) -> bool {
        self.trace(o, (p - o).normalize(), true)
            .is_none_or(|h| h.p.distance(o) + 0.001 >= p.distance(o))
    }

    fn shade(&self, mut o: V, mut d: V, max_depth: usize, medium: Option<&Medium>) -> [V; 3] {
        let mut out = [V::ZERO; 3];
        let mut inside = false;
        let mut w = V::ONE;
        for _ in 0..max_depth {
            let Some(h) = self.trace(o, d, false) else {
                out[0] += w * self.sky(d);
                break;
            };
            let m = &self.m[h.id];
            let n = m.normal(h);
            if inside && let Some(volume) = medium {
                let (glow, transmittance) = volume.gather(o, d, h.z);
                out[2] += w * glow;
                w *= transmittance;
            }
            let reflected = d.reflect(n);
            o = h.p;
            if m.glass {
                let r = if d.dot(h.n) < 0. { 1. / 1.504 } else { 1.504 };
                let f = if m.window {
                    0.035
                } else {
                    fresnel(n.dot(d).abs(), 1. / r)
                };
                if m.window || scatter(-d, n, r).is_some() {
                    out[0] += w * f * self.sky(reflected);
                    w *= 1. - f;
                    if !m.window {
                        if medium.is_some_and(|v| v.boundary(h.id)) {
                            inside = !inside;
                        }
                        d = scatter(-d, n, r).unwrap()
                    }
                } else {
                    d = reflected
                }
                continue;
            }
            if m.gold {
                w *= GOLD;
                d = reflected;
                continue;
            }
            let diffuse = m.color(h) * if m.glint { m.weight } else { 1. };
            let mut ordinary = diffuse * 0.18;
            let mut gloss = if m.glint {
                self.sky(reflected) * (1. - m.weight)
            } else {
                V::ZERO
            };
            for light in &self.lights {
                let l = (light.p - o).normalize();
                let power = light.power(-l);
                if power == V::ZERO || h.n.dot(l) <= 0. || !self.visible(o, light.p) {
                    continue;
                }
                let e = power / light.p.distance_squared(o);
                ordinary += diffuse * e * (h.n.dot(l) / PI);
                if m.glint || m.alpha > 0. {
                    let a = if m.glint { 0.065 } else { m.alpha };
                    let c = (l - d).normalize().dot(n).max(0.);
                    let dist = a * a / (PI * (1. + (a * a - 1.) * c * c).powi(2));
                    let v = e * dist / (4. * n.dot(-d).max(0.2));
                    if m.glint {
                        gloss += v * (1. - m.weight)
                    } else {
                        ordinary += v * 0.04
                    }
                }
            }
            out[0] += w * ordinary;
            out[1] += w * gloss;
            break;
        }
        out
    }
    // Launch flux from each active spotlight cone and the point inside the central plinth.
    fn photons(&self, a: &Args, height: usize) -> Vec<[V; 2]> {
        let c = &self.camera;
        let w = a.width;
        let count = a.grid * a.grid;
        let passes: Vec<_> = self
            .lights
            .par_iter()
            .enumerate()
            .map(|(id, l)| {
                let mut layer = vec![V::ZERO; w * height];
                let mut rng = StdRng::seed_from_u64(a.seed.wrapping_add(id as u64));
                let t = l.d.any_orthonormal_vector();
                let solid = TAU * (1. - l.angle.cos());
                for i in 0..count {
                    let uv = (U::new((i % a.grid) as _, (i / a.grid) as _) + pair(&mut rng))
                        / a.grid as f64;
                    let z = 1. - uv.x * (1. - l.angle.cos());
                    let v = U::from_angle(uv.y * TAU) * (1. - z * z).sqrt();
                    let mut d = z * l.d + v.x * t + v.y * l.d.cross(t);
                    let mut flux = l.power(d) * (solid / count as f64);
                    let mut o = l.p;
                    let steps = if l.multi { 2 } else { 1 };
                    for k in 0..=steps {
                        let Some(h) = self.trace(o, d, true) else {
                            break;
                        };
                        let m = &self.m[h.id];
                        o = h.p;
                        if k == steps {
                            if !m.receiver {
                                break;
                            }
                            let r = o - c.eye;
                            let depth = r.dot(c.f);
                            if depth <= 0. {
                                break;
                            }
                            let x = ((1. + r.dot(c.r) / (depth * c.r.length_squared()))
                                * 0.5
                                * w as f64)
                                .floor() as i32;
                            let y = ((1. - r.dot(c.u) / (depth * c.u.length_squared()))
                                * 0.5
                                * height as f64)
                                .floor() as i32;
                            if x < 0
                                || y < 0
                                || x >= w as i32
                                || y >= height as i32
                                || !self.visible(c.eye, o)
                            {
                                break;
                            }
                            let projected = 4. * c.r.length() * c.u.length() * depth * depth
                                / (w * height) as f64;
                            layer[x as usize + w * y as usize] += flux
                                * m.color(h)
                                * (depth * r.dot(h.n).abs()
                                    / (PI * projected * r.length_squared()));
                            break;
                        }
                        let n = m.normal(h);
                        if !l.multi && m.gold {
                            d = d.reflect(n);
                            flux *= GOLD
                        } else if l.multi && m.glass {
                            let r = if k == 0 { 1. / 1.504 } else { 1.504 };
                            let Some(q) = scatter(-d, n, r) else { break };
                            flux *= 1. - fresnel(d.dot(n).abs(), 1. / r);
                            d = q
                        } else {
                            break;
                        }
                    }
                }
                (l.multi as usize, layer)
            })
            .collect();
        let mut result = vec![[V::ZERO; 2]; w * height];
        for (idx, pass) in passes {
            for (pixel, e) in result.iter_mut().zip(pass) {
                pixel[idx] += e
            }
        }
        for step in [1, w, 1, w, 1, w] {
            let src = result.clone();
            for i in w..w * (height - 1) {
                for k in 0..2 {
                    result[i][k] = (src[i - step][k] + src[i][k] * 2. + src[i + step][k]) * 0.25
                }
            }
        }
        result
    }
}
pub fn render(a: &Args, doc: &Value, dir: &Path, path: &Path) -> Result<()> {
    if !matches!(
        a.variant.as_str(),
        "layers" | "beauty" | "camera" | "sms-layers" | "caustics" | "combine" | "volume"
    ) {
        return Err(
            "Use layers, beauty, sms-layers, camera, caustics, volume or combine for the shop"
                .into(),
        );
    }
    let start = Instant::now();
    let mut s = Shop::load(doc, dir)?;
    let w = a.width;
    let h = a
        .height
        .unwrap_or_else(|| (w as f64 * 940. / 1920.).round() as usize);
    if a.height.is_some() {
        s.camera.u = s.camera.u.normalize() * (s.camera.r.length() * h as f64 / w as f64);
    }
    let max_depth = a.max_depth.unwrap_or(10);

    let pieces = |variant: &str| a.out.join(format!("{}-{variant}-{}", a.scene, a.seed));
    let read = |variant: &str, names: [&str; 2]| -> Result<(Vec<[V; 2]>, Value)> {
        let base = pieces(variant);
        let meta: Value = serde_json::from_slice(&fs::read(base.with_extension("json"))?)?;
        if meta["width"] != w
            || meta["height"] != h
            || meta["max_depth"] != max_depth
            || meta["spp"] != a.spp
            || (variant == "caustics" && meta["rays_per_light"] != a.grid * a.grid)
        {
            return Err("Shop pass settings mismatch".into());
        }
        let mut results = vec![[V::ZERO; 2]; w * h];
        for (k, name) in names.iter().enumerate() {
            let image = image::open(
                a.out
                    .join(format!("{}-{variant}-{}-{name}.exr", a.scene, a.seed)),
            )?
            .into_rgb32f();
            if image.dimensions() != (w as u32, h as u32) {
                return Err("Shop pass size mismatch".into());
            }
            for (dst, src) in results.iter_mut().zip(image.pixels()) {
                dst[k] = V::from_array(src.0.map(f64::from));
            }
        }
        Ok((results, meta))
    };
    let mut volume_pass = Vec::new();
    let ordinary: Vec<_> = if a.variant == "volume" {
        if !a.sigma_s.is_finite() || a.sigma_s <= 0. {
            return Err("Expected positive finite --sigma-s".into());
        }
        let mut base = read("camera", ["ordinary", "glints"])?.0;
        s.extinction = a.sigma_s;
        let medium = Medium::build(&s, doc, a)?;
        volume_pass = vec![V::ZERO; w * h];
        base.par_iter_mut()
            .zip(volume_pass.par_iter_mut())
            .enumerate()
            .for_each(|(i, (pixel, glow))| {
                if !medium.contains_pixel(i % w, i / w, w, h) {
                    return;
                }
                let mut rng =
                    StdRng::seed_from_u64(a.seed ^ (i as u64).wrapping_mul(0x9e3779b97f4a7c15));
                *pixel = [V::ZERO; 2];
                for _ in 0..a.spp {
                    let uv = (U::new((i % w) as _, (i / w) as _) + pair(&mut rng))
                        / U::new(w as _, h as _);
                    let sample = s.shade(
                        s.camera.eye,
                        s.camera.ray(uv.x, uv.y),
                        max_depth,
                        Some(&medium),
                    );
                    for k in 0..2 {
                        pixel[k] += sample[k] / a.spp as f64;
                    }
                    *glow += sample[2] / a.spp as f64;
                }
            });
        base
    } else if a.variant == "combine" {
        read("camera", ["ordinary", "glints"])?.0
    } else if a.variant == "caustics" {
        vec![]
    } else {
        (0..w * h)
            .into_par_iter()
            .map(|i| {
                let mut rng =
                    StdRng::seed_from_u64(a.seed ^ (i as u64).wrapping_mul(0x9e3779b97f4a7c15));
                let mut v = [V::ZERO; 2];
                for _ in 0..a.spp {
                    let uv = (U::new((i % w) as _, (i / w) as _) + pair(&mut rng))
                        / U::new(w as _, h as _);
                    let sample = s.shade(s.camera.eye, s.camera.ray(uv.x, uv.y), max_depth, None);
                    for k in 0..2 {
                        v[k] += sample[k] / a.spp as f64
                    }
                }
                v
            })
            .collect()
    };
    let (caustics, solver) = match a.variant.as_str() {
        "camera" => (vec![], Value::Null),
        "combine" => {
            let (pixels, meta) = read("caustics", ["single", "multi"])?;
            (pixels, meta["solver"].clone())
        }
        "sms-layers" | "caustics" | "volume" => s.manifold(a, h, doc)?,
        _ => (s.photons(a, h), Value::Null),
    };
    let mut sum = vec![V::ZERO; w * h];
    let mut means = vec![];
    for (i, name) in ["ordinary", "glints", "single", "multi"].iter().enumerate() {
        if i < 2 && a.variant == "caustics" {
            continue;
        }
        if i == 2 && a.variant == "camera" {
            break;
        }
        let pixels: Vec<_> = if i < 2 { &ordinary } else { &caustics }
            .iter()
            .map(|a| a[i % 2])
            .collect();
        means.push(
            pixels
                .iter()
                .sum::<V>()
                .to_array()
                .map(|x| x / (w * h) as f64),
        );
        for (p, v) in sum.iter_mut().zip(&pixels) {
            *p += v
        }
        if a.variant != "beauty" {
            save(
                &path.with_file_name(format!(
                    "{}-{name}",
                    path.file_name().unwrap().to_string_lossy()
                )),
                w,
                h,
                &pixels,
            )?
        }
    }
    if !volume_pass.is_empty() {
        means.push(
            volume_pass
                .iter()
                .sum::<V>()
                .to_array()
                .map(|v| v / (w * h) as f64),
        );
        for (p, g) in sum.iter_mut().zip(&volume_pass) {
            *p += *g;
        }
        save(
            &a.out.join(format!("{}-volume-{}-scatter", a.scene, a.seed)),
            w,
            h,
            &volume_pass,
        )?;
    }
    save(path, w, h, &sum)?;
    let method = match a.variant.as_str() {
        "volume" => "seeded SMS, rough glints and isotropic single scattering in the pedestal",
        "camera" => "direct and environment, rough glints",
        "caustics" => "seeded specular manifold solve",
        "combine" | "sms-layers" => {
            "direct and environment, rough glints, seeded specular manifold solve"
        }
        _ => "direct and environment, rough glints, forward flux",
    };
    let data = json!({"status":"partial","method":method,"sigma_s":s.extinction,"solver":solver,"variant":a.variant,"scene":a.scene,"width":w,"height":h,"seed":a.seed,"threads":a.threads,"spp":a.spp,"max_depth":max_depth,"rays_per_light":if a.variant=="camera"{0}else{a.grid*a.grid},"triangles":s.f.len(),"seconds":start.elapsed().as_secs_f64(),"layer_means":means,"nonfinite":0});
    fs::write(
        path.with_extension("json"),
        serde_json::to_string_pretty(&data)?,
    )?;
    println!("{data}");
    Ok(())
}
