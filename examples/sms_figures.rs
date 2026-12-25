//! Opt-in suite. The renderer's existing CLI and materials remain available.
use clap::Parser;
use glam::{DVec2 as U, DVec3 as V};
use rand::{RngExt, SeedableRng, rngs::StdRng};
use rayon::prelude::*;
use render::{
    brdf::microfacet::fresnel,
    renderer::Result,
    sms::{optics::scatter, ring::Slopes, solver::Shape},
};
use serde_json::{Value, json};
use std::{
    f64::consts::{PI, TAU},
    fs,
    path::{Path, PathBuf},
    time::Instant,
};
#[path = "figures/solve.rs"]
mod solve;
use solve::*;
#[path = "figures/plots.rs"]
mod plots;
#[path = "figures/shop.rs"]
mod shop;
#[derive(Parser)]
struct Args {
    scene: String,
    #[arg(default_value = "angle")]
    variant: String,
    #[arg(long, default_value_t = 96)]
    width: usize,
    /// Shop only. Preserve horizontal coverage and adjust vertical field of view.
    #[arg(long)]
    height: Option<usize>,
    /// Shop camera path limit.
    #[arg(long)]
    max_depth: Option<usize>,
    /// Figure 13 volume variant, scattering coefficient per scene unit.
    #[arg(long, default_value_t = 0.06)]
    sigma_s: f64,
    #[arg(long, default_value_t = 4)]
    spp: usize,
    #[arg(long, default_value_t = 42)]
    seed: u64,
    #[arg(long, default_value_t = 10000000)]
    cap: u64,
    #[arg(long, default_value_t = 8)]
    threads: usize,
    #[arg(long, default_value_t = 2048)]
    grid: usize,
    #[arg(long, default_value = "benchmarks/sms_figures")]
    out: PathBuf,
}
#[derive(serde::Serialize)]
struct Mode {
    constraint: &'static str,
    half: bool,
    two: bool,
    mnee: bool,
    biased: bool,
    pt: bool,
    cap: u64,
}
impl Mode {
    fn parse(a: &Args) -> Result<Self> {
        let v = a.variant.as_str();
        if !matches!(
            v,
            "angle"
                | "half"
                | "two"
                | "mnee"
                | "mnee-biased"
                | "unique-half"
                | "unique-angle"
                | "unique-two"
                | "pt"
                | "web"
                | "plot"
                | "beauty"
                | "layers"
        ) {
            return Err("Unknown figure variant".into());
        }
        let half = v.contains("half") || v.starts_with("mnee");
        Ok(Self {
            constraint: match v {
                "web" => "forward reference",
                "pt" => "filtered_pt",
                _ if half => "half_vector",
                _ => "angle_difference",
            },
            half,
            two: v.contains("two"),
            mnee: v.starts_with("mnee"),
            biased: v.starts_with("unique") || v == "mnee-biased",
            pt: v == "pt",
            cap: a.cap,
        })
    }
}
fn vec3(v: &Value) -> V {
    let [x, y, z]: [f64; 3] = serde_json::from_value(v.clone()).expect("invalid converted vector");
    V::new(x, y, z)
}
fn num(v: &Value, d: f64) -> f64 {
    v.as_f64().or_else(|| v.as_str()?.parse().ok()).unwrap_or(d)
}
#[derive(Clone, Copy)]
struct Plane {
    p: V,
    u: V,
    v: V,
}
impl Plane {
    fn load(o: &Value) -> Self {
        Self {
            p: vec3(&o["p"]),
            u: vec3(&o["u"]),
            v: vec3(&o["v"]),
        }
    }
    fn n(self) -> V {
        self.u.cross(self.v).normalize()
    }
    fn at(self, r: U) -> V {
        self.p + (2. * r.x - 1.) * self.u + (2. * r.y - 1.) * self.v
    }
    fn uv(self, p: V) -> U {
        let d = p - self.p;
        U::new(
            self.u.dot(d) / self.u.length_squared(),
            self.v.dot(d) / self.v.length_squared(),
        ) * 0.5
            + U::splat(0.5)
    }
    fn area(self) -> f64 {
        4. * self.u.cross(self.v).length()
    }
    fn hit(self, x: V, d: V) -> Option<V> {
        let n = self.n();
        let t = n.dot(self.p - x) / n.dot(d);
        let p = x + t * d;
        (t > 1e-6
            && t.is_finite()
            && (self.uv(p) - U::splat(0.5)).abs().max_element() <= 0.500000001)
            .then_some(p)
    }
}
struct Camera {
    eye: V,
    f: V,
    r: V,
    u: V,
}
impl Camera {
    fn new(c: &Value) -> Self {
        let t = (c["vfov"].as_f64().unwrap().to_radians() * 0.5).tan();
        Self {
            eye: vec3(&c["eye"]),
            f: vec3(&c["forward"]),
            r: t * vec3(&c["right"]) * num(&c["width"], 1.) / num(&c["height"], 1.),
            u: t * vec3(&c["up"]),
        }
    }
    fn ray(&self, x: f64, y: f64) -> V {
        (self.f + (2. * x - 1.) * self.r + (1. - 2. * y) * self.u).normalize()
    }
}
fn rgb(im: &image::RgbImage, uv: U) -> V {
    let w = im.width() as i64;
    let h = im.height() as i64;
    let xy = (uv - uv.floor()) * U::new(w as f64, h as f64) - U::splat(0.5);
    let a = xy.floor();
    let t = xy - a;
    let at = |x: i64, y: i64| {
        V::from(
            im.get_pixel(
                (a.x as i64 + x).rem_euclid(w) as _,
                (a.y as i64 + y).rem_euclid(h) as _,
            )
            .0
            .map(|k| {
                let c = k as f64 / 255.;
                if c < 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            }),
        )
    };
    at(0, 0)
        .lerp(at(1, 0), t.x)
        .lerp(at(0, 1).lerp(at(1, 1), t.x), t.y)
}
struct World {
    camera: Camera,
    caster: Shape,
    plane: Plane,
    light: Plane,
    floor: Plane,
    le: V,
    sphere: bool,
    radius: f64,
    center: V,
    ior: f64,
    map: Option<Slopes>,
    moments: (U, [f64; 3]),
    texture: Option<image::RgbImage>,
    repeat: f64,
    tol: f64,
    unique: f64,
    max_iter: usize,
}
impl World {
    fn load(doc: &Value, dir: &Path) -> Result<Self> {
        let objects = doc["objects"].as_array().ok_or("objects")?;
        let role = |k: &str| {
            objects
                .iter()
                .find(|o| o["flags"].as_array().unwrap().iter().any(|s| s == k))
        };
        let obj = role("caustic_caster_single").ok_or("caster")?;
        let light = role("caustic_emitter_single").ok_or("light")?;
        let floor = role("caustic_receiver")
            .or_else(|| {
                objects
                    .iter()
                    .find(|o| o["flags"].as_array().unwrap().is_empty())
            })
            .ok_or("receiver")?;
        let plane = Plane::load(obj);
        let center = plane.p;
        let radius = num(&obj["radius"], 0.);
        let sphere = radius > 0.;
        let caster = if sphere {
            Shape::Sphere {
                c: center,
                r: radius,
            }
        } else {
            Shape::Plane {
                q: plane.at(U::ZERO),
                u: 2. * plane.u,
                v: 2. * plane.v,
            }
        };
        let map = obj["normal"]
            .as_str()
            .map(|p| Slopes::load(&dir.join(p)))
            .transpose()?;
        let texture = floor["texture"]
            .as_str()
            .map(|p| image::open(dir.join(p)).map(|a| a.into_rgb8()))
            .transpose()?;
        let moments = map.as_ref().map_or((U::ZERO, [0.; 3]), Slopes::moments);
        let c = &doc["options"];
        Ok(Self {
            camera: Camera::new(&doc["camera"]),
            caster,
            plane,
            center,
            radius,
            sphere,
            light: Plane::load(light),
            floor: Plane::load(floor),
            le: vec3(&light["le"]),
            ior: num(&doc["ior"], 1.5),
            map,
            moments,
            texture,
            repeat: num(&floor["repeat"], 1.),
            tol: num(&c["solver_threshold"], 1e-5),
            unique: num(&c["uniqueness_threshold"], 1e-5),
            max_iter: num(&c["max_iterations"], 20.) as usize,
        })
    }
    fn project(&self, x: V, p: V) -> Option<V> {
        let d = (p - x).try_normalize()?;
        if !self.sphere {
            return self.plane.hit(x, d);
        }
        let c = self.center - x;
        let b = d.dot(c);
        let discr = self.radius.powi(2) - (c - b * d).length_squared();
        if discr < 0. {
            return None;
        }
        let k = discr.sqrt();
        let t = if b - k > 1e-6 { b - k } else { b + k };
        (t > 1e-6).then_some(x + t * d)
    }
    fn visible(&self, a: V, b: V) -> bool {
        self.project(a, b)
            .is_none_or(|p| p.distance(a) + 1e-5 >= b.distance(a))
    }
    fn normal(&self, p: V, offset: Option<U>) -> V {
        let n = self.caster.normal(p);
        if offset.is_none() && self.map.is_none() {
            return n;
        }
        let (uv, t) = if self.sphere {
            (
                U::new(
                    (n.y.atan2(n.x) / TAU).rem_euclid(1.),
                    n.z.clamp(-1., 1.).acos() / PI,
                ),
                V::new(-n.y, n.x, 0.).try_normalize().unwrap_or(V::X),
            )
        } else {
            (self.plane.uv(p), self.plane.u.normalize())
        };
        let q = offset.unwrap_or_else(|| self.map.as_ref().unwrap().eval(uv)[0]);
        (n + t * q.x + n.cross(t) * q.y).normalize()
    }
    fn outgoing(&self, p: V, y: V) -> Option<V> {
        scatter(
            (y - p).normalize(),
            self.normal(p, None),
            if self.sphere { 1. / self.ior } else { 1. },
        )
    }
    fn tint(&self, p: V, y: V) -> V {
        let c = (y - p).normalize().dot(self.normal(p, None)).abs();
        if self.sphere {
            V::splat(1. - fresnel(c, self.ior))
        } else {
            V::new(1., 0.766, 0.336).lerp(V::ONE, (1. - c).powi(5))
        }
    }
    fn flux(&self, p: V, y: V) -> V {
        let d = (y - p).normalize();
        self.le
            * self.tint(p, y)
            * (self.light.area()
                * (-d.dot(self.light.n())).max(0.)
                * d.dot(self.caster.normal(p)).max(0.)
                / y.distance_squared(p))
    }
    fn view(&self, ray: V) -> Option<(V, V)> {
        let mut x = self.camera.eye;
        let mut d = ray;
        let mut w = V::ONE;
        for _ in 0..4 {
            let ground = self.floor.hit(x, d);
            let Some(p) = self.project(x, x + d).filter(|p| {
                p.y > 1e-6 && ground.is_none_or(|q| x.distance_squared(*p) < x.distance_squared(q))
            }) else {
                return Some((ground?, w));
            };
            let n = self.normal(p, None);
            let entering = d.dot(self.caster.normal(p)) < 0.;
            if self.sphere {
                let r = if entering { 1. / self.ior } else { self.ior };
                if let Some(t) = scatter(-d, n, r) {
                    w *= r * r * (1. - fresnel(d.dot(n).abs(), 1. / r));
                    d = t
                } else {
                    d = d.reflect(n)
                }
            } else {
                w *= self.tint(p, x);
                d = d.reflect(n)
            }
            x = p + d * 1e-5;
        }
        None
    }
    fn direct(&self, x: V, y: V) -> V {
        let l = (y - x).normalize();
        if !self.visible(x, y) {
            return V::ZERO;
        }
        self.le
            * (self.light.area() * l.y.max(0.) * (-l.dot(self.light.n())).max(0.)
                / x.distance_squared(y))
    }
    fn albedo(&self, x: V) -> V {
        self.texture
            .as_ref()
            .map_or(V::splat(0.5), |im| rgb(im, self.floor.uv(x) * self.repeat))
    }
}
fn pair(g: &mut StdRng) -> U {
    U::new(g.random(), g.random())
}
fn save(path: &Path, w: usize, h: usize, pixels: &[V]) -> Result<()> {
    if pixels
        .iter()
        .any(|p| !p.is_finite() || p.max_element() > f32::MAX as f64)
    {
        return Err("Nonfinite radiance".into());
    }
    image::Rgb32FImage::from_fn(w as _, h as _, |x, y| {
        image::Rgb(
            pixels[y as usize * w + x as usize]
                .to_array()
                .map(|v| v as f32),
        )
    })
    .save(path.with_extension("exr"))?;
    image::RgbImage::from_fn(w as _, h as _, |x, y| {
        image::Rgb(pixels[y as usize * w + x as usize].to_array().map(|v| {
            let v = v.clamp(0., 1.);
            ((if v < 0.0031308 {
                12.92 * v
            } else {
                1.055 * v.powf(1. / 2.4) - 0.055
            }) * 255.)
                .round() as u8
        }))
    })
    .save(path.with_extension("png"))?;
    Ok(())
}
fn main() -> Result<()> {
    let args = Args::parse();
    if !(8..=4096).contains(&args.width)
        || args.spp == 0
        || args.cap == 0
        || !(32..=16384).contains(&args.grid)
    {
        return Err("Invalid resolution, spp, or cap".into());
    }
    rayon::ThreadPoolBuilder::new()
        .num_threads(args.threads)
        .build_global()?;
    if args.threads == 0
        || !args
            .scene
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
    {
        return Err("Expected positive thread count and fixture identifier".into());
    }
    if args.height.is_some_and(|h| !(8..=4096).contains(&h))
        || args.max_depth.is_some_and(|n| !(1..=1024).contains(&n))
        || (!args.scene.starts_with("13_") && (args.height.is_some() || args.max_depth.is_some()))
    {
        return Err("Shop only: height 8..4096, max-depth 1..1024".into());
    }
    let study = Path::new("scenes/studies").join(format!("{}.json", args.scene));
    if study.is_file() {
        let doc: Value = serde_json::from_slice(&fs::read(study)?)?;
        fs::create_dir_all(&args.out)?;
        if doc["transport"] == "optical_gpu" {
            #[cfg(feature = "gpu")]
            return shop::optical::render(&args, &doc);
            #[cfg(not(feature = "gpu"))]
            return Err("Build optical scenes with --features gpu".into());
        }
        return shop::studies::render(&args, &doc);
    }
    let doc: Value = serde_json::from_slice(&fs::read(format!(
        "scenes/sms_figures/{}.json",
        args.scene
    ))?)?;
    let dir = Path::new(doc["source"].as_str().ok_or("source")?)
        .parent()
        .unwrap();
    fs::create_dir_all(&args.out)?;
    let path = args
        .out
        .join(format!("{}-{}-{}", args.scene, args.variant, args.seed));
    if args.scene.starts_with("13_") {
        return shop::render(&args, &doc, dir, &path);
    }
    if matches!(args.variant.as_str(), "beauty" | "layers")
        || (args.variant == "plot" && args.scene != "10_plane_notebook")
    {
        return Err("Use plot on 10_plane_notebook and layers or beauty on Figure 13".into());
    }
    let scene = World::load(&doc, dir)?;
    if args.variant == "plot" {
        return plots::run(&scene, &args);
    }
    let mode = Mode::parse(&args)?;
    let start = Instant::now();
    let w = args.width;
    let atlas = if args.variant == "web" {
        Some(plots::atlas(&scene, &args))
    } else {
        None
    };
    let mut pixels = vec![V::ZERO; w * w];
    let stats = pixels
        .par_iter_mut()
        .enumerate()
        .fold(Stats::default, |mut stats, (i, val)| {
            let mut g =
                StdRng::seed_from_u64(args.seed ^ (i as u64).wrapping_mul(0x9e3779b97f4a7c15));
            for k in 0..args.spp {
                let jitter = pair(&mut g);
                let d = scene.camera.ray(
                    ((i % w) as f64 + jitter.x) / w as f64,
                    ((i / w) as f64 + jitter.y) / w as f64,
                );
                let Some((x, throughput)) = scene.view(d) else {
                    continue;
                };
                let y = scene.light.at(pair(&mut g));
                let mut e = scene.direct(x, y);
                if !scene.sphere || x.distance_squared(scene.center) < scene.radius * scene.radius {
                    e += if let Some(cache) = &atlas {
                        cache.eval(x)
                    } else {
                        let mut rng = StdRng::seed_from_u64(
                            args.seed
                                ^ (i as u64).wrapping_mul(0xd1b54a32d192ed03)
                                ^ (k as u64).wrapping_mul(0x94d049bb133111eb),
                        );
                        Walk {
                            s: &scene,
                            x,
                            y,
                            half: mode.half,
                            offset: None,
                        }
                        .estimate(&mode, &mut rng, &mut stats)
                    };
                }
                *val += throughput * scene.albedo(x) * e / PI;
            }
            *val /= args.spp as f64;
            stats
        })
        .reduce(Stats::default, Stats::merge);
    let seconds = start.elapsed().as_secs_f64();
    let avg = pixels.iter().copied().sum::<V>() / (w * w) as f64;
    let stages = if mode.pt || atlas.is_some() {
        0
    } else if mode.two {
        2
    } else {
        1
    };
    let record = json!({
        "version":1,"scene":args.scene,"variant":args.variant,"width":w,"height":w,
        "spp":args.spp,"seed":args.seed,"threads":args.threads,"seconds":seconds,
        "mean":avg.to_array(),"mode":mode,"stats":stats,"grid":args.grid,
        "tolerance":scene.tol,"unique":scene.unique,"fallback_to_half":0,"nonfinite":0,
        "stages":stages,"max_iterations":scene.max_iter,
        "seed_source":if mode.mnee{"straight segment"}else if mode.pt{"cosine hemisphere"}else if atlas.is_some(){"stratified forward"}else{"uniform surface"}
    });
    save(&path, w, w, &pixels)?;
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
    fn fixture_contract() {
        let doc: Value =
            serde_json::from_str(include_str!("../scenes/sms_figures/8_sphere.json")).unwrap();
        let mut doc = doc;
        for o in doc["objects"].as_array_mut().unwrap() {
            o["texture"] = Value::Null
        }
        let s = World::load(&doc, Path::new(".")).unwrap();
        assert_eq!(s.radius, 6.5);
        assert!(s.light.n().dot(s.light.p.normalize()) < -0.999);
        assert!(!s.visible(V::ZERO, s.light.p));
        assert!(s.visible(V::ZERO, V::Y * s.radius));
        let mut stats = Stats::default();
        for half in [false, true] {
            let w = Walk {
                s: &s,
                x: V::ZERO,
                y: s.light.p,
                half,
                offset: None,
            };
            let r = w.newton(s.light.p, &mut stats).unwrap();
            assert!(r.p.distance(s.radius * s.light.p.normalize()) < 1e-8);
            assert!(s.outgoing(r.p, w.y).unwrap().distance(-r.p.normalize()) < 1e-8);
            assert!(w.contribution(r.p).min_element() > 0.);
        }
        assert_eq!(stats.invalid, 0);
    }
    #[test]
    fn notebook_probe() {
        let doc: Value =
            serde_json::from_str(include_str!("../scenes/sms_figures/10_plane_notebook.json"))
                .unwrap();
        let c = Camera::new(&doc["camera"]);
        let d = c.ray(201. / 400., 271. / 400.);
        assert!((c.eye - c.eye.y / d.y * d).distance(V::new(-2.942, 0., 5.837)) < 0.001);
    }
    #[test]
    fn optical_derivatives() {
        for r in [1., 1. / 1.5, 1.5] {
            let a = V::new(0.3, 0.9, 0.2).normalize();
            let n = V::Y;
            let da = a.any_orthonormal_vector();
            let dn = V::Z;
            let eval =
                |s: f64| scatter((a + s * da).normalize(), (n + s * dn).normalize(), r).unwrap();
            assert!(
                ((eval(1e-6) - eval(-1e-6)) / 2e-6 - solve::optical_diff(a, n, da, dn, r)).length()
                    < 1e-8
            )
        }
    }
}
