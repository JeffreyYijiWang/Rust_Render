//! Pointer-free scene data shared by WGSL and Vulkan. Each lane group is 16 bytes.
use crate::{
    bvh::{Bounds, flatten},
    math::Vec3,
    parser::Scene,
    renderer::{Image, Result},
    settings::Integrator,
};
use bytemuck::{Pod, Zeroable};
use glam::DMat3;
use serde_json::Value;
use std::collections::HashMap;
type F = [f32; 4];
fn v(p: Vec3, w: f32) -> F {
    [p.x as f32, p.y as f32, p.z as f32, w]
}
fn vec3(x: &Value) -> Result<Vec3> {
    Ok(Vec3::from(serde_json::from_value::<[f64; 3]>(x.clone())?))
}
fn scalar(x: &Value) -> Result<f32> {
    Ok(x.as_f64().ok_or("Expected a number in GPU scene")? as f32)
}
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
#[repr(C, align(16))]
pub struct Primitive {
    pub a: F,
    pub b: F,
    pub c: F,
    pub meta: [u32; 4],
}
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C, align(16))]
pub struct Node {
    pub lo: F,
    pub hi: F,
    pub links: [u32; 4],
}
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C, align(16))]
pub struct Params {
    pub eye: F,
    pub corner: F,
    pub du: F,
    pub dv: F,
    pub lu: F,
    pub lv: F,
    pub sky: F,
    pub dims: [u32; 4],
    pub batch: [u32; 4],
    pub options: [u32; 4],
    pub extra: [u32; 4],
}
pub struct Packed {
    pub params: Params,
    pub prim: Vec<Primitive>,
    pub nodes: Vec<Node>,
    pub mats: Vec<[F; 4]>,
    pub texels: Vec<u32>,
    pub lights: Vec<u32>,
    pub bounds: Vec<Bounds>,
}
impl Packed {
    pub fn parameters(scene: &Scene) -> Params {
        let s = &scene.settings;
        let c = &scene.camera;
        let frame = c.initialize();
        let (lu, lv) = frame.lens.unwrap_or_default();
        let mode = match s.integrator {
            Integrator::Normals => 1,
            Integrator::Albedo => 2,
            Integrator::Depth => 3,
            Integrator::Bsdf => 0,
            Integrator::Direct | Integrator::Light => 4,
            Integrator::Nee => 5,
            Integrator::Mis | Integrator::Power => 6,
            Integrator::Balance => 7,
            Integrator::Path => match c.sampler.mode {
                crate::pdf::Sampling::Material => 0,
                crate::pdf::Sampling::Mixture => 8,
                crate::pdf::Sampling::Targets => 9,
                crate::pdf::Sampling::UniformHemisphere => 10,
            },
        };
        Params {
            eye: v(c.lookfrom, c.shutter[0] as f32),
            corner: v(frame.pixel00_loc, c.shutter[1] as f32),
            du: v(frame.pixel_delta_u, 0.),
            dv: v(frame.pixel_delta_v, 0.),
            lu: v(lu, 0.),
            lv: v(lv, 0.),
            sky: v(
                c.background.unwrap_or_default(),
                if c.background.is_some() { 1. } else { 0. },
            ),
            dims: [
                c.image_width as u32,
                frame.image_height as u32,
                c.max_depth,
                c.samples_per_pixel as u32,
            ],
            batch: [0, 0, s.seed as u32, (s.seed >> 32) as u32],
            options: [mode, s.roulette.unwrap_or(u32::MAX), 0, 0],
            extra: [0, 0, c.stratified as u32, 0],
        }
    }
    pub fn new(scene: &Scene) -> Result<Self> {
        if scene.sms.is_some() || scene.camera.optics.advanced() {
            return Err("SMS and advanced camera optics require a CPU backend".into());
        }
        if scene.environment.is_some() || scene.debug_brdf.is_some() {
            return Err("HDR environments and BRDF diagnostics require CPU rendering".into());
        }
        let s = &scene.settings;
        let params = Self::parameters(scene);
        let mode = params.options[0];
        let mut data = Self {
            params,
            prim: vec![],
            nodes: vec![],
            mats: vec![],
            texels: vec![],
            lights: vec![],
            bounds: vec![],
        };
        let doc: Value = if let Some(text) = &scene.description {
            serde_json::from_str(text)?
        } else {
            serde_json::from_str(&std::fs::read_to_string(&scene.source)?)?
        };
        let mut ids = HashMap::new();
        let mut media = Vec::new();
        let mut important = Vec::new();
        for (name, m) in doc["materials"].as_object().ok_or("Missing materials")? {
            use crate::brdf::{Advanced, Model};
            if let Ok(model) = serde_json::from_value::<Model>(m["type"].clone())
                && model != Model::Lambertian
            {
                let a = Advanced::parse(model, m.clone(), &HashMap::new()).map_err(|e| {
                    format!("Device material '{name}' (named parameter maps require CPU): {e}")
                })?;
                let p = a.params;
                let index = data.mats.len() as u32;
                ids.insert(name.clone(), index);
                if matches!(mode, 8 | 9)
                    && doc["camera"]["importance"]
                        .as_array()
                        .is_some_and(|arr| arr.iter().any(|k| k == name))
                {
                    important.push(index);
                }
                let floats = |v: [f64; 4]| v.map(|x| x as f32);
                data.mats.push([
                    v(p.base_color.into(), model as u32 as f32),
                    floats([p.roughness, 0., p.metallic, p.anisotropic]),
                    v(p.spec(model), p.sheen_tint as f32),
                    floats([p.specular_tint, 0., 0., p.normalized as u8 as f64]),
                ]);
                data.mats.push([
                    floats([p.sheen, p.clearcoat, p.clearcoat_gloss, p.subsurface]),
                    floats([
                        p.shininess,
                        p.ior,
                        p.specular_transmission,
                        p.diffuse_transmission,
                    ]),
                    [
                        p.distribution as u32 as f32,
                        p.sampling as u32 as f32,
                        p.geometry as u32 as f32,
                        p.fresnel as u32 as f32,
                    ],
                    floats([p.ks, p.kd, p.thin as u8 as f64, p.tangent_rotation]),
                ]);
                data.mats.push([
                    v(Vec3::from(p.emission) * p.emission_strength, 0.),
                    v(Vec3::from(p.ambient) * p.ka, 0.),
                    [0.; 4],
                    [0.; 4],
                ]);
                continue;
            }
            let kind = match m["type"].as_str() {
                Some("lambertian") => 0.,
                Some("metal") => 1.,
                Some("dielectric") => 2.,
                Some("diffuse_light") => 3.,
                _ => return Err("Unsupported device material".into()),
            };
            let index = data.mats.len() as u32;
            ids.insert(name.clone(), index);
            if if matches!(mode, 8 | 9) {
                doc["camera"]["importance"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|k| k == name))
            } else {
                kind == 3.
            } {
                important.push(index);
            }
            let mut mat = [[0.; 4]; 4];
            mat[1][0] = if kind == 2. {
                scalar(&m["refractive_index"])?
            } else {
                m["fuzz"].as_f64().unwrap_or(0.).clamp(0., 1.) as f32
            };
            mat[2][3] = if m["one_sided"] == true { 1. } else { 0. };
            let albedo = if let Some(key) = m["texture"].as_str() {
                &doc["textures"][key]
            } else if kind == 3. {
                &m["emission"]
            } else {
                &m["albedo"]
            };
            let color = if kind == 2. {
                Vec3::ONE
            } else if albedo.is_array() {
                vec3(albedo)?
            } else {
                match albedo["type"].as_str() {
                    Some("checker") => {
                        mat[1][1] = 1.;
                        mat[1][2] = scalar(&albedo["scale"])?;
                        mat[2] = v(vec3(&albedo["odd"])?, mat[2][3]);
                        vec3(&albedo["even"])?
                    }
                    Some("noise") => {
                        mat[1][3] = f32::from_bits(data.texels.len() as u32);
                        crate::texture::Perlin::upload(&mut data.texels);
                        mat[1][1] = 2.;
                        mat[1][2] = scalar(&albedo["scale"])?;
                        Vec3::ONE
                    }
                    Some("image") => {
                        if albedo["wrap"] == true || albedo["bilinear"] == true {
                            return Err(
                                "Wrapped or bilinear image textures require a CPU backend".into()
                            );
                        }
                        let file = scene
                            .source
                            .parent()
                            .unwrap_or(std::path::Path::new("."))
                            .join(albedo["path"].as_str().ok_or("Missing texture path")?);
                        let pixels = image::open(file)?.into_rgba8();
                        mat[1][1] = 3.;
                        mat[1][3] = f32::from_bits(data.texels.len() as u32);
                        mat[3] = [pixels.width() as f32, pixels.height() as f32, 0., 0.];
                        data.texels
                            .extend(pixels.pixels().map(|p| u32::from_le_bytes(p.0)));
                        Vec3::ONE
                    }
                    _ => return Err("Unsupported GPU texture".into()),
                }
            };
            mat[0] = v(color, kind);
            data.mats.push(mat);
        }
        for obj in doc["objects"].as_array().ok_or("Missing objects")? {
            if obj["type"] == "constant_medium" {
                let mut boundary = &obj["boundary"];
                let mut rot = DMat3::IDENTITY;
                let mut offset = Vec3::ZERO;
                while boundary["type"] == "instance" {
                    if !boundary["translate"].is_null() {
                        offset += rot * vec3(&boundary["translate"])?;
                    }
                    rot *= DMat3::from_rotation_y(
                        boundary["rotate_y"].as_f64().unwrap_or(0.).to_radians(),
                    );
                    boundary = &boundary["object"];
                }
                let id = data.mats.len() as u32;
                let mut mat = [[0.; 4]; 4];
                mat[0] = v(vec3(&obj["albedo"])?, 4.);
                data.mats.push(mat);
                let density = scalar(&obj["density"])?;
                let (kind, center, half) = match boundary["type"].as_str() {
                    Some("sphere") if boundary["center2"].is_null() => (
                        3,
                        vec3(&boundary["center"])?,
                        Vec3::splat(scalar(&boundary["radius"])? as f64),
                    ),
                    Some("box") => {
                        let a = vec3(&boundary["min"])?;
                        let b = vec3(&boundary["max"])?;
                        (4, 0.5 * (a + b), 0.5 * (b - a).abs())
                    }
                    _ => return Err("Device media require a stationary sphere or box".into()),
                };
                media.push(Primitive {
                    a: v(rot * center + offset, density),
                    b: v(half, 0.),
                    c: v(rot.x_axis, 0.),
                    meta: [kind, id, 0, 0],
                });
                continue;
            }
            data.object(obj, &ids, DMat3::IDENTITY, Vec3::ZERO)?;
        }
        let tree = flatten(&data.bounds, s.acceleration, s.leaf_size);
        data.prim = tree.order.iter().map(|&i| data.prim[i]).collect();
        data.bounds = tree.order.iter().map(|&i| data.bounds[i]).collect();
        for (i, p) in data.prim.iter().enumerate() {
            if important.contains(&p.meta[1]) && p.meta[0] <= 1 {
                data.lights.push(i as u32);
            }
        }
        data.params.options[2] = data.lights.len() as u32;
        data.params.options[3] = data.prim.len() as u32;
        data.nodes = tree
            .nodes
            .iter()
            .map(|n| Node {
                lo: v(n.bounds.min - 0.001, 0.),
                hi: v(n.bounds.max + 0.001, 0.),
                links: [n.first, n.count, n.right, 0],
            })
            .collect();
        if data.lights.is_empty() {
            data.lights.push(0);
        }
        if data.texels.is_empty() {
            data.texels.push(0);
        }
        if data.prim.is_empty() {
            return Err("GPU scene has no primitives".into());
        }
        data.params.extra[1] = media.len() as u32;
        data.params.extra[0] = data.mats.len() as u32;
        data.params.extra[3] = scene.analytic.len() as u32;
        for l in &scene.analytic {
            use crate::brdf::tools::Light;
            let (origin, color) = match *l {
                Light::Point {
                    position,
                    intensity,
                } => (v(position.into(), 1.), intensity),
                Light::Directional {
                    direction,
                    radiance,
                } => (v(-Vec3::from(direction).normalize(), 0.), radiance),
            };
            data.mats
                .push([origin, v(color.into(), 0.), [0.; 4], [0.; 4]]);
        }
        data.prim.extend(media);
        Ok(data)
    }
    fn object(
        &mut self,
        o: &Value,
        ids: &HashMap<String, u32>,
        rot: DMat3,
        offset: Vec3,
    ) -> Result<()> {
        let point = |x: &Value| -> Result<Vec3> { Ok(rot * vec3(x)? + offset) };
        let material = || {
            ids.get(o["material"].as_str().unwrap_or(""))
                .copied()
                .ok_or("Unknown material")
        };
        match o["type"].as_str() {
            Some("group") => {
                for child in o["objects"].as_array().ok_or("Invalid group")? {
                    self.object(child, ids, rot, offset)?;
                }
            }
            Some("instance") => self.object(
                &o["object"],
                ids,
                rot * DMat3::from_rotation_y(o["rotate_y"].as_f64().unwrap_or(0.).to_radians()),
                if o["translate"].is_null() {
                    offset
                } else {
                    point(&o["translate"])?
                },
            )?,
            Some("sphere") => {
                let a = point(&o["center"])?;
                let b = if o["center2"].is_null() {
                    a
                } else {
                    point(&o["center2"])?
                };
                let r = scalar(&o["radius"])?;
                self.prim.push(Primitive {
                    a: v(a, r),
                    b: v(b, 0.),
                    c: [0.; 4],
                    meta: [0, material()?, 0, 0],
                });
                self.bounds.push(Bounds {
                    min: a.min(b) - r as f64,
                    max: a.max(b) + r as f64,
                });
            }
            Some("quad" | "triangle") => {
                let a = point(o.get("q").unwrap_or(&o["origin"]))?;
                self.quad(
                    a,
                    rot * vec3(&o["u"])?,
                    rot * vec3(&o["v"])?,
                    material()?,
                    if o["type"] == "triangle" { 2 } else { 1 },
                );
            }
            Some("box") => {
                let a = vec3(&o["min"])?;
                let b = vec3(&o["max"])?;
                let p = rot * a.min(b) + offset;
                let d = (b - a).abs();
                let (x, y, z) = (
                    rot * Vec3::X * d.x,
                    rot * Vec3::Y * d.y,
                    rot * Vec3::Z * d.z,
                );
                for (q, u, v) in [
                    (p + z, x, y),
                    (p + x, -x, y),
                    (p + x + z, -z, y),
                    (p, z, y),
                    (p + y + z, x, -z),
                    (p, x, z),
                ] {
                    self.quad(q, u, v, material()?, 1);
                }
            }
            _ => return Err(format!("Unsupported GPU geometry: {}", o["type"]).into()),
        }
        Ok(())
    }
    fn quad(&mut self, q: Vec3, u: Vec3, w: Vec3, mat: u32, kind: u32) {
        self.prim.push(Primitive {
            a: v(q, 0.),
            b: v(u, 0.),
            c: v(w, 0.),
            meta: [kind, mat, 0, 0],
        });
        self.bounds.push(
            Bounds {
                min: q + u.min(Vec3::ZERO) + w.min(Vec3::ZERO),
                max: q + u.max(Vec3::ZERO) + w.max(Vec3::ZERO),
            }
            .pad(),
        );
    }
    pub fn size(&self) -> u64 {
        self.params.dims[0] as u64 * self.params.dims[1] as u64 * 16
    }
    pub fn slices(&self) -> [&[u8]; 6] {
        [
            bytemuck::bytes_of(&self.params),
            bytemuck::cast_slice(&self.prim),
            bytemuck::cast_slice(&self.nodes),
            bytemuck::cast_slice(&self.mats),
            bytemuck::cast_slice(&self.texels),
            bytemuck::cast_slice(&self.lights),
        ]
    }
    pub fn image(&self, bytes: &[u8]) -> Result<Image> {
        let mut img = Image::new(self.params.dims[0] as usize, self.params.dims[1] as usize)?;
        img.samples = self.params.dims[3] as usize;
        for (p, v) in img
            .pixels
            .iter_mut()
            .zip(bytemuck::cast_slice::<u8, F>(bytes))
        {
            *p = Vec3::new(v[0] as f64, v[1] as f64, v[2] as f64);
        }
        Ok(img)
    }
}
#[test]
fn layouts() {
    assert_eq!(std::mem::size_of::<Params>(), 176);
    assert_eq!(std::mem::size_of::<Node>(), 48);
    assert_eq!(std::mem::offset_of!(Primitive, meta), 48);
}
