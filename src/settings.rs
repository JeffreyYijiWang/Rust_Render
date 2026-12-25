use clap::{Parser, ValueEnum};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

macro_rules! options {
 ($name:ident,$default:ident,$($v:ident),+) => {
 #[derive(Debug,Default,Clone,Copy,Serialize,Deserialize,ValueEnum,PartialEq,Eq)]
 #[serde(rename_all="kebab-case")]
 pub enum $name { #[default] $default,$($v),+ }
 };
}
options!(
    Backend, Rayon, Auto, Sequential, Crossbeam, Hybrid, Gpu, VulkanRt
);
options!(Accel, Median, None, Sah);
options!(
    Integrator, Path, Normals, Albedo, Depth, Bsdf, Direct, Light, Nee, Mis, Balance, Power
);
options!(Format, P3, P6, Png);
options!(RtMode, Query, Pipeline);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub backend: Backend,
    pub acceleration: Accel,
    pub integrator: Integrator,
    pub threads: usize,
    pub tile_size: usize,
    pub seed: u64,
    pub leaf_size: usize,
    pub batch_size: usize,
    pub progressive: bool,
    pub roulette: Option<u32>,
    pub linear: bool,
    pub stats: bool,
    pub progress: bool,
    pub gpu: usize,
    pub workgroup_size: String,
    pub rt_mode: RtMode,
    pub allow_fallback: bool,
    pub format: Option<Format>,
    pub checkpoint: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            backend: Backend::Rayon,
            acceleration: Accel::Median,
            integrator: Integrator::Path,
            threads: std::thread::available_parallelism().map_or(1, usize::from),
            tile_size: 16,
            seed: 42,
            leaf_size: 4,
            batch_size: 4,
            progressive: false,
            roulette: None,
            linear: false,
            stats: false,
            progress: false,
            gpu: 0,
            workgroup_size: "8x8".into(),
            rt_mode: RtMode::Query,
            allow_fallback: false,
            format: None,
            checkpoint: false,
        }
    }
}
#[derive(Parser, Debug, Clone)]
#[command(
    about = "Path tracer. Optional Cargo features: gpu (wgpu), vulkan (ash), viewer. Legacy scaling: --bench SCENE [COUNTS] [ROUNDS] [DIR]"
)]
pub struct Cli {
    #[arg(long)]
    pub sms_mode: Option<String>,
    #[arg(long)]
    pub sms_estimator: Option<String>,
    #[arg(long)]
    pub sms_seed: Option<String>,
    #[arg(long)]
    pub sms_trials: Option<usize>,
    #[command(flatten)]
    pub shading: crate::brdf::tools::Overrides,
    pub scene: Option<PathBuf>,
    pub destination: Option<PathBuf>,
    #[arg(long, short)]
    pub output: Option<PathBuf>,
    #[arg(long)]
    pub backend: Option<Backend>,
    #[arg(long)]
    pub acceleration: Option<Accel>,
    #[arg(long)]
    pub integrator: Option<Integrator>,
    #[arg(long)]
    pub threads: Option<usize>,
    #[arg(long)]
    pub tile_size: Option<usize>,
    #[arg(long)]
    pub leaf_size: Option<usize>,
    #[arg(long)]
    pub seed: Option<u64>,
    #[arg(long)]
    pub samples: Option<usize>,
    #[arg(long)]
    pub depth: Option<u32>,
    #[arg(long)]
    pub width: Option<usize>,
    #[arg(long)]
    pub height: Option<usize>,
    #[arg(long)]
    pub batch_size: Option<usize>,
    #[arg(long)]
    pub roulette: Option<u32>,
    #[arg(long)]
    pub format: Option<Format>,
    #[arg(long)]
    pub gpu: Option<usize>,
    #[arg(long)]
    pub rt_mode: Option<RtMode>,
    #[arg(long)]
    pub workgroup_size: Option<String>,
    #[arg(long)]
    pub progressive: bool,
    #[arg(long)]
    pub checkpoint: bool,
    #[arg(long)]
    pub linear: bool,
    #[arg(long)]
    pub progress: bool,
    #[arg(long)]
    pub stats: bool,
    #[arg(long)]
    pub preview: bool,
    #[arg(long)]
    pub benchmark: bool,
    #[arg(long)]
    pub benchmark_all: bool,
    #[arg(long)]
    pub system_info: bool,
    #[arg(long)]
    pub list_gpus: bool,
    #[arg(long)]
    pub gpu_info: bool,
    #[arg(long)]
    pub allow_fallback: bool,
    #[arg(long)]
    pub viewer: bool,
    /// Open an interactive window (requires preview). --preview stays offline.
    #[arg(long)]
    pub interactive: bool,
    #[command(flatten)]
    pub controls: crate::progressive::Options,
}
impl Settings {
    pub fn apply(&mut self, c: &Cli) {
        macro_rules! take { ($($key:ident),*)=>{$(if let Some(x)=c.$key.clone(){self.$key=x;})*};}
        take!(
            backend,
            acceleration,
            integrator,
            threads,
            tile_size,
            leaf_size,
            seed,
            batch_size,
            gpu,
            rt_mode,
            workgroup_size
        );
        self.roulette = c.roulette.or(self.roulette);
        self.format = c.format.or(self.format);
        self.progressive |= c.progressive;
        self.checkpoint |= c.checkpoint;
        self.linear |= c.linear;
        self.progress |= c.progress;
        self.stats |= c.stats;
        self.allow_fallback |= c.allow_fallback;
    }
}
