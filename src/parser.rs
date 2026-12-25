use crate::bvh::{self, Object};
use crate::camera::Camera;
use crate::geometry::{Instance, Medium, Quad, cuboid_with};
use crate::materials::{Dielectric, Lambertian, Material, Metal};
use crate::materials::{DiffuseLight, Isotropic};
use crate::math::{Color, Point3, Real, Vec3};
use crate::pdf::{Sampler, Sampling, Target};
use crate::settings::{Cli, Settings};
use crate::sphere::Sphere;
use crate::texture::Texture;
use crate::texture::TextureConfig;
use glam::DMat3;

use serde::Deserialize;

use std::collections::HashMap;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::sync::Arc;

// ============================================================
// Scene Configuration
// ============================================================

#[derive(Debug, Deserialize)]
struct SceneConfig {
    #[serde(default)] preview:crate::progressive::Options,
    #[serde(default)]
    renderer: Settings,
    #[serde(default)]
    textures: HashMap<String, TextureConfig>,
    background: Option<[Real; 3]>,
    camera: CameraConfig,
    materials: HashMap<String, MaterialConfig>,
    objects: Vec<ObjectConfig>,
}

// ============================================================
// Camera Configuration
// ============================================================

#[derive(Debug, Deserialize)]
struct CameraConfig {
    shutter_open: Option<f64>,
    shutter_close: Option<f64>,
    image_height: Option<usize>,
    #[serde(default)]
    sampling: Sampling,
    #[serde(default)]
    stratified: bool,
    #[serde(default)]
    importance: Vec<String>,
    aspect_ratio: Real,
    image_width: usize,
    samples_per_pixel: usize,
    max_depth: u32,
    vfov: Option<Real>,
    lookfrom: Option<[Real; 3]>,
    lookat: Option<[Real; 3]>,
    vup: Option<[Real; 3]>,
    #[serde(default)]
    defocus_angle: Real,
    focus_dist: Option<Real>,
    background: Option<[Real; 3]>,
}

// ============================================================
// Material Configuration
// ============================================================

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum MaterialConfig {
    DiffuseLight {
        emission: TextureConfig,
        #[serde(default)]
        one_sided: bool,
    },
    Lambertian {
        albedo: Option<TextureConfig>,
        texture: Option<String>,
    },

    Metal {
        albedo: [Real; 3],
        #[serde(default)]
        fuzz: Real,
    },

    Dielectric {
        refractive_index: Real,
    },
}

// ============================================================
// Geometry Configuration
// ============================================================

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ObjectConfig {
    Sphere {
        center: [Real; 3],
        center2: Option<[Real; 3]>,
        radius: Real,
        material: String,
    },
    Triangle {
        #[serde(alias = "origin")]
        q: [Real; 3],
        u: [Real; 3],
        v: [Real; 3],
        material: String,
    },
    Quad {
        #[serde(alias = "origin")]
        q: [Real; 3],
        u: [Real; 3],
        v: [Real; 3],
        material: String,
    },
    Box {
        min: [Real; 3],
        max: [Real; 3],
        material: String,
    },
    Group {
        objects: Vec<ObjectConfig>,
    },
    Instance {
        object: Box<ObjectConfig>,
        #[serde(default)]
        rotate_y: Real,
        #[serde(default)]
        translate: [Real; 3],
    },
    ConstantMedium {
        boundary: Box<ObjectConfig>,
        density: Real,
        albedo: TextureConfig,
    },
}

pub struct Scene {
    pub preview:crate::progressive::Options,
    pub settings: Settings,
    pub lights: Sampler,
    pub build_seconds: f64,
    pub source: std::path::PathBuf,
    pub camera: Camera,
    pub world: Object,
}

type LoadResult<T> = Result<T, Box<dyn Error>>;
type Materials = HashMap<String, Arc<dyn Material>>;

impl MaterialConfig {
    fn build(
        self,
        dir: &Path,
        textures: &HashMap<String, Arc<Texture>>,
    ) -> LoadResult<Arc<dyn Material>> {
        Ok(match self {
            Self::Lambertian { albedo, texture } => {
                Arc::new(Lambertian::new(match (albedo, texture) {
                    (Some(a), None) => a.build(dir)?,
                    (None, Some(name)) => textures
                        .get(&name)
                        .cloned()
                        .ok_or_else(|| format!("Unknown texture: {name}"))?,
                    _ => return Err("Lambertian requires exactly one of albedo or texture".into()),
                }))
            }
            Self::DiffuseLight {
                emission,
                one_sided,
            } => Arc::new(DiffuseLight {
                emission: emission.build(dir)?,
                one_sided,
            }),
            Self::Metal { albedo, fuzz } => Arc::new(Metal::new(albedo.into(), fuzz)),
            Self::Dielectric { refractive_index } => {
                if refractive_index <= 0.0 {
                    return Err("Invalid refractive index".into());
                }
                Arc::new(Dielectric::new(refractive_index))
            }
        })
    }
}

