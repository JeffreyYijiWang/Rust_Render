//! Deterministic single-event ring diagnostics. See docs/sms-ring.md.
use glam::{DVec2 as U, DVec3 as V};
use rand::{RngExt, SeedableRng, rngs::StdRng};
use rayon::prelude::*;
use render::{
    hittable::Interval,
    parser::{Scene, load_scene},
    ray::Ray,
    sms::{Counters, ring::*},
};
use serde_json::{Value, json};
use std::{fs, path::Path, time::Instant};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn output() -> &'static str {
    if std::env::args().any(|s| s == "full" || s == "fixed") || std::env::args().len() == 1 {
        "benchmarks/ring"
    } else {
        "benchmarks/ring/smoke"
    }
}
const AXES: [V; 2] = [V::X, V::Z];
fn vec3(v: &Value) -> V {
    V::from(serde_json::from_value::<[f64; 3]>(v.clone()).unwrap())
}
fn save(name: &str, v: Value) -> Result<()> {
    let out = output();
    fs::write(
        format!("{out}/{name}.json"),
        serde_json::to_string_pretty(&v)?,
    )?;
    Ok(())
}
fn raster(name: &str, w: usize, h: usize, ids: &[i32]) -> Result<()> {
    let out = output();
    fs::write(
        format!("{out}/{name}.i32"),
        ids.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>(),
    )?;
    image::RgbImage::from_fn(w as _, h as _, |x, y| {
        let id = ids[y as usize * w + x as usize];
        image::Rgb(match id {
            -1 => [24, 29, 42],
            -2 => [215, 220, 224],
            -3 => [99, 99, 99],
            _ => [0., 2.094, 4.189].map(|a| (143. + 102. * (a + 2.4 * id as f64).cos()) as u8),
        })
    })
    .save(format!("{out}/{name}.png"))?;
    Ok(())
}
fn control(full: bool) -> Result<()> {
    let (w, h) = if full { (2000, 1500) } else { (80, 60) };
    let data: Vec<i32> = (0..w * h)
        .into_par_iter()
        .map(|k| {
            let mut z = U::new(
                -2. + 3.5 * (k % w) as f64 / (w - 1) as f64,
                1. - 2. * (k / w) as f64 / (h - 1) as f64,
            );
            for _ in 0..100 {
                let square = U::new(z.x * z.x - z.y * z.y, 2. * z.x * z.y);
                if square == U::ZERO {
                    break;
                }
                let err = U::new(
                    square.x * z.x - square.y * z.y - 1.,
                    square.x * z.y + square.y * z.x,
                );
                if err.length() < 1e-5 {
                    return if z.x > 0. {
                        0
                    } else if z.y > 0. {
                        1
                    } else {
                        2
                    };
                }
                z -= U::new(err.dot(square), square.perp_dot(err)) / (3. * square.length_squared());
            }
            -1
        })
        .collect();
    raster("fractal", w, h, &data)
}
fn camera(scene: &Scene, u: f64, v: f64) -> Option<V> {
    let c = &scene.camera;
    let f = c.initialize();
    let p = f.pixel00_loc
        + (u * c.image_width as f64 - 0.5) * f.pixel_delta_u
        + (v * f.image_height as f64 - 0.5) * f.pixel_delta_v;
    let h = scene.hit(
        &Ray::new(c.lookfrom, p - c.lookfrom, 0.),
        Interval {
            min: 1e-7,
            max: f64::INFINITY,
        },
        &mut StdRng::seed_from_u64(0),
    )?;
    (h.p.y.abs() < 1e-7).then_some(h.p)
}
fn index(x: V, roots: &mut Vec<Solution>, r: Solution) -> usize {
    let d = (r.p - x).normalize();
    if let Some(i) = roots
        .iter()
        .position(|s| (1. - d.dot((s.p - x).normalize())).abs() < 1e-5)
    {
        return i;
    }
    roots.push(r);
    roots.len() - 1
}
fn visible(p: Problem, r: Solution) -> bool {
    [(p.x, r.p), (r.p, p.y)].iter().all(|&(a, b)| {
        p.wall
            .intersect(
                &Ray::new(a, b - a, 0.),
                Interval {
                    min: 1e-7,
                    max: 1. - 1e-7,
                },
            )
            .is_none()
    }) && r.p.y < p.y.y
}
fn discover(p: Problem, n: usize, rng: &mut StdRng) -> Vec<Solution> {
    let mut roots = vec![];
    let mut stats = Counters::default();
    for _ in 0..n {
        let v = rng.random();
        let u = rng.random();
        if let Ok(s) = p.solve(U::new(u, v), AXES, &mut stats, None) {
            index(p.x, &mut roots, s);
        }
    }
    roots
}
fn row(r: &Solution) -> Value {
    json!({"p":r.p.to_array(),"uv":r.uv.to_array(),"iterations":r.steps,"condition":r.condition,"residual":r.residual,"geometry":r.g})
}
fn overlay(roots: &[Solution]) -> Result<()> {
    let mut doc: Value = serde_json::from_str(&fs::read_to_string("scenes/ring/ring_paths.json")?)?;
    let mut errors = vec![];
    let mut used = vec![];
    for i in [1, 3, 5] {
        let marker = vec3(&doc["objects"][i]["p1"]);
        let r = roots
            .iter()
            .min_by(|a, b| a.p.distance(marker).total_cmp(&b.p.distance(marker)))
            .ok_or("No solutions")?;
        let d = r.p.distance(marker);
        if d > 0.003 || used.contains(&r.p) {
            return Err(format!("Missing marker {marker}").into());
        }
        errors.push(d);
        used.push(r.p);
        doc["objects"][i]["p1"] = json!(r.p.to_array());
        doc["objects"][i + 1]["p0"] = json!(r.p.to_array());
    }
    if roots.len() != used.len() {
        return Err("Unexpected extra solution".into());
    }
    doc["marker_error"] = json!(errors);
    save("solved_paths", doc)
}
fn main() -> Result<()> {
    let now = Instant::now();
    let a: Vec<_> = std::env::args().skip(1).collect();
    let mode = a.first().map_or("fixed", String::as_str);
    let flag = |s: &str| a.iter().any(|v| v == s);
    let full = flag("full");
    let out = output();
    fs::create_dir_all(out)?;
    if mode == "fractal" {
        return control(full);
    }
    let mapped = flag("mapped");
    let name = if mapped { "normalmapped" } else { "simple" };
    let dir = Path::new("scenes/ring");
    let file = dir.join(format!("ring_notebook_{name}.json"));
    let scene = load_scene(&file)?;
    let doc: Value = serde_json::from_slice(&fs::read(file)?)?;
    let role = |key: &str| &doc["objects"][doc["mitsuba"]["roles"][key].as_u64().unwrap() as usize];
    let spec: Spec = serde_json::from_value(role("caustic_caster_single").clone())?;
    let map = spec
        .normal_map
        .as_ref()
        .map(|m| Slopes::load(&dir.join(m)))
        .transpose()?;
    let mut rng = StdRng::seed_from_u64(0);
    let light = role("caustic_emitter_single");
    let mut p = Problem::new(
        spec.build()?,
        V::new(4.218, 0., -3.074),
        V::new(-11.982, 10., 8.05),
    );
    p.map = map.as_ref();
    if mode == "fixed" {
        let mut roots = vec![];
        let mut stats = Counters::default();
        for k in 0..2048 {
            let uv = U::new(
                ((k % 128) as f64 + 0.5) / 128.,
                ((k / 128) as f64 + 0.5) / 16.,
            );
            if let Ok(r) = p.solve(uv, AXES, &mut stats, None)
                && visible(p, r)
            {
                index(p.x, &mut roots, r);
            }
        }
        stats.roots = roots.len() as u64;
        stats.visible = stats.roots;
        roots.sort_by(|a, b| a.uv.x.total_cmp(&b.uv.x));
        let data = json!({"x":p.x.to_array(),"y":p.y.to_array(),"roots":roots.iter().map(row).collect::<Vec<_>>(),"stats":stats,"seconds":now.elapsed().as_secs_f64()});
        println!("{data}");
        save("fixed", data)?;
        return overlay(&roots);
    }
    p.project = !flag("direct");
    p.angular = flag("angle") || mode == "count";
    p.iterations = 20;
    p.tolerance = 1e-5;
    if mode == "count" || mode == "basin" || mode == "coverage" || flag("notebook") {
        p.y = vec3(&light["q"])
            + rng.random::<f64>() * vec3(&light["u"])
            + rng.random::<f64>() * vec3(&light["v"]);
        if mode != "count" {
            let (i, j) = if mapped { (37., 140.) } else { (161., 75.) };
            p.x = camera(&scene, i / 250., j / 187.).ok_or("Selected pixel missed floor")?;
        }
    }
    if let Some(i) = a.iter().position(|x| x == "endpoints") {
        let coords = a
            .get(i + 1..i + 7)
            .ok_or("Need six endpoint coordinates")?
            .iter()
            .map(|x| x.parse())
            .collect::<std::result::Result<Vec<f64>, _>>()?;
        p.x = V::from_slice(&coords);
        p.y = V::from_slice(&coords[3..]);
    }
    println!("x={} y={}", p.x, p.y);
    if mode == "coverage" {
        let trials = if full { 10000 } else { 100 };
        let mut table = vec![];
        let shape = render::sms::solver::Shape::Cylinder(p.wall);
        for method in ["uniform", "guided_mixture", "two_stage"] {
            if method == "two_stage" && !mapped {
                continue;
            }
            let mut g = StdRng::seed_from_u64(0);
            let mut roots = vec![];
            let mut counts = std::collections::BTreeMap::new();
            let mut c = Counters::default();
            let start = Instant::now();
            for _ in 0..trials {
                let guided = method == "guided_mixture" && g.random::<f64>() >= 0.25;
                let mut uv = p.wall.uv(shape.seed(p.x, p.y, true, &mut g, guided));
                if method == "two_stage" && g.random::<f64>() >= 0.25 {
                    let f = p.wall.frame(uv, p.map, U::ZERO);
                    let smooth = p.wall.frame(uv, None, U::ZERO);
                    let offset = U::new(f.n.dot(smooth.s), f.n.dot(smooth.t)) / f.n.dot(f.ng);
                    let guide = Problem {
                        map: None,
                        offset,
                        ..p
                    };
                    let Ok(r) = guide.solve(uv, AXES, &mut c, None) else {
                        continue;
                    };
                    uv = r.uv;
                }
                if let Ok(r) = p.solve(uv, AXES, &mut c, None)
                    && visible(p, r)
                {
                    *counts.entry(index(p.x, &mut roots, r)).or_insert(0usize) += 1;
                }
            }
            let hits = counts.values().sum::<usize>();
            table.push(json!({"method":method,"attempts":trials,"hits":hits,"seconds":start.elapsed().as_secs_f64(),"counts":counts,"roots":roots.iter().map(row).collect::<Vec<_>>()}));
        }
        return save(
            &format!("{name}_coverage"),
            json!({"x":p.x.to_array(),"y":p.y.to_array(),"methods":table}),
        );
    }
    if mode == "replay" {
        if a.len() < 3 {
            return Err("replay requires u and v".into());
        }
        let uv = U::new(a[1].parse()?, a[2].parse()?);
        let mut history = vec![];
        let result = p.solve(uv, AXES, &mut Counters::default(), Some(&mut history));
        println!(
            "{}",
            json!({"trace":history,"result":format!("{result:?}")})
        );
        return Ok(());
    }
    if mode == "count" {
        let (w, h, n) = if full { (250, 187, 50) } else { (32, 24, 5) };
        let data: Vec<_> = (0..w * h)
            .into_par_iter()
            .map(|k| {
                let Some(x) = camera(&scene, (k % w) as f64 / w as f64, (k / w) as f64 / h as f64)
                else {
                    return (-2, -2);
                };
                let q = Problem { x, ..p };
                let roots = discover(q, n, &mut StdRng::seed_from_u64(k as u64));
                (
                    roots.len() as i32,
                    roots.iter().filter(|r| visible(q, **r)).count() as i32,
                )
            })
            .collect();
        let (raw, valid): (Vec<_>, Vec<_>) = data.into_iter().unzip();
        raster("count", w, h, &raw)?;
        raster("visible", w, h, &valid)?;
        return save(
            "count",
            json!({"size":[w,h],"attempts":n,"y":p.y.to_array(),"seconds":now.elapsed().as_secs_f64()}),
        );
    }
    if mode != "basin" {
        return Err("Expected fixed, replay, coverage, count, basin or fractal".into());
    }
    let n = if !full {
        32
    } else if mapped {
        800
    } else {
        150
    };
    let mut roots = discover(
        Problem {
            angular: !mapped,
            ..p
        },
        500,
        &mut rng,
    );
    let known = roots.len();
    let samples: Vec<_> = (0..n * n)
        .into_par_iter()
        .map(|k| {
            let uv = U::new((k % n) as f64, (k / n) as f64) / (n - 1) as f64;
            let mut c = Counters::default();
            let mut history = Vec::with_capacity(20);
            let r = p.solve(uv, AXES, &mut c, Some(&mut history));
            (
                r,
                c.evaluations as i32,
                history.last().map_or(f32::NAN, |h| h[2] as f32),
            )
        })
        .collect();
    let mut ids = vec![];
    let mut failures = std::collections::BTreeMap::new();
    for &(result, _, _) in &samples {
        ids.push(match result {
            Ok(r) => {
                let id = index(p.x, &mut roots, r);
                if visible(p, r) { id as i32 } else { -3 }
            }
            Err(e) => {
                *failures.entry(format!("{e:?}")).or_insert(0) += 1;
                -1
            }
        })
    }
    let mut histogram = std::collections::BTreeMap::new();
    for id in &ids {
        *histogram.entry(*id).or_insert(0usize) += 1;
    }
    println!("{known} discovered, {} total, {failures:?}", roots.len());
    let table=roots.iter().enumerate().map(|(i,r)|json!({"id":i,"new":i>=known,"fraction":*histogram.get(&(i as i32)).unwrap_or(&0)as f64/(n*n)as f64,"solution":row(r)})).collect::<Vec<_>>();
    raster(name, n, n, &ids)?;
    raster(
        &format!("{name}_steps"),
        n,
        n,
        &samples.iter().map(|s| s.1).collect::<Vec<_>>(),
    )?;
    fs::write(
        format!("{out}/{name}_residual.f32"),
        samples
            .iter()
            .flat_map(|s| s.2.to_le_bytes())
            .collect::<Vec<_>>(),
    )?;
    save(
        name,
        json!({"x":p.x.to_array(),"y":p.y.to_array(),"size":n,"discovered":known,"counts":histogram,"failures":failures,"roots":table,"seconds":now.elapsed().as_secs_f64()}),
    )
}
