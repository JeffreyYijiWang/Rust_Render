//! Mesh portraits and light transport for the imported closed rooms.
use super::*;
use glam::Vec3;

struct Light {
    plane: Plane,
    le: V,
}
fn lights(doc: &Value) -> Vec<Light> {
    if let Some(list) = doc["lights"].as_array() {
        return list
            .iter()
            .map(|o| Light {
                plane: Plane::load(o),
                le: vec3(&o["le"]),
            })
            .collect();
    }
    doc["objects"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["kind"] == "light")
        .map(|o| {
            let m = matrix(&o["matrix"]);
            Light {
                plane: Plane {
                    p: vec3(&o["p"]),
                    u: m.x_axis,
                    v: m.y_axis,
                },
                le: vec3(&o["color"]),
            }
        })
        .collect()
}
fn portrait(s: &Scene, ls: &[Light], background: f64, d: V, g: &mut StdRng) -> V {
    let Some(h) = s.trace(s.cam.eye, d) else {
        return V::splat(background);
    };
    let n = if h.n.dot(d) > 0. { -h.n } else { h.n };
    let w = sample_dir(n, pair(g));
    let mut e = if s.trace(h.p, w).is_none() {
        V::splat(PI * background)
    } else {
        V::ZERO
    };
    for l in ls {
        let v = l.plane.at(pair(g)) - h.p;
        let w = v.normalize();
        let cos = w.dot(n).max(0.) * (-w.dot(l.plane.n())).max(0.);
        if cos > 0.
            && s.trace(h.p, w)
                .is_none_or(|q| q.z * q.z >= v.length_squared())
        {
            e += l.le * (cos * l.plane.area() / v.length_squared())
        }
    }
    s.mats[h.id].base * e / PI
}