impl ObjectConfig {
    // Use the actual scene geometry, including nested rigid transforms.
    fn targets(&self, name: &str, rotation: DMat3, offset: Vec3, out: &mut Vec<Target>) {
        let point = |p: [f64; 3]| rotation * Vec3::from(p) + offset;
        match self {
            Self::Sphere {
                center,
                center2,
                radius,
                material,
            } if material == name => {
                out.push(Target::Sphere {
                    start: point(*center),
                    end: point(center2.unwrap_or(*center)),
                    radius: *radius,
                });
            }
            Self::Quad { q, u, v, material } if material == name => {
                out.push(Target::Quad {
                    q: point(*q),
                    u: rotation * Vec3::from(*u),
                    v: rotation * Vec3::from(*v),
                });
            }
            Self::Group { objects } => {
                for object in objects {
                    object.targets(name, rotation, offset, out);
                }
            }
            Self::Instance {
                object,
                rotate_y,
                translate,
            } => {
                object.targets(
                    name,
                    rotation * DMat3::from_rotation_y(rotate_y.to_radians()),
                    point(*translate),
                    out,
                );
            }
            _ => {}
        }
    }

    fn build(self, mats: &Materials, dir: &Path, settings: &Settings) -> LoadResult<Object> {
        let mat = |name: &str| {
            mats.get(name)
                .cloned()
                .ok_or_else(|| format!("Unknown material: {name}"))
        };
        Ok(match self {
            Self::Sphere {
                center,
                center2,
                radius,
                material,
            } => {
                if radius <= 0.0 {
                    return Err(format!("Invalid sphere radius: {radius}").into());
                }
                let mut sphere = Sphere::new(center.into(), radius, mat(&material)?);
                if let Some(end) = center2 {
                    sphere.end = end.into();
                }
                Box::new(sphere)
            }
            Self::Triangle { q, u, v, material } => {
                let mut tri = Quad::new(q.into(), u.into(), v.into(), mat(&material)?)?;
                tri.triangle = true;
                Box::new(tri)
            }
            Self::Quad { q, u, v, material } => {
                Box::new(Quad::new(q.into(), u.into(), v.into(), mat(&material)?)?)
            }
            Self::Box { min, max, material } => cuboid_with(
                min.into(),
                max.into(),
                mat(&material)?,
                settings.acceleration,
                settings.leaf_size,
            )?,
            Self::Group { objects } => {
                let children = objects
                    .into_iter()
                    .map(|o| o.build(mats, dir, settings))
                    .collect::<LoadResult<Vec<_>>>()?;
                bvh::configured(children, settings.acceleration, settings.leaf_size)
            }
            Self::Instance {
                object,
                rotate_y,
                translate,
            } => Box::new(Instance::new(
                object.build(mats, dir, settings)?,
                rotate_y,
                translate.into(),
            )),
            Self::ConstantMedium {
                boundary,
                density,
                albedo,
            } => {
                if density <= 0.0 {
                    return Err("Medium density must be positive".into());
                }
                Box::new(Medium {
                    boundary: boundary.build(mats, dir, settings)?,
                    density,
                    phase: Isotropic(albedo.build(dir)?),
                })
            }
        })
    }
}

