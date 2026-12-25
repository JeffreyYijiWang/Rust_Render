//! Offline reflective BRDF diagnostics. Run with --help for presets.
#[path = "audit/oracle.rs"]
mod oracle;
#[path = "audit/slices.rs"]
mod slices;
use clap::Parser;
use glam::DVec3 as V;
use render::{
    brdf::{Fresnel, Geometry, Model, Params, Surface},
    hittable::HitRecord,
    parser::audit_materials,
    ray::Ray,
    renderer::Result,
};
use serde_json::{Value, json};
use slices::*;
use std::{
    f64::consts::FRAC_PI_2,
    fs,
    io::Write,
    path::{Path, PathBuf},
};
#[derive(Parser)]
struct Opt {
    #[arg(value_parser=["export","compare"])]
    command: String,
    #[arg(long,default_value="disney",value_parser=["disney"])]
    suite: String,
    #[arg(long, default_value_t = 32)]
    size: usize,
    #[arg(long, default_value = "benchmarks/disney/export")]
    out: PathBuf,
    #[arg(long)]
    scene: Option<PathBuf>,
    #[arg(long)]
    all_materials: bool,
    #[arg(long)]
    input: Option<PathBuf>,
    #[arg(long,default_value="oracle",value_parser=["oracle"])]
    reference: String,
    #[arg(long, default_value_t = 0.5)]
    u: f64,
    #[arg(long, default_value_t = 0.5)]
    v: f64,
    #[arg(long)]
    merl: Option<PathBuf>,
    /// Read the environment from this scene for the measured sphere atlas.
    #[arg(long, requires = "merl")]
    merl_lighting: Option<PathBuf>,
    /// Optional linear red-only control for the six Figure 17 slices.
    #[arg(long)]
    figure17_red: Option<f64>,
}
const ROWS: [&str; 10] = [
    "subsurface",
    "metallic",
    "specular",
    "specular_tint",
    "roughness",
    "anisotropic",
    "sheen",
    "sheen_tint",
    "clearcoat",
    "clearcoat_gloss",
];
struct Case {
    id: String,
    s: Surface,
    ph: f64,
    pd: f64,
    source: Value,
}
fn cases(o: &Opt) -> Result<Vec<Case>> {
    let scene = o
        .scene
        .as_deref()
        .unwrap_or(Path::new("scenes/brdf/disney_grid.json"));
    let doc: Value = serde_json::from_slice(&fs::read(scene)?)?;
    let library = audit_materials(scene)?;
    let mut cells = vec![];
    let mut names: Vec<_> = library.keys().collect();
    names.sort();
    for name in names {
        let mat = &library[name];
        let mut hit = HitRecord::new(&Ray::new(V::Z, -V::Z, 0.), 1., V::Z, mat.as_ref());
        hit.uv = (o.u, o.v);
        let source = doc["materials"][name].clone();
        let Some(s) = mat.surface(&hit) else { continue };
        if o.scene.is_some() {
            cells.push(Case {
                id: name.clone(),
                s,
                ph: 0.,
                pd: 90.,
                source,
            });
            continue;
        }
        let (row, col) = name.rsplit_once('_').ok_or("grid name")?;
        cells.push(Case {
            id: format!("fig16/{row}/{col}"),
            s,
            ph: 0.,
            pd: 90.,
            source: source.clone(),
        });
        if row == "anisotropic" {
            for ph in [45., 90., 135.] {
                cells.push(Case {
                    id: format!("anisotropy/{ph}/{col}"),
                    s,
                    ph,
                    pd: 90.,
                    source: source.clone(),
                })
            }
        }
    }
    if o.scene.is_none() {
        cells.sort_by_key(|a| {
            ROWS.iter()
                .position(|r| a.id.starts_with(&format!("fig16/{r}/")))
                .unwrap_or(10)
        });
        let mut add = |id: String, p: Params, pd: f64| {
            cells.push(Case {
                id,
                s: Surface::new(Model::Disney, p, V::Z, true),
                pd,
                ph: 0.,
                source: json!("analytic proxy"),
            })
        };
        let red = Params {
            base_color: [0.65, 0.02, 0.01],
            ..Params::default()
        };
        for (key, r) in [("red-plastic", 0.5), ("specular-red-plastic", 0.17)] {
            for pd in [0., 30., 60., 90.] {
                add(
                    format!("fig04/{key}/{pd}"),
                    Params {
                        roughness: r,
                        ..red
                    },
                    pd,
                )
            }
        }
        for i in 0..=5 {
            add(
                format!("fig17/roughness/{i}"),
                Params {
                    base_color: o.figure17_red.map_or(red.base_color, |r| [r, 0., 0.]),
                    roughness: i as f64 / 5.,
                    ..red
                },
                90.,
            )
        }
        for i in 0..=10 {
            let t = i as f64 / 10.;
            add(
                format!("fig19/blend/{i:02}"),
                Params {
                    base_color: V::new(1., 0.65, 0.08)
                        .lerp(V::new(0.02, 0.08, 0.7), t)
                        .into(),
                    roughness: 0.12 + 0.74 * t,
                    metallic: 1. - t,
                    ..Params::default()
                },
                90.,
            )
        }
    }
    Ok(cells)
}
fn sphere(n: usize, s: Surface) -> Vec<V> {
    let light = V::new(-0.4, 0.6, 0.7).normalize();
    (0..n * n)
        .map(|i| {
            let x = 2. * ((i % n) as f64 + 0.5) / n as f64 - 1.;
            let y = 1. - 2. * ((i / n) as f64 + 0.5) / n as f64;
            if x * x + y * y >= 1. {
                return V::splat(0.3);
            }
            let z = V::new(x, y, (1. - x * x - y * y).sqrt());
            let mut swatch = s;
            let frame =
                render::brdf::basis(z, if y.abs() < 0.999 { V::Y.cross(z) } else { V::X }, 0.);
            swatch.frame = frame * s.frame;
            swatch.ng = z;
            swatch.evaluate(V::Z, light).value() * swatch.cosine(light) * 3.
        })
        .collect()
}
fn export(o: &Opt) -> Result<()> {
    let n = o.size;
    let out = &o.out;
    if !(2..=2048).contains(&n) {
        return Err("size must be in 2..2048".into());
    }
    fs::create_dir_all(out)?;
    let mut entries = vec![];
    let mut csv = std::io::BufWriter::new(fs::File::create(out.join("profiles.csv"))?);
    writeln!(csv, "id,theta_h_rad,theta_d_rad,red,green,blue")?;
    let cells = cases(o)?;
    for (index, c) in cells.iter().enumerate() {
        let dir = out.join(format!("c{index:04}"));
        fs::create_dir_all(&dir)?;
        let s = c.s;
        let has_ref = s.model == Model::Disney
            && s.p.geometry != Geometry::DisneyLegacy
            && s.p.fresnel == Fresnel::Schlick;
        let mut data = vec![[V::ZERO; 8]; n * n];
        let mut truth = vec![[V::ZERO; 8]; if has_ref { n * n } else { 0 }];
        let mut mask = image::GrayImage::new(n as _, n as _);
        let (ph, pd) = (c.ph.to_radians(), c.pd.to_radians());
        for (i, px) in data.iter_mut().enumerate() {
            let (h, d) = angles(i % n, i / n, n);
            let (v, l) = pair(h, d, ph, pd);
            if v.z <= 0. || l.z <= 0. {
                continue;
            }
            mask.put_pixel((i % n) as _, (i / n) as _, image::Luma([255]));
            *px = production(s, v, l);
            if has_ref {
                truth[i] = compare(s, v, l)
            }
        }
        mask.save(dir.join("mask.png"))?;
        write(&dir.join("sphere"), n, &sphere(n, s))?;
        for (k, name) in NAMES.iter().enumerate() {
            for (prefix, grid) in [("", &data), ("oracle-", &truth)] {
                if !grid.is_empty() {
                    write(
                        &dir.join(format!("{prefix}{name}")),
                        n,
                        &grid.iter().map(|p| p[k]).collect::<Vec<_>>(),
                    )?;
                }
            }
        }
        let mut peak = 0.;
        let mut half = None;
        let mut tail = vec![];
        for i in 0..=257 {
            let h = if i == 0 {
                0.
            } else {
                FRAC_PI_2 * 10f64.powf(-9. + 9. * (i - 1) as f64 / 256.)
            };
            let (v, l) = pair(h, 0., ph, pd);
            let f = production(s, v, l)[0];
            if i == 0 {
                peak = f.x
            } else if half.is_none() && f.x <= peak * 0.5 {
                half = Some(h)
            }
            if [220, 240, 250].contains(&i) {
                tail.push([h, f.x])
            }
            writeln!(csv, "{:?},{h},0,{},{},{}", c.id, f.x, f.y, f.z)?;
        }
        entries.push(json!({"id":c.id,"folder":format!("c{index:04}"),"reference":has_ref,"phi_h":c.ph,"phi_d":c.pd,"parameters":s.p,"source":c.source,"model":s.model,"normal":s.frame.z_axis.to_array(),"tangent":s.frame.x_axis.to_array(),"peak_normal_red":peak,"half_width_red_rad":half,"tail_red":tail}));
    }
    let mut skipped = vec![];
    if let Some(path) = &o.scene {
        let d: Value = serde_json::from_slice(&fs::read(path)?)?;
        for (key, m) in d["materials"].as_object().unwrap() {
            if !cells.iter().any(|c| c.id == *key) {
                skipped.push(json!({"id":key,"material":m,"status":match m["type"].as_str(){Some("metal")=>"legacy scatter / delta",Some("dielectric")=>"delta transmission",Some("diffuse_light")=>"emission",Some("subsurface")=>"nonlocal",_=>"no finite eval"}}))
            }
        }
    }
    if let Some(path) = &o.merl {
        merl::export(path, out, n, &mut entries, o.merl_lighting.as_deref())?
    }
    let manifest = json!({"version":1,"size":n,"scene":o.scene.as_deref().unwrap_or(Path::new("scenes/brdf/disney_grid.json")),"units":"linear RGB sr^-1","uv":[o.u,o.v],"backend":"Rust CPU f64","grid":"theta_h right, theta_d up, 0..90 degrees, pixel centers","display":"unit exposure sRGB","lobes":NAMES,"cases":entries,"skipped":skipped});
    fs::write(
        out.join("manifest.json"),
        serde_json::to_string_pretty(&manifest)?,
    )?;
    fs::write(out.join("index.html"), include_str!("audit/index.html"))?;
    Ok(())
}
fn metrics(path: &Path) -> Result<()> {
    let m: Value = serde_json::from_slice(&fs::read(path.join("manifest.json"))?)?;
    let n = m["size"].as_u64().ok_or("missing size")? as usize;
    let mut report = vec![];
    for c in m["cases"].as_array().ok_or("missing cases")? {
        if c["reference"] != true {
            continue;
        }
        let dir = path.join(c["folder"].as_str().ok_or("missing folder")?);
        let mask = image::open(dir.join("mask.png"))?.into_luma8();
        if mask.dimensions() != (n as u32, n as u32) {
            return Err("mask mismatch".into());
        }
        for key in NAMES {
            let a = read(&dir.join(key), n)?;
            let b = read(&dir.join(format!("oracle-{key}")), n)?;
            let mut sum = V::ZERO;
            let mut max = V::ZERO;
            let mut rel = V::ZERO;
            let mut loc = [(0., 0.); 3];
            let mut valid = 0;
            let mut bad = 0;
            for (i, (&x, y)) in a.iter().zip(b).enumerate() {
                if mask.as_raw()[i] == 0 {
                    continue;
                }
                if !x.is_finite() || !y.is_finite() {
                    bad += 1;
                    continue;
                }
                let e = (x - y).abs();
                sum += e * e;
                rel = rel.max(e / y.abs().max(V::splat(1e-6)));
                for j in 0..3 {
                    if e[j] > max[j] {
                        loc[j] = angles(i % n, i / n, n)
                    }
                }
                max = max.max(e);
                valid += 1;
            }
            report.push(json!({"id":c["id"],"lobe":key,"rmse":(sum/valid as f64).map(f64::sqrt).to_array(),"max":max.to_array(),"angles":loc,"max_relative":rel.to_array(),"valid":valid,"nonfinite":bad}));
        }
    }
    fs::write(path.join("metrics.json"), serde_json::to_string(&report)?)?;
    Ok(())
}
#[path = "audit/merl.rs"]
mod merl;
fn main() -> Result<()> {
    let o = Opt::parse();
    if o.figure17_red.is_some_and(|r| !(0. ..=1.).contains(&r)) {
        return Err("Expected a linear red level in [0,1]".into());
    }
    if o.command == "compare" {
        return metrics(o.input.as_deref().ok_or("need --input")?);
    }
    export(&o)
}
#[test]
fn unique_grid() {
    let o = Opt::parse_from(["audit", "export"]);
    let cells = cases(&o).unwrap();
    assert_eq!(
        cells
            .iter()
            .filter(|c| c.id.starts_with("fig16/"))
            .map(|c| &c.id)
            .collect::<std::collections::HashSet<_>>()
            .len(),
        110
    )
}