// Separate each object's opposing faces to prevent light leaking through thin walls.
fn face(n: V) -> usize {
    let i = n.abs().max_position();
    2 * i + usize::from(n[i] < 0.)
}
fn uv(p: V, k: usize) -> U {
    U::new(p[(k / 2 + 1) % 3], p[(k / 2 + 2) % 3])
}
#[derive(Clone)]
struct Tile {
    lo: U,
    w: usize,
    h: usize,
    offset: usize,
}
struct Film {
    tiles: Vec<Tile>,
    scale: f64,
    len: usize,
}
impl Film {
    fn new(s: &Scene, scale: f64) -> Self {
        let count = s.mats.len() * 6;
        let mut lo = vec![U::splat(f64::INFINITY); count];
        let mut hi = vec![U::splat(f64::NEG_INFINITY); count];
        for t in &s.faces {
            if s.mats[t.id].kind != "diffuse" {
                continue;
            }
            for k in [face(t.a.n), face(t.b.n), face(t.c.n)] {
                let id = t.id * 6 + k;
                for v in [t.a, t.b, t.c] {
                    let p = uv(v.p, k) * scale;
                    lo[id] = lo[id].min(p);
                    hi[id] = hi[id].max(p);
                }
            }
        }
        let mut len = 0;
        let tiles = lo
            .into_iter()
            .zip(hi)
            .map(|(a, b)| {
                let wh = (b - a).ceil();
                let w = wh.x as usize + 4;
                let h = wh.y as usize + 4;
                let offset = len;
                len += w * h;
                Tile {
                    lo: a - U::splat(1.5),
                    w,
                    h,
                    offset,
                }
            })
            .collect();
        // A single polygon can be lit on both sides (e.g. a hollow lamp).
        Self {
            tiles,
            scale,
            len: len * 2,
        }
    }
    fn taps(&self, h: Hit, incoming: V) -> [(usize, f32); 4] {
        let k = face(h.n);
        let side = if h.n.dot(incoming) > 0. {
            self.len / 2
        } else {
            0
        };
        self.project(h.id, h.p, k, side)
    }
    fn project(&self, id: usize, point: V, k: usize, side: usize) -> [(usize, f32); 4] {
        let t = &self.tiles[id * 6 + k];
        let p = uv(point, k) * self.scale - t.lo;
        let i = side + t.offset + (p.x as usize).min(t.w - 2) + (p.y as usize).min(t.h - 2) * t.w;
        let a = p.x.fract() as f32;
        let b = p.y.fract() as f32;
        [
            (i, (1. - a) * (1. - b)),
            (i + 1, a * (1. - b)),
            (i + t.w, (1. - a) * b),
            (i + t.w + 1, a * b),
        ]
    }
    // Integrate the same bilinear splat as the photons over receiver geometry.
    // Photon counts would erase real shadows. Triangle area is independent of lighting.
    fn cover_triangle(&self, t: &Tri, coverage: &mut [f32]) {
        let e = t.b.p - t.a.p;
        let f = t.c.p - t.a.p;
        let area = 0.5 * e.cross(f).length() * self.scale.powi(2);
        if area == 0. {
            return;
        }
        // Two centroids per full barycentric grid cell, one along its diagonal.
        let steps = (2. * self.scale * e.length().max(f.length()))
            .ceil()
            .max(1.) as usize;
        let inv = 1. / steps as f64;
        let da = area * inv * inv;
        for j in 0..steps {
            for i in 0..steps - j {
                for offset in [1. / 3., 2. / 3.] {
                    if i + j + 1 == steps && offset > 0.5 {
                        continue;
                    }
                    let u = (i as f64 + offset) * inv;
                    let v = (j as f64 + offset) * inv;
                    let n = (t.a.n * (1. - u - v) + t.b.n * u + t.c.n * v).normalize();
                    let p = t.a.p + e * u + f * v;
                    let k = face(n);
                    let projected = (da * n[k / 2].abs()) as f32;
                    for (idx, w) in self.project(t.id, p, k, 0) {
                        coverage[idx] += projected * w;
                    }
                }
            }
        }
    }
    fn blur<T>(&self, pixels: &mut [T], passes: usize)
    where
        T: Copy + std::ops::Add<Output = T> + std::ops::Mul<f32, Output = T>,
    {
        for pixels in pixels.chunks_mut(self.len / 2) {
            for _ in 0..passes {
                for axis in 0..2 {
                    let src = pixels.to_vec();
                    for tile in &self.tiles {
                        let stride = if axis == 0 { 1 } else { tile.w };
                        for j in 1..tile.h - 1 {
                            for x in 1..tile.w - 1 {
                                let i = tile.offset + j * tile.w + x;
                                pixels[i] =
                                    (src[i - stride] + src[i] * 2. + src[i + stride]) * 0.25;
                            }
                        }
                    }
                }
            }
        }
    }
}
struct Cache {
    film: Film,
    data: Vec<Vec3>,
    coverage: Vec<f32>,
}
impl Cache {
    fn accumulate_lengths(&mut self) {
        let stride = self.film.len;
        for layer in 1..self.data.len() / stride {
            let (prev, current) = self.data.split_at_mut(layer * stride);
            for (dst, src) in current.iter_mut().zip(&prev[prev.len() - stride..]) {
                *dst += *src;
            }
        }
    }
    fn eval(&self, h: Hit, incoming: V, eye_bounces: usize) -> V {
        // Direct lighting uses two edges. Each previous camera interaction
        // removes one edge from the photon's remaining path budget.
        let Some(end) = self
            .data
            .len()
            .checked_sub((eye_bounces + 1) * self.film.len)
        else {
            return V::ZERO;
        };
        let mut flux = Vec3::ZERO;
        let mut area = 0.;
        for (i, w) in self.film.taps(h, incoming) {
            flux += self.data[end + i] * w;
            area += self.coverage[i % self.coverage.len()] * w;
        }
        (flux / area.max(1e-6)).as_dvec3()
    }
}
// Return the scattered direction and the radiance conversion for camera paths.
// Forward photons carry flux, so they only use the direction.
fn glass(d: V, n: V, ior: f64, g: &mut StdRng) -> (V, f64) {
    let eta = if d.dot(n) < 0. { ior } else { 1. / ior };
    if g.random::<f64>() < fresnel(d.dot(n).abs(), eta) {
        return (d.reflect(n), 1.);
    }
    if eta == 1. {
        return (d, 1.);
    }
    match scatter(-d, n, 1. / eta) {
        Some(w) => (w, 1. / (eta * eta)),
        None => (d.reflect(n), 1.),
    }
}
fn glossy(d: V, h: Hit, alpha: f64, g: &mut StdRng) -> V {
    let uv = pair(g);
    let p = U::from_angle(TAU * uv.x) * alpha * (-(1. - uv.y).ln()).sqrt();
    let n = (h.n + h.s * p.x + h.n.cross(h.s) * p.y).normalize();
    let w = d.reflect(n);
    if w.dot(h.n) * d.dot(h.n) < 0. {
        w
    } else {
        d.reflect(h.n)
    }
}
#[derive(serde::Deserialize)]
struct PhotonSettings {
    max_depth: usize,
    #[serde(default)]
    photon_map: MapSettings,
}