pub fn load_scene(path: impl AsRef<Path>) -> Result<Scene, Box<dyn Error>> {
    load_with(path.as_ref(), None)
}
pub fn load_with(path: &Path, cli: Option<&Cli>) -> LoadResult<Scene> {
    let mut scene = parse(
        &fs::read_to_string(path)?,
        path.parent().unwrap_or(Path::new(".")),
        cli,
    )?;
    scene.source = path.to_owned();
    Ok(scene)
}
#[cfg(test)]
pub(crate) fn parse_scene(contents: &str, dir: &Path) -> LoadResult<Scene> {
    parse(contents, dir, None)
}
fn parse(contents: &str, dir: &Path, cli: Option<&Cli>) -> LoadResult<Scene> {
    let mut config: SceneConfig = serde_json::from_str(contents)?;
    let settings = &mut config.renderer;
    let c = &mut config.camera;
    if let Some(args) = cli {
        settings.apply(args);
        if args.preview {
            c.image_width = c.image_width.min(320);
            c.image_height = None;
            c.samples_per_pixel = c.samples_per_pixel.min(8);
            c.max_depth = c.max_depth.min(8);
        }
        c.image_width = args.width.unwrap_or(c.image_width);
        c.image_height = args.height.or(c.image_height);
        c.samples_per_pixel = args.samples.unwrap_or(c.samples_per_pixel);
        c.max_depth = args.depth.unwrap_or(c.max_depth);
    }
    let o=&mut config.preview;
    let window=cli.is_some_and(|a|a.interactive||a.viewer);
    if window {
      if cli.unwrap().backend.is_none() && !serde_json::from_str::<serde_json::Value>(contents)?["renderer"]["backend"].is_string(){ settings.backend=crate::settings::Backend::Hybrid; }
      if cli.unwrap().batch_size.is_none(){settings.batch_size=o.batch_size.unwrap_or(1);}
      if cli.unwrap().tile_size.is_none(){settings.tile_size=o.tile_size.unwrap_or(settings.tile_size);}
      o.tile_order.get_or_insert("center_out".into());
    }else{*o=Default::default();}
    if let Some(a)=cli{o.apply(&a.controls);}
    o.validate()?;
    if o.continuous && !window && o.time_budget.is_none(){return Err("Offline continuous mode needs --time-budget".into())}
    if o.adaptive||o.continuous||o.time_budget.is_some(){c.stratified=false;}
    if o.continuous||o.time_budget.is_some(){c.samples_per_pixel=u32::MAX as usize;}
    if let Some(max)=o.max_samples {c.samples_per_pixel=max;}
    if let Some(view)=o.debug_view.as_deref(){
      use crate::settings::Integrator::*;
      settings.integrator=match view{"normals"=>Normals,"depth"=>Depth,"albedo"=>Albedo,_=>settings.integrator};
    }
    settings.progressive |= settings.checkpoint||window||o.adaptive||o.continuous||o.increasing||o.resume.is_some()||o.checkpoint_file.is_some()||o.time_budget.is_some()||o.tile_order.is_some()||o.debug_view.is_some()||o.exposure.is_some()||o.tone_map.is_some()||o.gamma.is_some();
    if o.checkpoint_interval.is_some()&&o.checkpoint_file.is_none(){return Err("Use --checkpoint-file with --checkpoint-interval".into())}
    if settings.progressive && settings.batch_size>u32::MAX as usize{return Err("Batch size exceeds u32".into())}
    if !(1..=1024).contains(&settings.threads)
        || !(1..=1024).contains(&settings.tile_size)
        || settings.leaf_size == 0
        || settings.batch_size == 0
    {
        return Err("Invalid thread count, tile size, leaf size or batch size".into());
    }
    let height = c
        .image_height
        .unwrap_or(((c.image_width as f64 / c.aspect_ratio) as usize).max(1));
    if height == 0
        || height > 100000
        || c.image_width > 100000
        || c.samples_per_pixel > u32::MAX as usize
    {
        return Err("Invalid dimensions or sample count".into());
    }
    let shutter = [c.shutter_open.unwrap_or(0.), c.shutter_close.unwrap_or(1.)];
    if shutter[0] < 0. || shutter[1] > 1. || shutter[1] < shutter[0] {
        return Err("Shutter must satisfy 0 <= open <= close <= 1".into());
    }
    let mut lights = Sampler::default();
    let mut names: Vec<_> = config
        .materials
        .iter()
        .filter_map(|(key, m)| matches!(m, MaterialConfig::DiffuseLight { .. }).then_some(key))
        .collect();
    names.sort();
    for name in names {
        for o in &config.objects {
            o.targets(name, DMat3::IDENTITY, Vec3::ZERO, &mut lights.targets);
        }
    }
    // Validate camera parameters
    if config.camera.image_width == 0
        || config.camera.samples_per_pixel == 0
        || config.camera.aspect_ratio <= 0.0
    {
        return Err("Invalid camera configuration".into());
    }

    let mut targets = Vec::new();
    for name in &config.camera.importance {
        let previous = targets.len();
        for object in &config.objects {
            object.targets(name, DMat3::IDENTITY, Vec3::ZERO, &mut targets);
        }
        if previous == targets.len() {
            return Err(
                format!("No visible quad or sphere uses importance material '{name}'").into(),
            );
        }
    }
    if matches!(
        config.camera.sampling,
        Sampling::Targets | Sampling::Mixture
    ) && targets.is_empty()
    {
        return Err("Set camera.importance to a list of quad or sphere material names".into());
    }

    // Construct camera
    let camera = Camera {
        shutter,
        height: config.camera.image_height,
        sampler: Sampler {
            mode: config.camera.sampling,
            targets,
        },
        stratified: config.camera.stratified,
        background: config
            .camera
            .background
            .or(config.background)
            .map(Color::from_array),
        aspect_ratio: config.camera.aspect_ratio,
        image_width: config.camera.image_width,
        samples_per_pixel: config.camera.samples_per_pixel,
        max_depth: config.camera.max_depth,
        vfov: config.camera.vfov.unwrap_or(90.0),
        lookfrom: config
            .camera
            .lookfrom
            .map(Point3::from_array)
            .unwrap_or(Point3::ZERO),
        lookat: config
            .camera
            .lookat
            .map(Point3::from_array)
            .unwrap_or(Point3::NEG_Z),
        vup: config.camera.vup.map(Vec3::from_array).unwrap_or(Vec3::Y),
        defocus_angle: config.camera.defocus_angle,
        focus_dist: config.camera.focus_dist.unwrap_or(1.0),
    };
    camera.validate()?;

    let mut textures = HashMap::new();
    for (name, tex) in config.textures {
        textures.insert(name, tex.build(dir)?);
    }
    let mut materials = Materials::new();
    for (name, material) in config.materials {
        materials.insert(name, material.build(dir, &textures)?);
    }
    let start = std::time::Instant::now();
    let world = ObjectConfig::Group {
        objects: config.objects,
    }
    .build(&materials, dir, settings)?;
    Ok(Scene {
        preview:config.preview,
        camera,
        world,
        settings: config.renderer,
        lights,
        build_seconds: start.elapsed().as_secs_f64(),
        source: Default::default(),
    })
}
