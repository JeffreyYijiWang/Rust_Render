//! Strict adapter for the four Figure 4/5 XML fixtures, no runtime XML dependency.
use glam::{DMat3 as M, DVec3 as V};
use render::renderer::Result;
use roxmltree::Node;
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path};
type Vars = BTreeMap<String, String>;
fn error(n: Node, msg: &str) -> Box<dyn std::error::Error> {
    format!(
        "{} <{}>: {msg}",
        n.document().text_pos_at(n.range().start),
        n.tag_name().name()
    )
    .into()
}
fn attr<'a>(n: Node<'a, '_>, k: &str) -> Result<&'a str> {
    n.attribute(k)
        .ok_or_else(|| error(n, &format!("Missing {k}")))
}
fn child<'a, 'b>(n: Node<'a, 'b>, tag: &str) -> Result<Node<'a, 'b>> {
    n.children()
        .find(|x| x.has_tag_name(tag))
        .ok_or_else(|| error(n, &format!("Expected {tag}")))
}
fn named<'a, 'b>(n: Node<'a, 'b>, key: &str) -> Result<Node<'a, 'b>> {
    n.children()
        .find(|x| x.attribute("name") == Some(key))
        .ok_or_else(|| error(n, &format!("Expected {key}")))
}
fn val(n: Node, key: &str, v: &Vars) -> Result<String> {
    let s = attr(n, key)?;
    if let Some(k) = s.strip_prefix('$') {
        return v
            .get(k)
            .cloned()
            .ok_or_else(|| error(n, "Unknown variable"));
    }
    Ok(s.into())
}
fn num(n: Node, key: &str, v: &Vars) -> Result<f64> {
    val(n, key, v)?
        .parse()
        .map_err(|_| error(n, "Expected number"))
}
fn xyz(n: Node, v: &Vars) -> Result<V> {
    Ok(V::new(num(n, "x", v)?, num(n, "y", v)?, num(n, "z", v)?))
}
fn vec3(n: Node, key: &str, v: &Vars) -> Result<V> {
    let s = val(n, key, v)?;
    let a = s
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|x| !x.is_empty())
        .map(str::parse::<f64>)
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|_| error(n, "Invalid vector"))?;
    match a.as_slice() {
        [r, g, b] => Ok(V::new(*r, *g, *b)),
        [x] if n.has_tag_name("spectrum") => Ok(V::splat(*x)),
        _ => Err(error(n, "Expected RGB or scalar spectrum")),
    }
}
fn prop(n: Node, k: &str, v: &Vars) -> Result<String> {
    val(named(n, k)?, "value", v)
}
fn transform(shape: Node, vars: &Vars) -> Result<(M, V)> {
    let mut m = M::IDENTITY;
    let mut p = V::ZERO;
    if let Some(t) = shape.children().find(|x| x.has_tag_name("transform")) {
        for n in t.children().filter(Node::is_element) {
            let a = xyz(n, vars)?;
            let r = match n.tag_name().name() {
                "scale" => M::from_diagonal(a),
                "rotate" => M::from_axis_angle(
                    a.try_normalize().ok_or_else(|| error(n, "Rotation axis"))?,
                    num(n, "angle", vars)?.to_radians(),
                ),
                "translate" => {
                    p += a;
                    continue;
                }
                _ => return Err(error(n, "Unsupported transform")),
            };
            m = r * m;
            p = r * p
        }
    }
    Ok((m, p))
}
fn import(file: &Path, out: &Path, overrides: &Vars) -> Result<Value> {
    let xml = fs::read_to_string(file)?;
    let tree = roxmltree::Document::parse_with_options(
        &xml,
        roxmltree::ParsingOptions {
            allow_dtd: false,
            ..Default::default()
        },
    )?;
    let root = tree.root_element();
    let mut vars = Vars::new();
    for n in root.descendants().filter(Node::is_element) {
        let tag = n.tag_name().name();
        match tag {
            "default" => {
                let k = attr(n, "name")?;
                vars.insert(
                    k.into(),
                    overrides
                        .get(k)
                        .cloned()
                        .unwrap_or(attr(n, "value")?.into()),
                );
            }
            "scene" | "transform" | "integrator" | "shape" | "lookat" | "scale" | "rotate"
            | "translate" => {}
            "bsdf"
                if matches!(
                    attr(n, "type")?,
                    "conductor" | "twosided" | "normalmap" | "diffuse"
                ) => {}
            "emitter" if attr(n, "type")? == "area" => {}
            "film" if attr(n, "type")? == "hdrfilm" => {}
            "sensor" if attr(n, "type")? == "perspective" => {}
            "sampler" if attr(n, "type")? == "independent" => {}
            "rfilter" if attr(n, "type")? == "gaussian" => {}
            "float" | "integer" | "string" | "boolean" | "spectrum" | "rgb" | "point"
                if matches!(
                    attr(n, "name")?,
                    "sample_count"
                        | "width"
                        | "height"
                        | "near_clip"
                        | "far_clip"
                        | "fov"
                        | "fov_axis"
                        | "p0"
                        | "p1"
                        | "radius"
                        | "radiance"
                        | "reflectance"
                        | "caustic_receiver"
                        | "caustic_emitter_single"
                        | "caustic_caster_single"
                        | "material"
                        | "filename"
                ) => {}
            _ => return Err(error(n, "Unsupported element or property")),
        }
    }
    let camera = child(root, "sensor")?;
    let film = child(camera, "film")?;
    let look = child(child(camera, "transform")?, "lookat")?;
    let width = prop(film, "width", &vars)?.parse::<usize>()?;
    let height = prop(film, "height", &vars)?.parse::<usize>()?;
    let spp = prop(child(camera, "sampler")?, "sample_count", &vars)?.parse::<usize>()?;
    if prop(camera, "fov_axis", &vars)? != "larger" {
        return Err(error(camera, "Only larger-axis FOV is supported"));
    }
    let angle = prop(camera, "fov", &vars)?.parse::<f64>()?;
    let vfov = 2.
        * ((angle.to_radians() / 2.).tan() * height as f64 / width.max(height) as f64)
            .atan()
            .to_degrees();
    let integrator = attr(child(root, "integrator")?, "type")?;
    let mode = match integrator {
        "path_sms_ss" => "mis",
        "path" => "path",
        "direct" => "direct",
        _ => return Err(error(root, "Unsupported integrator")),
    };
    let mut mats = json!({});
    let mut roles = json!({});
    let mut ids = vec![];
    let mut objects = vec![];
    for (i, n) in root
        .children()
        .filter(|x| x.has_tag_name("shape"))
        .enumerate()
    {
        let name = format!("shape_{i}");
        let (m, p) = transform(n, &vars)?;
        let mut o = match attr(n, "type")? {
            "rectangle" => {
                json!({"type":"quad","q":(p-m.x_axis-m.y_axis).to_array(),"u":(2.*m.x_axis).to_array(),"v":(2.*m.y_axis).to_array()})
            }
            "cylinder" => {
                let a = |key| vec3(named(n, key)?, "value", &vars);
                let (start, end, r, seam) =
                    if n.children().any(|x| x.attribute("name") == Some("p0")) {
                        if m != M::IDENTITY || p != V::ZERO {
                            return Err(error(n, "Transformed path tubes not supported"));
                        }
                        (
                            a("p0")?,
                            a("p1")?,
                            prop(n, "radius", &vars)?.parse::<f64>()?,
                            None,
                        )
                    } else {
                        if (m.x_axis.length() - m.y_axis.length()).abs() > 1e-8
                            || m.determinant() <= 0.
                            || m.x_axis.dot(m.z_axis).abs()
                                + m.y_axis.dot(m.z_axis).abs()
                                + m.x_axis.dot(m.y_axis).abs()
                                > 1e-7
                        {
                            return Err(error(n, "Expected round cylinder"));
                        }
                        (
                            p,
                            p + m.z_axis,
                            m.x_axis.length(),
                            Some(m.x_axis.normalize().to_array()),
                        )
                    };
                json!({"type":"cylinder","p0":start.to_array(),"p1":end.to_array(),"radius":r,"seam":seam})
            }
            _ => return Err(error(n, "Unknown primitive")),
        };
        o["material"] = json!(name);
        for b in n.descendants().filter(|x| x.has_tag_name("boolean")) {
            let k = attr(b, "name")?;
            let active = val(b, "value", &vars)?.parse::<bool>()?;
            o[k] = json!(active);
            if active {
                if !roles[k].is_null() {
                    return Err(error(b, "Duplicate role"));
                }
                roles[k] = json!(i)
            }
        }
        let mut layers = vec![];
        let material = if let Some(e) = n.children().find(|x| x.has_tag_name("emitter")) {
            json!({"type":"diffuse_light","emission":vec3(named(e,"radiance")?,"value",&vars)?.to_array(),"one_sided":true})
        } else {
            let mut b = child(n, "bsdf")?;
            loop {
                let kind = attr(b, "type")?;
                layers.push(kind);
                match kind {
                    "twosided" => b = child(b, "bsdf")?,
                    "normalmap" => {
                        let rel = prop(b, "filename", &vars)?;
                        let dir = file.parent().unwrap();
                        let mut path = dir.join(&rel);
                        if !path.is_file() {
                            path = dir.join(Path::new(&rel).file_name().ok_or("Invalid map")?)
                        }
                        if !path.is_file() {
                            return Err(error(b, "Missing original EXR"));
                        }
                        o["normal_map"] =
                            json!(path.strip_prefix(out)?.to_string_lossy().replace('\\', "/"));
                        b = child(b, "bsdf")?;
                    }
                    "diffuse" => {
                        break json!({"type":"lambertian","albedo":vec3(named(b,"reflectance")?,"value",&vars)?.to_array()});
                    }
                    "conductor" => {
                        let tint = if b
                            .children()
                            .any(|x| x.attribute("name") == Some("material"))
                        {
                            if prop(b, "material", &vars)? != "Au" {
                                return Err(error(b, "Expected Au"));
                            }
                            [1., 0.766, 0.336]
                        } else {
                            [1.; 3]
                        };
                        break json!({"type":"metal","albedo":tint,"fuzz":0.});
                    }
                    _ => return Err(error(b, "Unsupported BSDF")),
                }
            }
        };
        mats[&name] = material;
        ids.push(json!({"id":i,"material":name,"source_line":tree.text_pos_at(n.range().start).row,"layers":layers}));
        objects.push(o)
    }
    let mut doc = json!({"camera":{"image_width":width,"image_height":height,"aspect_ratio":width as f64/height as f64,"samples_per_pixel":spp,"lookfrom":vec3(look,"origin",&vars)?.to_array(),"lookat":vec3(look,"target",&vars)?.to_array(),"vup":vec3(look,"up",&vars)?.to_array(),"vfov":vfov,"max_depth":12},
 "renderer":{"integrator":mode,"seed":42,"acceleration":"sah","roulette":5},
 "background":[0,0,0],"objects":objects,"materials":mats,
 "mitsuba":{"roles":roles,"defaults":vars,"integrator":integrator,"near":prop(camera,"near_clip",&vars)?.parse::<f64>()?,"far":prop(camera,"far_clip",&vars)?.parse::<f64>()?,"filter":attr(child(film,"rfilter")?,"type")?,"sampler":"independent"}});
    doc["camera"]["clip"] = json!([doc["mitsuba"]["near"], doc["mitsuba"]["far"]]);
    if integrator == "path_sms_ss" {
        doc["sms"] = json!({"mode":"combined","estimator":"bernoulli","seed_strategy":"uniform","constraint":"angle_difference","receiver":roles["caustic_receiver"],"casters":[roles["caustic_caster_single"]],"emitter":roles["caustic_emitter_single"],"events":["reflect"],"max_newton_iterations":20,"residual_tolerance":1e-5,"match_tolerance":1e-4});
    }
    let target = out.join(file.file_name().unwrap()).with_extension("json");

    fs::write(&target, serde_json::to_string_pretty(&doc)? + "\n")?;
    render::parser::load_scene(&target)?;
    Ok(json!({"source":file,"scene":target,"shapes":ids,"roles":roles}))
}
fn main() -> Result<()> {
    let out = Path::new("scenes/ring");
    let mut manifest = vec![];
    let mut vars = Vars::new();
    for arg in std::env::args().skip(1) {
        let (k, v) = arg.split_once('=').ok_or("Expected key=value")?;
        vars.insert(k.into(), v.into());
    }
    for name in [
        "ring",
        "ring_notebook_simple",
        "ring_notebook_normalmapped",
        "ring_paths",
    ] {
        let path = out.join(format!("input/{name}.xml"));
        manifest.push(import(&path, out, &vars).map_err(|e| format!("{name}: {e}"))?);
    }
    fs::write(
        out.join("manifest.json"),
        serde_json::to_string_pretty(&manifest)? + "\n",
    )?;
    Ok(())
}
