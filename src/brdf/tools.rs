use crate::{renderer::Result, settings::Cli};
use serde_json::{Value, json};
#[derive(Default, clap::Args, Clone, Debug)]
pub struct Overrides {
    #[arg(
        long,
        help = "Replace the model on --material-target or the named 'subject' material"
    )]
    pub material: Option<String>,
    #[arg(long)]
    pub material_target: Option<String>,
    #[arg(long)]
    pub material_preset: Option<String>,
    #[arg(long)]
    pub roughness: Option<f64>,
    #[arg(long)]
    pub metallic: Option<f64>,
    #[arg(long)]
    pub shininess: Option<f64>,
    #[arg(long)]
    pub specular: Option<f64>,
    #[arg(long)]
    pub anisotropic: Option<f64>,
    #[arg(long)]
    pub clearcoat: Option<f64>,
    #[arg(long)]
    pub sheen: Option<f64>,
    #[arg(long)]
    pub ior: Option<f64>,
    #[arg(long)]
    pub distribution: Option<String>,
    #[arg(long)]
    pub geometry_function: Option<String>,
    #[arg(long)]
    pub fresnel: Option<String>,
    #[arg(long)]
    pub brdf_sampling: Option<String>,
    #[arg(long,value_parser=["beauty","diffuse","specular","d","f","g","coat","sheen","subsurface","transmission","pdf","direction","energy","invalid"])]
    pub debug_brdf: Option<String>,
    #[arg(long)]
    pub white_furnace: bool,
    #[arg(long)]
    pub compare_materials: bool,
}
pub fn preset(name: &str) -> Result<Value> {
    let presets: Value = serde_json::from_str(include_str!("../../scenes/brdf/presets.json"))?;
    presets
        .get(name)
        .cloned()
        .ok_or_else(|| format!("Unknown preset {name}. See scenes/brdf/presets.json").into())
}
pub fn apply(text: &str, cli: &Cli) -> Result<Option<String>> {
    let a = &cli.shading;
    let mut props = json!({});
    macro_rules! take{($($k:ident),*)=>{$(if let Some(v)=&a.$k{props[stringify!($k)]=json!(v);})*}}
    take!(
        roughness,
        metallic,
        shininess,
        specular,
        anisotropic,
        clearcoat,
        sheen,
        ior,
        distribution,
        fresnel
    );
    if let Some(v) = &a.geometry_function {
        props["geometry"] = json!(v);
    }
    if let Some(v) = &a.brdf_sampling {
        props["sampling"] = json!(v);
    }
    let change = a.material.is_some() || a.material_preset.is_some() || props != json!({});
    if !change && !a.white_furnace {
        return Ok(None);
    }
    let mut doc: Value = serde_json::from_str(text)?;
    if change {
        let key = a.material_target.as_deref().unwrap_or("subject");
        let m = doc["materials"]
            .get_mut(key)
            .ok_or_else(|| format!("Missing material '{key}'. Specify --material-target NAME"))?;
        if let Some(name) = &a.material_preset {
            *m = preset(name)?;
        }
        if let Some(model) = &a.material {
            let color = ["base_color", "albedo", "diffuse"]
                .iter()
                .find_map(|k| m[*k].as_array().cloned())
                .unwrap_or_else(|| vec![json!(0.55); 3]);
            *m = json!({"type":model});
            m[if model == "lambertian" {
                "albedo"
            } else {
                "base_color"
            }] = json!(color);
        }
        for (k, v) in props.as_object().unwrap() {
            m[k] = v.clone();
        }
        if m["type"] == "lambertian" && props != json!({}) {
            return Err("Lambertian has no glossy parameters".into());
        }
        println!("Overriding all uses of '{key}': {m}");
    }
    if a.white_furnace {
        doc["background"] = json!([1, 1, 1]);
        doc["camera"]["background"] = json!([1, 1, 1]);
        doc["lights"] = json!([]);
        doc.as_object_mut().unwrap().remove("environment");
        for m in doc["materials"]
            .as_object_mut()
            .ok_or("Expected materials")?
            .values_mut()
        {
            if m["type"] == "diffuse_light" {
                *m = json!({"type":"lambertian","albedo":[1,1,1]})
            } else if let Some(o) = m.as_object_mut() {
                o.remove("emission");
                o.remove("emission_map");
            }
        }
    }
    Ok(Some(doc.to_string()))
}
#[derive(Debug, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Light {
    Point {
        position: [f64; 3],
        intensity: [f64; 3],
    },
    Directional {
        direction: [f64; 3],
        radiance: [f64; 3],
    },
}
impl Light {
    pub fn at(&self, p: glam::DVec3) -> (glam::DVec3, f64, glam::DVec3) {
        use glam::DVec3 as V;
        match *self {
            Self::Point {
                position,
                intensity,
            } => {
                let d = V::from(position) - p;
                (
                    d.normalize_or_zero(),
                    d.length(),
                    V::from(intensity) / d.length_squared().max(1e-24),
                )
            }
            Self::Directional {
                direction,
                radiance,
            } => (
                -V::from(direction).normalize_or_zero(),
                f64::INFINITY,
                V::from(radiance),
            ),
        }
    }
}
