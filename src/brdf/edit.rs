//! Top-level shape identities and replaceable material bindings for interactive scenes.
use crate::{
    bvh::{Bounds, Object},
    hittable::{HitRecord, Hittable, Interval},
    materials::Material,
    parser::Scene,
    ray::Ray,
    renderer::Result,
};
use rand::{SeedableRng, rngs::StdRng};
use serde_json::{Value, json};
use std::{io::Write, sync::Arc};
pub struct Indexed(pub usize, pub Object);
impl Hittable for Indexed {
    fn bounds(&self) -> Bounds {
        self.1.bounds()
    }
    fn hit(&self, ray: &Ray, range: Interval, rng: &mut StdRng) -> Option<HitRecord<'_>> {
        let mut hit = self.1.hit(ray, range, rng)?;
        hit.object = Some(self.0);
        Some(hit)
    }
}
pub type Bindings = Vec<Option<Arc<dyn Material>>>;
impl Scene {
    pub fn hit(&self, ray: &Ray, range: Interval, rng: &mut StdRng) -> Option<HitRecord<'_>> {
        let mut h = self.world.hit(ray, range, rng)?;
        if let Some(i) = h.object
            && let Some(Some(mat)) = self.bindings.get(i)
        {
            h.mat = mat.as_ref()
        }
        Some(h)
    }
    pub fn pick(&self, x: f64, y: f64) -> Option<usize> {
        let camera = &self.camera;
        let frame = camera.initialize();
        let d = frame.pixel00_loc
            + (x * camera.image_width as f64 - 0.5) * frame.pixel_delta_u
            + (y * frame.image_height as f64 - 0.5) * frame.pixel_delta_v
            - camera.lookfrom;
        let ray = Ray::new(
            camera.lookfrom,
            d.normalize(),
            0.5 * (camera.shutter[0] + camera.shutter[1]),
        );
        self.hit(
            &ray,
            Interval {
                min: 0.001,
                max: f64::INFINITY,
            },
            &mut StdRng::seed_from_u64(42),
        )?
        .object
    }
}
#[derive(Clone, Copy, Debug)]
pub enum Edit {
    Pick(f64, f64),
    Field,
    Step(f64),
    Preset,
    Duplicate,
    Save,
    Next,
}
#[derive(Default)]
pub struct Editor {
    pub index: usize,
    field: usize,
    preset: usize,
}
fn fields(m: &Value) -> Vec<&'static str> {
    let mut keys = vec!["red", "green", "blue"];
    match m["type"].as_str() {
        Some("phong" | "blinn_phong") => keys.extend(["shininess", "specular"]),
        Some("pbr" | "disney" | "disney_bsdf") => {
            keys.extend(["roughness", "metallic", "anisotropic"]);
            if m["type"] != "disney_bsdf" {
                keys.push("specular");
            }
            if m["type"] != "pbr" {
                keys.extend([
                    "sheen",
                    "sheen_tint",
                    "clearcoat",
                    "clearcoat_gloss",
                    "subsurface",
                    "specular_tint",
                ]);
            }
            if m["type"] == "disney_bsdf" {
                keys.extend(["specular_transmission", "diffuse_transmission"]);
            }
            if m["type"] != "disney" {
                keys.push("ior");
            }
            keys.push("emission_strength");
        }
        _ => {}
    }
    keys
}
impl Editor {
    pub fn apply(&mut self, scene: &mut Scene, action: Edit) -> Result<String> {
        let mut doc: Value = serde_json::from_str(
            scene
                .description
                .as_deref()
                .ok_or("Missing scene description")?,
        )?;
        if matches!(action, Edit::Save) {
            let path = scene.source.with_extension("edited.json");
            crate::output::atomic(&path, |out| {
                serde_json::to_writer_pretty(&mut *out, &doc)?;
                out.write_all(b"\n")?;
                Ok(())
            })?;
            return Ok(format!("Saved {}", path.display()));
        }
        match action {
            Edit::Pick(x, y) => {
                self.index = scene.pick(x, y).ok_or("No surface at cursor")?;
                self.field = 0;
            }
            Edit::Next => {
                self.index = (self.index + 1)
                    % doc["objects"]
                        .as_array()
                        .ok_or("Expected objects")?
                        .len()
                        .max(1);
                self.field = 0;
            }
            _ => {}
        }
        let mut name = doc["objects"][self.index]["material"]
            .as_str()
            .ok_or("Select a top-level shape with a material")?
            .to_owned();
        let mut m = doc["materials"][&name].clone();
        if m["type"] == "diffuse_light" {
            return Err("Area lights must be edited in JSON".into());
        }
        if matches!(action, Edit::Preset) {
            let presets: Value =
                serde_json::from_str(include_str!("../../scenes/brdf/presets.json"))?;
            let presets = presets.as_object().unwrap();
            m = presets
                .values()
                .nth(self.preset % presets.len())
                .unwrap()
                .clone();
            self.preset += 1;
            self.field = 0;
        }
        let keys = fields(&m);
        if matches!(action, Edit::Field) {
            self.field += 1;
        }
        let key = keys[self.field % keys.len()];
        let color = if m.get("albedo").is_some() {
            "albedo"
        } else if m.get("diffuse").is_some() {
            "diffuse"
        } else {
            "base_color"
        };
        let field = if self.field % keys.len() < 3 {
            if m[color].is_array() {
                Some(&mut m[color][self.field % keys.len()])
            } else {
                None
            }
        } else {
            Some(&mut m[key])
        };
        let mut value = String::from("map");
        if let Some(item) = field {
            if let Edit::Step(delta) = action {
                let (lo, hi, step, start) = match key {
                    "shininess" => (1., 2048., 4., 32.),
                    "ior" => (1.01, 3., 0.05, 1.5),
                    "emission_strength" => (0., 100., 0.25, 1.),
                    "roughness" | "specular" | "sheen_tint" => (0., 1., 0.05, 0.5),
                    "clearcoat_gloss" => (0., 1., 0.05, 1.),
                    _ => (0., 1., 0.05, 0.),
                };
                if item.is_string() {
                    return Err("Edit mapped parameters in the scene".into());
                }
                let x = item.as_f64().or_else(|| item[0].as_f64()).unwrap_or(start);
                *item = json!((x + step * delta).clamp(lo, hi));
            }
            value = item.to_string();
        }
        if matches!(action, Edit::Duplicate) {
            let mut i = 1;
            while doc["materials"].get(format!("{name}_{i}")).is_some() {
                i += 1;
            }
            name = format!("{name}_{i}");
            doc["objects"][self.index]["material"] = json!(name);
        }
        if matches!(action, Edit::Duplicate | Edit::Preset | Edit::Step(_)) {
            doc["materials"][&name] = m.clone();
            scene.rebind(doc)?;
        }
        Ok(format!(
            "Object {} | {} / {} | {} {}",
            self.index, name, m["type"], key, value
        ))
    }
}
