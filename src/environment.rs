use glam::DVec3 as V;
use rand::{RngExt, rngs::StdRng};
use serde::Deserialize;
use std::{
    f64::consts::{PI, TAU},
    path::Path,
    sync::Arc,
};
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum Config {
    Legacy(String),
    Map(Map),
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Map {
    #[serde(rename = "type")]
    kind: String,
    path: String,
    intensity: Option<f64>,
    rotation_y_degrees: Option<f64>,
    sampling: Option<String>,
    camera_visible: Option<bool>,
    color_space: Option<String>,
}
pub struct Environment {
    pixels: Arc<[V]>,
    cdf: Arc<[f64]>,
    area: Arc<[f64]>,
    w: usize,
    h: usize,
    angle: f64,
    scale: f64,
    mix: f64,
    path: std::path::PathBuf,
    modified: Option<std::time::SystemTime>,
    srgb: bool,
    pub visible: bool,
    pub legacy: bool,
}
impl Environment {
    pub fn load(cfg: Config, dir: &Path) -> Result<Arc<Self>, Box<dyn std::error::Error>> {
        Self::reload(cfg, dir, None)
    }
    pub fn reload(
        cfg: Config,
        dir: &Path,
        previous: Option<&Self>,
    ) -> Result<Arc<Self>, Box<dyn std::error::Error>> {
        let legacy = matches!(cfg, Config::Legacy(_));
        let m = match cfg {
            Config::Legacy(path) => Map {
                kind: "latlong".into(),
                path,
                intensity: None,
                rotation_y_degrees: Some(-180.),
                sampling: None,
                camera_visible: None,
                color_space: None,
            },
            Config::Map(m) => m,
        };
        let scale = m.intensity.unwrap_or(1.);
        let angle = m.rotation_y_degrees.unwrap_or(0.).to_radians();
        if m.kind != "latlong" || !scale.is_finite() || scale < 0. || !angle.is_finite() {
            return Err("Invalid environment settings".into());
        }
        let mix = match m.sampling.as_deref().unwrap_or("importance") {
            "uniform" => 1.,
            "importance" => 0.02,
            _ => return Err("Unknown environment sampling".into()),
        };
        let path = dir.join(m.path);
        let modified = path.metadata()?.modified().ok();
        let srgb = match m.color_space.as_deref().unwrap_or("linear") {
            "linear" => false,
            "srgb" => true,
            _ => return Err("Invalid environment color space".into()),
        };
        if let Some(old) = previous
            && old.path == path
            && old.modified == modified
            && modified.is_some()
            && old.srgb == srgb
        {
            return Ok(Arc::new(Self {
                path,
                modified,
                srgb,
                pixels: old.pixels.clone(),
                cdf: old.cdf.clone(),
                area: old.area.clone(),
                w: old.w,
                h: old.h,
                angle,
                scale,
                mix: if old.cdf.last() == Some(&0.) { 1. } else { mix },
                visible: m.camera_visible.unwrap_or(true),
                legacy,
            }));
        }
        let im = image::open(&path)?.into_rgb32f();
        let (w, h) = (im.width() as usize, im.height() as usize);
        let pixels = im
            .pixels()
            .map(|p| {
                V::from(p.0.map(|v| {
                    let x = f64::from(v);
                    if !srgb {
                        x
                    } else if x <= 0.04045 {
                        x / 12.92
                    } else {
                        ((x + 0.055) / 1.055).powf(2.4)
                    }
                }))
            })
            .collect::<Vec<_>>();
        if pixels.iter().any(|x| !x.is_finite()) {
            return Err("Nonfinite environment".into());
        }
        let cos = |j: usize| (PI * j as f64 / h as f64).cos();
        let area = (0..h)
            .map(|j| TAU * (cos(j) - cos(j + 1)) / w as f64)
            .collect::<Vec<_>>();
        let mut cdf = vec![0.];
        for (i, v) in pixels.iter().enumerate() {
            cdf.push(cdf[i] + area[i / w] * v.dot(V::new(0.2126, 0.7152, 0.0722)).max(0.))
        }
        let total = cdf[pixels.len()];
        let mix = if total > 0. {
            for x in &mut cdf {
                *x /= total
            }
            mix
        } else {
            1.
        };
        Ok(Arc::new(Self {
            path,
            modified,
            srgb,
            pixels: pixels.into(),
            cdf: cdf.into(),
            area: area.into(),
            w,
            h,
            angle,
            scale,
            mix,
            visible: m.camera_visible.unwrap_or(true),
            legacy,
        }))
    }
    fn coords(&self, d: V) -> (f64, f64) {
        let d = d.normalize();
        (
            ((d.z.atan2(d.x) - self.angle) / TAU).rem_euclid(1.) * self.w as f64,
            d.y.clamp(-1., 1.).acos() / PI * self.h as f64,
        )
    }
    pub fn eval(&self, d: V) -> V {
        let (x, y) = self.coords(d);
        let at = |i: isize, j: isize| {
            self.pixels[j.clamp(0, self.h as isize - 1) as usize * self.w
                + i.rem_euclid(self.w as isize) as usize]
        };
        if self.legacy {
            return at(x as isize, y as isize);
        }
        let (x, y) = (x - 0.5, y - 0.5);
        let (i, j) = (x.floor() as isize, y.floor() as isize);
        let row = |k| at(i, k).lerp(at(i + 1, k), x - x.floor());
        row(j).lerp(row(j + 1), y - y.floor()) * self.scale
    }
    pub fn pdf(&self, d: V) -> f64 {
        let (x, y) = self.coords(d);
        let j = (y as usize).min(self.h - 1);
        let k = j * self.w + (x as usize).min(self.w - 1);
        self.mix / (4. * PI) + (1. - self.mix) * (self.cdf[k + 1] - self.cdf[k]) / self.area[j]
    }
    pub fn sample(&self, r: &mut StdRng) -> (V, f64) {
        let (phi, y) = if r.random::<f64>() < self.mix {
            (TAU * r.random::<f64>(), 2. * r.random::<f64>() - 1.)
        } else {
            let u = r.random::<f64>();
            let k = self.cdf.partition_point(|x| *x <= u) - 1;
            let j = k / self.w;
            let a = PI / self.h as f64;
            let top = (a * j as f64).cos();
            (
                self.angle + TAU * ((k % self.w) as f64 + r.random::<f64>()) / self.w as f64,
                top + ((a * (j + 1) as f64).cos() - top) * r.random::<f64>(),
            )
        };
        let s = (1. - y * y).max(0.).sqrt();
        let d = V::new(s * phi.cos(), y, s * phi.sin());
        (d, self.pdf(d))
    }
}
