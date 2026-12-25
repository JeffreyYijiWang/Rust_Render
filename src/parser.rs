use crate::camera::Camera;
use crate::hittable::World;
use crate::materials::{
    Material,
    Lambertian,
    Metal,
    Dielectric,
};
use crate::math::{Color, Point3, Real, Vec3};
use crate::sphere::Sphere;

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
    camera: CameraConfig,
    materials: HashMap<String, MaterialConfig>,
    objects: Vec<ObjectConfig>,
}


// ============================================================
// Camera Configuration
// ============================================================

#[derive(Debug, Deserialize)]
struct CameraConfig {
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
}


// ============================================================
// Material Configuration
// ============================================================

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum MaterialConfig {
    Lambertian {
        albedo: [Real; 3],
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
        radius: Real,
        material: String,
    },
}


// ============================================================
// Runtime Scene
// ============================================================

pub struct Scene {
    pub camera: Camera,
    pub world: World,
}


// ============================================================
// Material Construction
// ============================================================

impl MaterialConfig {
    fn build(self) -> Arc<dyn Material> {
        match self {
            Self::Lambertian { albedo } => {
                Arc::new(
                    Lambertian::new(Color::from_array(albedo))
                )
            }

            Self::Metal { albedo ,fuzz} => {
                Arc::new(
                    Metal::new(Color::from_array(albedo), fuzz)
                )
            }

            Self::Dielectric { refractive_index } => {
                Arc::new(
                    Dielectric::new(refractive_index)
                )
            }
        }
    }
}


// ============================================================
// Scene Loading
// ============================================================

pub fn load_scene(
    path: impl AsRef<Path>,
) -> Result<Scene, Box<dyn Error>> {
    // Read JSON file
    let contents = fs::read_to_string(path)?;

    // Deserialize JSON into Rust configuration structs
    let config: SceneConfig = serde_json::from_str(&contents)?;

    // Validate camera parameters
    if config.camera.image_width == 0
        || config.camera.samples_per_pixel == 0
        || config.camera.aspect_ratio <= 0.0
    {
        return Err("Invalid camera configuration".into());
    }

    // Construct camera
    let camera = Camera {
        aspect_ratio: config.camera.aspect_ratio,
        image_width: config.camera.image_width,
        samples_per_pixel: config.camera.samples_per_pixel,
        max_depth: config.camera.max_depth,
        vfov: config.camera.vfov.unwrap_or(90.0),
        lookfrom: config.camera.lookfrom.map(Point3::from_array).unwrap_or(Point3::ZERO),
        lookat: config.camera.lookat.map(Point3::from_array).unwrap_or(Point3::NEG_Z),
        vup: config.camera.vup.map(Vec3::from_array).unwrap_or(Vec3::Y),
        defocus_angle: config.camera.defocus_angle,
        focus_dist: config.camera.focus_dist.unwrap_or(1.0),
    };
    camera.validate()?;

    // Construct material lookup table
    let mut materials: HashMap<String, Arc<dyn Material>> =
        HashMap::new();

    for (name, material_config) in config.materials {
        let material = material_config.build();

        materials.insert(name, material);
    }

    // Construct world
    let mut world = World::default();

    for object in config.objects {
        match object {
            ObjectConfig::Sphere {
                center,
                radius,
                material,
            } => {
                // Validate geometry
                if radius <= 0.0 || !radius.is_finite() {
                    return Err(
                        format!("Invalid sphere radius: {radius}").into()
                    );
                }

                // Look up shared material
                let mat = materials.get(&material)
                    .ok_or_else(|| {
                        format!("Unknown material: {material}")
                    })?;

                // Construct sphere
                let sphere = Sphere::new(
                    Point3::from_array(center),
                    radius,
                    Arc::clone(mat),
                );

                world.add(sphere);
            }
        }
    }

    Ok(Scene { camera, world })
}