// Sampling defaults are shared by all rooms and never scale radiance.
#[derive(serde::Deserialize)]
#[serde(default)]
struct MapSettings {
    photons_per_texel: f64,
    indirect_stride: f64,
    memory_mib: usize,
}
impl Default for MapSettings {
    fn default() -> Self {
        Self {
            photons_per_texel: 8.,
            indirect_stride: 4.,
            memory_mib: 4096,
        }
    }
}
fn photons(s: &Scene, ls: &[Light], a: &Args, settings: PhotonSettings) -> Result<[Cache; 2]> {
    let count = a.grid * a.grid;
    let cfg = settings.photon_map;
    if settings.max_depth < 2 || cfg.photons_per_texel < 1. || cfg.indirect_stride < 1. {
        return Err(
            "Photon rooms need max_depth >= 2 and positive map settings of at least 1".into(),
        );
    }
    let layers = settings.max_depth - 1;
    let receiver_area: f64 = s
        .faces
        .iter()
        .filter(|t| s.mats[t.id].kind == "diffuse")
        .map(|t| 0.5 * (t.b.p - t.a.p).cross(t.c.p - t.a.p).length())
        .sum();
    // Common sampling budget in projected texels, independent of scene name
    // and world units. Indirect lighting uses a lower spatial frequency.
    if !receiver_area.is_finite() || receiver_area <= 0. {
        return Err("Photon room has no diffuse receiver area".into());
    }
    let scale = ((count as f64 / cfg.photons_per_texel).min((a.width * a.width) as f64 * 2.)
        / receiver_area)
        .sqrt();
    let fine = Film::new(s, scale);
    let rough = Film::new(s, scale / cfg.indirect_stride);
    // Fixed partitioning keeps random streams stable across thread counts.
    const STREAMS: usize = 6;
    let bytes = (fine.len + rough.len)
        .saturating_mul(layers)
        .saturating_mul(size_of::<Vec3>())
        .saturating_mul(STREAMS);
    if bytes > cfg.memory_mib.saturating_mul(1024 * 1024) {
        return Err(
            "Photon maps exceed photon_map.memory_mib. Increase photons_per_texel or lower --grid."
                .into(),
        );
    }
    let passes: Vec<_> = (0..STREAMS)
        .into_par_iter()
        .map(|worker| {
            let mut data = [
                vec![Vec3::ZERO; fine.len * layers],
                vec![Vec3::ZERO; rough.len * layers],
            ];
            let mut g = StdRng::seed_from_u64(a.seed + worker as u64);
            for i in (worker..count).step_by(STREAMS) {
                let light = &ls[i % ls.len()];
                let plane = light.plane;
                let mut o = plane.at(pair(&mut g));
                let mut d = sample_dir(plane.n(), pair(&mut g));
                let mut flux = light.le * (plane.area() * PI * ls.len() as f64 / count as f64);
                let mut indirect = false;
                for depth in 0..layers {
                    let Some(h) = s.trace(o, d) else { break };
                    let m = &s.mats[h.id];
                    o = h.p;
                    match m.kind.as_str() {
                        "dielectric" => d = glass(d, h.n, m.ior, &mut g).0,
                        "roughconductor" => {
                            flux *= metal(m, d.dot(h.n).abs());
                            d = glossy(d, h, m.alpha, &mut g);
                            indirect = true
                        }
                        "diffuse" => {
                            let film = if indirect { &rough } else { &fine };
                            let k = face(h.n) / 2;
                            let v = (flux * (film.scale.powi(2) * h.n[k].abs())).as_vec3();
                            for (idx, w) in film.taps(h, d) {
                                data[indirect as usize][depth * film.len + idx] += v * w
                            }
                            let n = if h.n.dot(d) < 0. { h.n } else { -h.n };
                            d = sample_dir(n, pair(&mut g));
                            flux *= m.base;
                            indirect = true
                        }
                        _ => break,
                    }
                    if depth >= 3 {
                        if g.random::<f64>() > 0.65 {
                            break;
                        }
                        flux /= 0.65
                    }
                }
            }
            data
        })
        .collect();
    let mut passes = passes.into_iter();
    let [fine_data, rough_data] = passes.next().unwrap();
    let mut maps = [
        Cache {
            data: fine_data,
            coverage: vec![0.; fine.len / 2],
            film: fine,
        },
        Cache {
            data: rough_data,
            coverage: vec![0.; rough.len / 2],
            film: rough,
        },
    ];
    for pass in passes {
        for (cache, v) in maps.iter_mut().zip(pass) {
            for (dst, src) in cache.data.iter_mut().zip(v) {
                *dst += src
            }
        }
    }
    for (k, map) in maps.iter_mut().enumerate() {
        for t in &s.faces {
            if s.mats[t.id].kind == "diffuse" {
                map.film.cover_triangle(t, &mut map.coverage);
            }
        }
        let passes = if k == 0 { 3 } else { 5 };
        map.film.blur(&mut map.coverage, passes);
        map.film.blur(&mut map.data, passes);
        // Each layer now gathers all photon lengths up to its own length.
        map.accumulate_lengths();
    }
    Ok(maps)
}
fn room(s: &Scene, cache: &[Cache; 2], mut d: V, g: &mut StdRng) -> V {
    let mut o = s.cam.eye;
    let mut weight = V::ONE;
    for depth in 0..=cache[0].data.len() / cache[0].film.len {
        let Some(h) = s.trace(o, d) else { break };
        o = h.p;
        let m = &s.mats[h.id];
        match m.kind.as_str() {
            "light" => {
                return weight * m.base;
            }
            "dielectric" => {
                let (w, scale) = glass(d, h.n, m.ior, g);
                d = w;
                weight *= scale;
            }
            "roughconductor" => {
                weight *= metal(m, d.dot(h.n).abs());
                d = glossy(d, h, m.alpha, g)
            }
            _ => {
                return weight * m.base * (cache[0].eval(h, d, depth) + cache[1].eval(h, d, depth))
                    / PI;
            }
        }
    }
    V::ZERO
}
pub(super) fn render(s: &Scene, a: &Args, doc: &Value, start: Instant) -> Result<()> {
    let ls = lights(doc);
    if ls.is_empty() {
        return Err("No lights".into());
    }
    let cache = if doc["transport"] == "photon" {
        Some(photons(s, &ls, a, serde_json::from_value(doc.clone())?)?)
    } else {
        None
    };
    let w = a.width;
    let bg = num(&doc["background"], 0.);
    let pixels: Vec<_> = (0..w * w)
        .into_par_iter()
        .map(|i| {
            let mut g = StdRng::seed_from_u64(a.seed ^ (i as u64).wrapping_mul(0x9e3779b97f4a7c15));
            let mut sum = V::ZERO;
            let offset = pair(&mut g);
            for j in 0..a.spp {
                let jitter = (offset
                    + U::new(
                        j as f64 / a.spp as f64,
                        (j as u32).reverse_bits() as f64 / 4294967296.,
                    ))
                .fract();
                let d = s.cam.ray(
                    ((i % w) as f64 + jitter.x) / w as f64,
                    ((i / w) as f64 + jitter.y) / w as f64,
                );
                sum += match &cache {
                    Some(c) => room(s, c, d, &mut g),
                    None => portrait(s, &ls, bg, d, &mut g),
                }
            }
            sum / a.spp as f64
        })
        .collect();
    let path = a.out.join(&a.scene);
    let exposure = num(&doc["exposure"], 1.);
    save(&path, w, w, &pixels)?;
    let record = json!({"scene":a.scene,"width":w,"height":w,"samples":a.spp,"lights":ls.len(),"threads":a.threads,"seed":a.seed,"triangles":s.faces.len(),"source":doc["source"],"method":doc["transport"],"exposure":exposure,"seconds":start.elapsed().as_secs_f64(),"light_paths":if cache.is_some(){a.grid*a.grid}else{0},"mean":(pixels.iter().sum::<V>()/(w*w)as f64).to_array()});
    let mut record = record;
    if let Some(maps) = &cache {
        record["max_depth"] = doc["max_depth"].clone();
        record["texels_per_unit"] = json!([maps[0].film.scale, maps[1].film.scale]);
    }
    fs::write(
        path.with_extension("json"),
        serde_json::to_string_pretty(&record)?,
    )?;
    println!("{record}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_refraction_scales_radiance_only_on_transmission() {
        let mut g = StdRng::seed_from_u64(42);
        let eta = 1.8;
        let mut entered = false;
        let mut reflected = false;
        for _ in 0..128 {
            let (w, factor) = glass(-V::Y, V::Y, eta, &mut g);
            if w.y > 0. {
                reflected = true;
                assert_eq!(factor, 1.);
            } else {
                entered = true;
                assert!((factor - 1. / 3.24).abs() < 1e-12);
                let (out, exit) = glass(w, -V::Y, eta, &mut g);
                if out.y < 0. {
                    assert!((factor * exit - 1.).abs() < 1e-12);
                }
            }
        }
        assert!(entered && reflected);
        let grazing = V::new(0.8, 0.6, 0.);
        assert_eq!(
            glass(grazing, V::Y, eta, &mut g),
            (grazing.reflect(V::Y), 1.)
        );
        assert_eq!(glass(grazing, V::Y, 1., &mut g), (grazing, 1.));
    }

    #[test]
    fn portrait_rig() {
        let ajax: Value =
            serde_json::from_str(include_str!("../../scenes/studies/ajax.json")).unwrap();
        let cam = Camera::new(&ajax["camera"]);
        assert_eq!(cam.eye, V::new(-65.6055, 47.5762, 24.3583));
        assert!((cam.r.length() - 15f64.to_radians().tan()).abs() < 1e-10);
        assert_eq!(ajax["background"], 5);
        let dragon: Value =
            serde_json::from_str(include_str!("../../scenes/studies/dragon.json")).unwrap();
        for (doc, center) in [
            (ajax, V::new(0., 18., -17.)),
            (dragon, V::new(0., 0.91, 0.)),
        ] {
            assert_eq!(lights(&doc).len(), 3);
            for l in lights(&doc) {
                assert!(l.plane.n().dot(center - l.plane.p) > 0.);
            }
            assert_eq!(vec3(&doc["objects"][0]["color"]), V::splat(0.2));
        }
    }

    #[test]
    fn room_sources() {
        let water: Value =
            serde_json::from_str(include_str!("../../scenes/studies/water-caustic.json")).unwrap();
        let veach: Value =
            serde_json::from_str(include_str!("../../scenes/studies/veach-bidir.json")).unwrap();
        assert_eq!(lights(&water).len(), 1);
        assert_eq!(lights(&veach).len(), 2);
        assert_eq!(
            water["objects"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|o| o["ior"] == 1.8)
                .count(),
            2
        );
    }

    #[test]
    fn uniform_light_survives_receiver_edges_and_corners() {
        let tile = Tile {
            lo: U::splat(-1.5),
            w: 20,
            h: 20,
            offset: 0,
        };
        let film = Film {
            tiles: vec![tile; 6],
            scale: 16.,
            len: 800,
        };
        let vertex = |p| Vertex {
            p,
            n: V::Z,
            uv: U::ZERO,
        };
        let [a, b, c, d] = [V::ZERO, V::X, V::X + V::Y, V::Y].map(vertex);
        let mut coverage = vec![0.; 400];
        for t in [
            Tri { a, b, c, id: 0 },
            Tri {
                a,
                b: c,
                c: d,
                id: 0,
            },
        ] {
            film.cover_triangle(&t, &mut coverage);
        }
        assert!((coverage.iter().sum::<f32>() - 256.).abs() < 0.01);
        let hit = |p| Hit {
            p,
            n: V::Z,
            s: V::X,
            uv: U::ZERO,
            id: 0,
            z: 1.,
        };
        // Independent uniform photon grid illuminates the front side only.
        let mut data = vec![Vec3::ZERO; 800];
        for y in 0..128 {
            for x in 0..128 {
                let p = V::new(x as f64 + 0.5, y as f64 + 0.5, 0.) / 128.;
                for (i, w) in film.taps(hit(p), -V::Z) {
                    data[i] += Vec3::splat(w / 64.);
                }
            }
        }
        film.blur(&mut data, 5);
        film.blur(&mut coverage, 5);
        let mut cache = Cache {
            film,
            data,
            coverage,
        };
        for p in [
            V::ZERO,
            V::X,
            V::Y,
            V::X + V::Y,
            V::X * 0.5,
            (V::X + V::Y) * 0.5,
        ] {
            assert!((cache.eval(hit(p), -V::Z, 0).x - 1.).abs() < 0.01);
            assert_eq!(cache.eval(hit(p), V::Z, 0), V::ZERO);
            assert_eq!(cache.eval(hit(p), -V::Z, 1), V::ZERO);
        }
        // With a second photon layer, a prior camera bounce excludes
        // the longer path but still permits the direct contribution.
        cache.data.extend_from_within(..);
        cache.accumulate_lengths();
        let h = hit((V::X + V::Y) * 0.5);
        assert!((cache.eval(h, -V::Z, 0).x - 2.).abs() < 0.01);
        assert!((cache.eval(h, -V::Z, 1).x - 1.).abs() < 0.01);
        assert_eq!(cache.eval(h, -V::Z, 2), V::ZERO);
    }

    #[test]
    fn photon_weights_sum_to_one() {
        let film = Film {
            tiles: vec![
                Tile {
                    lo: U::ZERO,
                    w: 4,
                    h: 4,
                    offset: 0
                };
                6
            ],
            scale: 1.,
            len: 32,
        };
        let hit = Hit {
            p: V::new(1.23, 1.67, 0.),
            n: V::Z,
            s: V::X,
            uv: U::ZERO,
            id: 0,
            z: 1.,
        };
        let taps = film.taps(hit, -V::Z);
        assert!(taps.iter().all(|t| t.0 < 16));
        assert!(film.taps(hit, V::Z).iter().all(|t| t.0 >= 16));
        assert_ne!(face(hit.n), face(-hit.n));
        assert!(taps.iter().all(|&(i, w)| i < film.len && w >= 0.));
        assert!((taps.iter().map(|t| t.1).sum::<f32>() - 1.).abs() < 1e-6);
    }
}
