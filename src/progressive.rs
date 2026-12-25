//! Progressive controls shared by offline and interactive rendering.
use crate::{
    math::Color,
    parser::Scene,
    renderer::{Image, Result},
};
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Default, clap::Args, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Options {
    #[arg(long)]
    pub window_backend: Option<String>,

    #[arg(long)]
    pub window_width: Option<u32>,

    #[arg(long)]
    pub window_height: Option<u32>,

    #[arg(long)]
    pub target_fps: Option<u32>,

    #[arg(long)]
    pub render_scale: Option<f64>,

    #[arg(long)]
    pub interactive_depth: Option<u32>,

    #[arg(long)]
    pub interactive_scale: Option<f64>,

    #[arg(long)]
    pub idle_threshold_ms: Option<u64>,

    #[arg(long)]
    pub tile_order: Option<String>,
    #[serde(alias = "tone_mapping")]
    #[arg(long)]
    pub tone_map: Option<String>,
    #[serde(deserialize_with = "gamma")]
    #[arg(long)]
    pub gamma: Option<String>,

    #[arg(long, allow_hyphen_values = true)]
    pub exposure: Option<f64>,

    #[arg(long)]
    pub min_samples: Option<usize>,

    #[arg(long)]
    pub max_samples: Option<usize>,

    #[arg(long)]
    pub variance_threshold: Option<f64>,

    #[arg(long)]
    pub relative_threshold: Option<f64>,

    #[arg(long)]
    pub checkpoint_interval: Option<u64>,

    #[arg(long)]
    pub resume: Option<PathBuf>,

    #[arg(long)]
    pub checkpoint_file: Option<PathBuf>,

    #[arg(long)]
    pub time_budget: Option<f64>,

    #[arg(long)]
    pub debug_view: Option<String>,

    #[arg(long)]
    pub movement_speed: Option<f64>,

    #[arg(long)]
    pub sensitivity: Option<f64>,

    #[arg(long)]
    pub scroll_sensitivity: Option<f64>,

    #[arg(long)]
    pub damping: Option<f64>,

    #[arg(long)]
    pub debounce_ms: Option<u64>,

    #[arg(long)]
    pub exit_after: Option<f64>,
    #[arg(long)]
    pub continuous: bool,
    #[arg(long)]
    pub adaptive: bool,
    #[arg(long)]
    pub watch: bool,
    #[arg(long)]
    pub overlay: bool,
    #[arg(long)]
    pub increasing: bool,
    #[arg(long)]
    pub invalid_pixels: bool,
    #[arg(long)]
    pub capture_mouse: bool,
    #[arg(skip)]
    pub enabled: bool,
    #[arg(skip)]
    pub show_overlay: Option<bool>,
    #[arg(skip)]
    pub tile_size: Option<usize>,
    #[arg(skip)]
    pub batch_size: Option<usize>,
    #[arg(skip)]
    pub partial: bool,
}
fn gamma<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Option<String>, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(if v.is_null() {
        None
    } else {
        Some(
            v.as_str()
                .map(str::to_string)
                .unwrap_or_else(|| v.to_string()),
        )
    })
}
impl Options {
    pub fn apply(&mut self, c: &Self) {
        if c.window_backend.is_some() {
            self.window_backend = c.window_backend.clone();
        }
        if c.window_width.is_some() {
            self.window_width = c.window_width;
        }
        if c.window_height.is_some() {
            self.window_height = c.window_height;
        }
        if c.target_fps.is_some() {
            self.target_fps = c.target_fps;
        }
        if c.render_scale.is_some() {
            self.render_scale = c.render_scale;
        }
        if c.interactive_depth.is_some() {
            self.interactive_depth = c.interactive_depth;
        }
        if c.interactive_scale.is_some() {
            self.interactive_scale = c.interactive_scale;
        }
        if c.idle_threshold_ms.is_some() {
            self.idle_threshold_ms = c.idle_threshold_ms;
        }
        if c.tile_order.is_some() {
            self.tile_order = c.tile_order.clone();
        }
        if c.tone_map.is_some() {
            self.tone_map = c.tone_map.clone();
        }
        if c.gamma.is_some() {
            self.gamma = c.gamma.clone();
        }
        if c.exposure.is_some() {
            self.exposure = c.exposure;
        }
        if c.min_samples.is_some() {
            self.min_samples = c.min_samples;
        }
        if c.max_samples.is_some() {
            self.max_samples = c.max_samples;
        }
        if c.variance_threshold.is_some() {
            self.variance_threshold = c.variance_threshold;
        }
        if c.relative_threshold.is_some() {
            self.relative_threshold = c.relative_threshold;
        }
        if c.checkpoint_interval.is_some() {
            self.checkpoint_interval = c.checkpoint_interval;
        }
        if c.resume.is_some() {
            self.resume = c.resume.clone();
        }
        if c.checkpoint_file.is_some() {
            self.checkpoint_file = c.checkpoint_file.clone();
        }
        if c.time_budget.is_some() {
            self.time_budget = c.time_budget;
        }
        if c.debug_view.is_some() {
            self.debug_view = c.debug_view.clone();
        }
        if c.movement_speed.is_some() {
            self.movement_speed = c.movement_speed;
        }
        if c.sensitivity.is_some() {
            self.sensitivity = c.sensitivity;
        }
        if c.scroll_sensitivity.is_some() {
            self.scroll_sensitivity = c.scroll_sensitivity;
        }
        if c.damping.is_some() {
            self.damping = c.damping;
        }
        if c.debounce_ms.is_some() {
            self.debounce_ms = c.debounce_ms;
        }
        if c.exit_after.is_some() {
            self.exit_after = c.exit_after;
        }
        self.continuous |= c.continuous;
        self.adaptive |= c.adaptive;
        self.watch |= c.watch;
        self.overlay |= c.overlay;
        self.increasing |= c.increasing;
        self.invalid_pixels |= c.invalid_pixels;
        self.capture_mouse |= c.capture_mouse;
    }
    pub fn validate(&self) -> Result<()> {
        if self.window_width.is_some_and(|x| !(1..=16384).contains(&x))
            || self
                .window_height
                .is_some_and(|x| !(1..=16384).contains(&x))
            || self.target_fps.is_some_and(|x| !(1..=500).contains(&x))
            || self.interactive_depth == Some(0)
            || self.min_samples == Some(0)
            || self.max_samples == Some(0)
            || self.max_samples.is_some_and(|x| x > u32::MAX as usize)
            || self.checkpoint_interval == Some(0)
            || [
                self.time_budget,
                self.exit_after,
                self.movement_speed,
                self.sensitivity,
                self.scroll_sensitivity,
                self.damping,
                self.variance_threshold,
                self.relative_threshold,
            ]
            .into_iter()
            .flatten()
            .any(|x| !x.is_finite() || x <= 0.)
            || [self.render_scale, self.interactive_scale]
                .into_iter()
                .flatten()
                .any(|x| !(0.001..=1.).contains(&x))
            || self.exposure.is_some_and(|x| !(-32.0..=32.0).contains(&x))
        {
            return Err("Invalid preview scale, timing, dimensions or sampling parameters".into());
        }
        for (v, valid) in [
            (self.gamma.as_deref(), "2 2.0 2.2 srgb linear"),
            (self.tone_map.as_deref(), "linear reinhard aces"),
            (
                self.tile_order.as_deref(),
                "scanline center_out center-out checkerboard random dynamic",
            ),
            (self.window_backend.as_deref(), "pixels minifb"),
            (
                self.debug_view.as_deref(),
                "beauty normals geometric-normals uv albedo depth samples variance invalid bounces nodes boxes primitives",
            ),
        ] {
            if let Some(x) = v
                && !valid.split_whitespace().any(|s| s == x)
            {
                return Err(format!("Unsupported option {x}. Choose from {valid}").into());
            }
        }
        Ok(())
    }
    pub fn cpu_diagnostic(&self) -> bool {
        matches!(
            self.debug_view.as_deref(),
            Some(
                "variance"
                    | "samples"
                    | "uv"
                    | "geometric-normals"
                    | "bounces"
                    | "nodes"
                    | "boxes"
                    | "primitives"
            )
        )
    }
    pub fn display(&self) -> Display {
        Display {
            stops: self.exposure.unwrap_or_default(),
            tone: match self.tone_map.as_deref() {
                Some("reinhard") => 1,
                Some("aces") => 2,
                _ => 0,
            },
            gamma: match self.gamma.as_deref() {
                Some("2.2") => 1,
                Some("srgb") => 2,
                Some("linear") => 3,
                _ => 0,
            },
            invalid: self.invalid_pixels || self.debug_view.as_deref() == Some("invalid"),
        }
    }
}
#[derive(Default, Clone, Copy, Debug)]
pub struct Display {
    pub stops: f64,
    pub tone: u32,
    pub gamma: u32,
    pub invalid: bool,
}
impl Display {
    pub fn rgb(self, c: Color) -> [u8; 3] {
        if self.invalid && (!c.is_finite() || c.min_element() < 0.) {
            return [255, 0, 255];
        }
        c.to_array().map(|v| {
            if !v.is_finite() {
                return 0;
            }
            let x = (v.max(0.) * self.stops.exp2()).min(1e12);
            let x = match self.tone {
                1 => x / (1. + x),
                2 => x * (2.51 * x + 0.03) / (x * (2.43 * x + 0.59) + 0.14),
                _ => x,
            }
            .min(1.);
            let y = match self.gamma {
                1 => x.powf(1. / 2.2),
                2 if x <= 0.0031308 => 12.92 * x,
                2 => 1.055 * x.powf(1. / 2.4) - 0.055,
                3 => x,
                _ => x.sqrt(),
            };
            (255.999 * y) as u8
        })
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Moment {
    pub count: u64,
    pub mean: f64,
    pub m2: f64,
}
impl Moment {
    pub fn add(&mut self, c: Color) {
        let x = c.dot(Color::new(0.2126, 0.7152, 0.0722));
        self.count += 1;
        let d = x - self.mean;
        self.mean += d / self.count as f64;
        self.m2 += d * (x - self.mean);
    }
    pub fn done(self, o: &Options) -> bool {
        let n = self.count as f64;
        o.adaptive
            && self.count >= o.min_samples.unwrap_or(16).max(2) as u64
            && (self.m2.max(0.) / (n * (n - 1.))).sqrt()
                <= o.variance_threshold.unwrap_or(0.002)
                    + o.relative_threshold.unwrap_or(0.01) * self.mean.abs()
    }
}

pub fn order(cols: usize, rows: usize, kind: &str, seed: u64) -> Vec<usize> {
    let mut v: Vec<_> = (0..cols * rows).collect();
    match kind {
        "center_out" | "center-out" => v.sort_unstable_by_key(|&i| {
            let x = (i % cols) as i64 - (cols / 2) as i64;
            let y = (i / cols) as i64 - (rows / 2) as i64;
            let r = x.abs().max(y.abs());
            (
                r,
                if y == -r {
                    x + r
                } else if x == r {
                    3 * r + y
                } else if y == r {
                    5 * r - x
                } else {
                    7 * r - y
                },
            )
        }),
        "checkerboard" => v.sort_by_key(|i| (i % cols + i / cols) % 2),
        "random" => {
            use rand::{SeedableRng, seq::SliceRandom};
            v.shuffle(&mut rand::rngs::StdRng::seed_from_u64(seed));
        }
        _ => {}
    }
    v
}

pub fn identity(scene: &Scene) -> Result<u64> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    let mut json: serde_json::Value = if let Some(text) = &scene.description {
        serde_json::from_str(text)?
    } else {
        serde_json::from_slice(&std::fs::read(&scene.source)?)?
    };
    if let Some(map) = json.as_object_mut() {
        map.remove("preview");
        map.remove("renderer");
    }
    fn assets(v: &serde_json::Value, dir: &Path, h: &mut DefaultHasher) -> Result<()> {
        match v {
            serde_json::Value::Object(m) => {
                if m.get("type").and_then(|t| t.as_str()) == Some("image")
                    && let Some(p) = m.get("path").and_then(|a| a.as_str())
                {
                    std::fs::read(dir.join(p))?.hash(h)
                }
                for a in m.values() {
                    assets(a, dir, h)?
                }
            }
            serde_json::Value::Array(a) => {
                for x in a {
                    assets(x, dir, h)?
                }
            }
            _ => {}
        }
        Ok(())
    }
    assets(
        &json,
        scene.source.parent().unwrap_or(Path::new(".")),
        &mut h,
    )?;
    json.to_string().hash(&mut h);
    if scene.preview.cpu_diagnostic() {
        scene.preview.debug_view.hash(&mut h)
    }
    let c = &scene.camera;
    let s = &scene.settings;
    let o = &scene.preview;
    format!(
        "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
        c.lookfrom,
        c.lookat,
        c.vup,
        c.vfov,
        c.focus_dist,
        c.defocus_angle,
        c.max_depth,
        c.stratified,
        c.stratified.then_some(c.samples_per_pixel),
        s.integrator,
        s.roulette,
        s.seed,
        o.adaptive,
        o.min_samples,
        o.variance_threshold,
        o.relative_threshold
    )
    .hash(&mut h);
    Ok(h.finish())
}

pub fn save(path: &Path, id: u64, img: &Image) -> Result<()> {
    crate::output::atomic(path, |w| {
        w.write_all(b"RUSTPT01")?;
        for n in [
            id,
            img.width as u64,
            img.height as u64,
            img.samples as u64,
            img.moments.len() as u64,
        ] {
            w.write_all(&n.to_le_bytes())?
        }
        for p in &img.pixels {
            for v in p.to_array() {
                w.write_all(&v.to_le_bytes())?
            }
        }
        for m in &img.moments {
            w.write_all(&m.count.to_le_bytes())?;
            w.write_all(&m.mean.to_le_bytes())?;
            w.write_all(&m.m2.to_le_bytes())?
        }
        Ok(())
    })
}
pub fn load(path: &Path, scene: &Scene) -> Result<Image> {
    let mut r = std::io::BufReader::new(std::fs::File::open(path)?);
    let mut word = || -> std::io::Result<u64> {
        let mut b = [0; 8];
        r.read_exact(&mut b)?;
        Ok(u64::from_le_bytes(b))
    };
    let c = &scene.camera;
    if word()? != u64::from_le_bytes(*b"RUSTPT01")
        || word()? != identity(scene)?
        || word()? != c.image_width as u64
        || word()? != c.initialize().image_height as u64
    {
        return Err("Incompatible checkpoint version, scene, settings or dimensions".into());
    }
    let n = word()? as usize;
    let count = word()? as usize;
    let mut img = Image::new(c.image_width, c.initialize().image_height)?;
    if n == 0
        || n > c.samples_per_pixel
        || count
            != if scene.preview.adaptive || scene.preview.debug_view.as_deref() == Some("variance")
            {
                img.pixels.len()
            } else {
                0
            }
    {
        return Err("Incompatible sample target or variance settings".into());
    }
    img.samples = n;
    for p in &mut img.pixels {
        *p = Color::new(
            f64::from_bits(word()?),
            f64::from_bits(word()?),
            f64::from_bits(word()?),
        );
        if !p.is_finite() {
            return Err("Invalid checkpoint radiance".into());
        }
    }
    for _ in 0..count {
        let m = Moment {
            count: word()?,
            mean: f64::from_bits(word()?),
            m2: f64::from_bits(word()?),
        };
        if m.count == 0 || m.count > n as u64 || !m.mean.is_finite() || !m.m2.is_finite() {
            return Err("Invalid checkpoint statistics".into());
        }
        img.moments.push(m)
    }
    if r.read(&mut [0])? != 0 {
        return Err("Trailing checkpoint data".into());
    }
    Ok(img)
}
