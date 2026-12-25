//! Shading closures. All directions point away from a hit, PDFs use solid angle.
pub mod edit;
mod lobes;
pub mod microfacet;
pub mod tools;
use crate::{hittable::HitRecord, materials::Material, renderer::Result, texture::Texture};
use glam::{DMat3, DVec3 as V};
pub use lobes::{Components, Flags, Sample};
use microfacet::{Distribution, Ndf};
use serde::Deserialize;
use std::{collections::HashMap, sync::Arc};

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u32)]
pub enum Model {
    Lambertian = 0,
    Phong = 5,
    BlinnPhong,
    Pbr,
    Disney,
    DisneyBsdf,
}
#[derive(Debug, Clone, Copy, serde::Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Strategy {
    #[default]
    Vndf,
    Ndf,
    Uniform,
    Cosine,
}
#[derive(Debug, Clone, Copy, serde::Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Fresnel {
    #[default]
    Schlick,
    #[serde(alias = "dielectric")]
    Exact,
}
#[derive(Debug, Clone, Copy, serde::Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Geometry {
    Smith,
    #[default]
    SmithCorrelated,
    DisneyLegacy,
}
#[derive(Debug, Clone, Copy, serde::Serialize, Deserialize)]
#[serde(untagged)]
pub enum Spec {
    Amount(f64),
    Color([f64; 3]),
}
#[derive(Debug, Clone, Copy, serde::Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Params {
    #[serde(alias = "diffuse", alias = "albedo")]
    pub base_color: [f64; 3],
    pub emission: [f64; 3],
    pub emission_strength: f64,
    pub metallic: f64,
    pub roughness: f64,
    pub shininess: f64,
    pub specular: Option<Spec>,
    pub specular_tint: f64,
    pub anisotropic: f64,
    pub sheen: f64,
    pub sheen_tint: f64,
    pub clearcoat: f64,
    pub clearcoat_gloss: f64,
    pub subsurface: f64,
    pub ior: f64,
    pub specular_transmission: f64,
    pub diffuse_transmission: f64,
    pub thin: bool,
    pub normalized: bool,
    pub ka: f64,
    pub kd: f64,
    pub ks: f64,
    pub ambient: [f64; 3],
    pub distribution: Distribution,
    pub sampling: Strategy,
    pub geometry: Geometry,
    pub fresnel: Fresnel,
    pub tangent_rotation: f64,
    pub uv_scale: [f64; 2],
    pub uv_offset: [f64; 2],
}
impl Default for Params {
    fn default() -> Self {
        Self {
            base_color: [0.6; 3],
            emission: [0.; 3],
            emission_strength: 1.,
            metallic: 0.,
            roughness: 0.5,
            shininess: 32.,
            specular: None,
            specular_tint: 0.,
            anisotropic: 0.,
            sheen: 0.,
            sheen_tint: 0.5,
            clearcoat: 0.,
            clearcoat_gloss: 1.,
            subsurface: 0.,
            ior: 1.5,
            specular_transmission: 0.,
            diffuse_transmission: 0.,
            thin: false,
            normalized: true,
            ka: 0.,
            kd: 1.,
            ks: 1.,
            ambient: [1.; 3],
            distribution: Distribution::Ggx,
            sampling: Strategy::Vndf,
            geometry: Geometry::SmithCorrelated,
            fresnel: Fresnel::Schlick,
            tangent_rotation: 0.,
            uv_scale: [1.; 2],
            uv_offset: [0.; 2],
        }
    }
}
impl Params {
    pub fn validate(&self, m: Model) -> Result<()> {
        let p = *self;
        for x in p
            .base_color
            .into_iter()
            .chain([
                p.metallic,
                p.roughness,
                p.specular_tint,
                p.anisotropic,
                p.sheen,
                p.sheen_tint,
                p.clearcoat,
                p.clearcoat_gloss,
                p.subsurface,
                p.specular_transmission,
                p.diffuse_transmission,
                p.kd,
                p.ks,
                p.ka,
            ])
            .chain(p.spec(m).to_array())
        {
            if !(0.0..=1.).contains(&x) {
                return Err(format!("{m:?} color or coefficient {x} must be within [0,1]").into());
            }
        }
        if p.emission
            .into_iter()
            .chain(p.ambient)
            .chain([p.emission_strength])
            .any(|v| v < 0. || !v.is_finite())
            || !(1.0..=10.).contains(&p.ior)
            || !(1.0..=1e6).contains(&p.shininess)
        {
            return Err("Invalid emission, ambient, IOR or shininess".into());
        }
        if !p.tangent_rotation.is_finite()
            || p.uv_scale
                .into_iter()
                .chain(p.uv_offset)
                .any(|v| !v.is_finite())
        {
            return Err("Invalid tangent or texture transform".into());
        }
        if p.geometry == Geometry::DisneyLegacy && m != Model::Disney {
            return Err("disney_legacy requires disney".into());
        }
        let legacy = matches!(m, Model::Phong | Model::BlinnPhong);
        if !legacy && !p.normalized {
            return Err("Classic mode requires Phong or Blinn-Phong".into());
        }
        if p.distribution == Distribution::Gtr1
            || (m != Model::Pbr && p.distribution != Distribution::Ggx)
        {
            return Err(
                "Only PBR accepts a selectable GGX, Beckmann or Blinn-Phong distribution".into(),
            );
        }
        if m != Model::DisneyBsdf
            && (p.thin || p.specular_transmission > 0. || p.diffuse_transmission > 0.)
        {
            return Err("Transmission settings require disney_bsdf".into());
        }
        if p.ior == 1. && p.specular_transmission > 0. && !p.thin {
            return Err("Use ior > 1 for solid microfacet transmission".into());
        }
        if !matches!(m, Model::Disney | Model::DisneyBsdf)
            && (p.clearcoat + p.sheen + p.subsurface + p.specular_tint) > 0.
        {
            return Err("Sheen, clearcoat, subsurface and specular tint require Disney".into());
        }
        if p.anisotropic > 0. && (legacy || p.distribution == Distribution::BlinnPhong) {
            return Err("Anisotropy requires GGX or Beckmann".into());
        }
        if legacy
            && p.normalized
            && (V::from(p.base_color) * p.kd + p.spec(m) * p.ks).max_element() > 1. + 1e-12
        {
            return Err("Normalized diffuse + specular must be <= 1 per channel".into());
        }
        Ok(())
    }
    pub fn spec(self, m: Model) -> V {
        match self.specular {
            Some(Spec::Amount(s)) => V::splat(s),
            Some(Spec::Color(c)) => c.into(),
            None => V::splat(match m {
                Model::Pbr => ((self.ior - 1.) / (self.ior + 1.)).powi(2),
                Model::Disney | Model::DisneyBsdf => 0.5,
                _ => 0.2,
            }),
        }
    }
}
#[derive(Debug, Clone, Copy)]
enum Map {
    Base,
    Rough,
    Metal,
    Normal,
    Emit,
    Spec,
    Aniso,
    Coat,
    Gloss,
    Sheen,
    Trans,
    Subsurface,
    Tint,
    SheenTint,
    CoatGloss,
}
#[derive(Debug)]
pub struct Advanced {
    pub model: Model,
    pub params: Params,
    maps: Vec<(Map, Arc<Texture>, bool)>,
}
impl Advanced {
    pub fn parse(
        m: Model,
        mut value: serde_json::Value,
        textures: &HashMap<String, Arc<Texture>>,
    ) -> Result<Self> {
        let doc = value.as_object_mut().ok_or("Expected a material object")?;
        doc.remove("type");
        for (alias, key) in [
            ("baseColor", "base_color"),
            ("sheenTint", "sheen_tint"),
            ("clearcoatGloss", "clearcoat_gloss"),
            ("specularTint", "specular_tint"),
        ] {
            if let Some(value) = doc.remove(alias)
                && doc.insert(key.into(), value).is_some()
            {
                return Err(format!("Duplicate {key}").into());
            }
        }
        let mut maps = Vec::new();
        for (key, slot) in [
            ("base_color", Map::Base),
            ("roughness", Map::Rough),
            ("metallic", Map::Metal),
            ("normal", Map::Normal),
            ("emission", Map::Emit),
            ("specular", Map::Spec),
            ("anisotropic", Map::Aniso),
            ("clearcoat", Map::Coat),
            ("clearcoat_roughness", Map::Gloss),
            ("sheen", Map::Sheen),
            ("transmission", Map::Trans),
            ("subsurface", Map::Subsurface),
            ("specular_tint", Map::Tint),
            ("sheen_tint", Map::SheenTint),
            ("clearcoat_gloss", Map::CoatGloss),
        ] {
            let field = format!("{key}_map");
            if let Some(v) = doc.remove(&field).or_else(|| {
                if doc.get(key).is_some_and(|x| x.is_string()) {
                    doc.remove(key)
                } else {
                    None
                }
            }) {
                let name = v
                    .as_str()
                    .or_else(|| v["texture"].as_str())
                    .ok_or_else(|| format!("Expected texture name for {field}"))?;
                let texture = textures
                    .get(name)
                    .ok_or_else(|| format!("Unknown texture {name}"))?
                    .clone();
                let color = matches!(slot, Map::Base | Map::Emit);
                let srgb = match v.get("color_space").and_then(|x| x.as_str()) {
                    None => color && matches!(&*texture, Texture::Image(..)),
                    Some("linear") => false,
                    Some("srgb") if color => true,
                    _ => return Err(format!("Invalid color space on {field}").into()),
                };
                maps.push((slot, texture, srgb));
            }
        }
        let params: Params = serde_json::from_value(value)?;
        params.validate(m)?;
        Ok(Self {
            model: m,
            params,
            maps,
        })
    }
    pub fn has_maps(&self) -> bool {
        !self.maps.is_empty()
    }
    fn resolve(&self, h: &HitRecord) -> Surface {
        let mut p = self.params;
        let mut nh = V::Z;
        if !self.maps.is_empty() {
            let mut hit = h.clone();
            hit.uv = (
                h.uv.0 * p.uv_scale[0] + p.uv_offset[0],
                h.uv.1 * p.uv_scale[1] + p.uv_offset[1],
            );
            for (slot, map, srgb) in &self.maps {
                let c = map.value_linear(&hit, *srgb).max(V::ZERO);
                let s = c.x.clamp(0., 1.);
                match slot {
                    Map::Base => p.base_color = c.min(V::ONE).into(),
                    Map::Emit => p.emission = c.into(),
                    Map::Rough => p.roughness = s,
                    Map::Metal => p.metallic = s,
                    Map::Aniso => p.anisotropic = s,
                    Map::Coat => p.clearcoat = s,
                    Map::Gloss => p.clearcoat_gloss = 1. - s,
                    Map::Subsurface => p.subsurface = s,
                    Map::Tint => p.specular_tint = s,
                    Map::SheenTint => p.sheen_tint = s,
                    Map::CoatGloss => p.clearcoat_gloss = s,
                    Map::Sheen => p.sheen = s,
                    Map::Trans => p.specular_transmission = s,
                    Map::Spec => p.specular = Some(Spec::Color(c.min(V::ONE).into())),
                    Map::Normal => nh = (c * 2. - V::ONE).normalize_or_zero(),
                }
            }
        }
        let mut surface = Surface::new(self.model, p, h.normal, h.front_face);
        if nh.z > 0. && nh != V::Z {
            let ns = surface.frame * nh;
            surface.frame = basis(ns, surface.frame.x_axis, 0.);
        }
        surface
    }
}
impl Material for Advanced {
    fn surface(&self, h: &HitRecord) -> Option<Surface> {
        Some(self.resolve(h))
    }
    fn emitted(&self, h: &HitRecord) -> V {
        if self.maps.is_empty() {
            return V::from(self.params.emission) * self.params.emission_strength;
        }
        let p = self.resolve(h).p;
        V::from(p.emission) * p.emission_strength
    }
}
pub fn basis(n: V, t: V, angle: f64) -> DMat3 {
    let x = (t - n * t.dot(n))
        .try_normalize()
        .unwrap_or_else(|| n.any_orthonormal_vector());
    let (s, c) = angle.to_radians().sin_cos();
    let x = c * x + s * n.cross(x);
    DMat3::from_cols(x, n.cross(x), n)
}
#[derive(Debug, Clone, Copy)]
pub struct Surface {
    pub model: Model,
    pub p: Params,
    pub frame: DMat3,
    pub ng: V,
    pub eta: f64,
    pub ndf: Ndf,
}
impl Surface {
    pub fn new(model: Model, p: Params, n: V, front: bool) -> Self {
        let mut ndf = Ndf::ggx(
            p.roughness * p.roughness,
            p.anisotropic,
            p.sampling == Strategy::Vndf,
        );
        if model == Model::BlinnPhong || p.distribution == Distribution::BlinnPhong {
            ndf.dist = Distribution::BlinnPhong;
            ndf.exponent = if model == Model::BlinnPhong {
                p.shininess
            } else {
                (2. / ndf.x.powi(2) - 2.).max(0.)
            };
            ndf.x = (2. / (ndf.exponent + 2.)).sqrt();
            ndf.y = ndf.x;
            ndf.visible = false;
        } else if p.distribution == Distribution::Beckmann {
            ndf.dist = p.distribution;
            ndf.visible = false;
        }
        let eta = if front || p.thin { p.ior } else { 1. / p.ior };
        Self {
            model,
            p,
            ng: n,
            eta,
            ndf,
            frame: basis(
                n,
                if n.y.abs() < 0.999 {
                    V::Y.cross(n)
                } else {
                    V::X
                },
                p.tangent_rotation,
            ),
        }
    }
    pub fn base(self) -> V {
        V::from(self.p.base_color)
    }
}
