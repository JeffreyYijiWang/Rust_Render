//! GPU mesh studies using the shop BVH and the renderer's wgpu backend.
use super::*;
#[path = "optical_sms.rs"]
mod optical_sms;
use std::collections::HashMap;
use wgpu::{self as w, util::DeviceExt};
type Row = [f32; 4];
fn row(p: V, a: f32) -> Row {
    [p.x as f32, p.y as f32, p.z as f32, a]
}
fn flatten(n: &Node, nodes: &mut Vec<Row>) -> usize {
    let i = nodes.len() / 2;
    nodes.extend([row(n.lo, 0.), row(n.hi, 0.)]);
    let (a, b) = if let Some(children) = &n.children {
        (
            flatten(&children[0], nodes) as f32,
            -(flatten(&children[1], nodes) as f32),
        )
    } else {
        (n.range.start as f32, n.range.len() as f32)
    };
    nodes[2 * i][3] = a;
    nodes[2 * i + 1][3] = b;
    i
}
fn tex(path: &Value, map: &mut HashMap<String, Row>, pixels: &mut Vec<u32>) -> Result<Row> {
    let Some(path) = path.as_str() else {
        return Ok([0.; 4]);
    };
    if let Some(x) = map.get(path) {
        return Ok(*x);
    }
    let im = image::open(path)?.to_rgba8();
    let off = pixels.len();
    let v = [
        (off >> 16) as f32,
        (off & 65535) as f32,
        im.width() as f32,
        im.height() as f32,
    ];
    pixels.extend(im.pixels().map(|p| u32::from_le_bytes(p.0)));
    map.insert(path.to_string(), v);
    Ok(v)
}
pub(crate) fn render(a: &Args, d: &Value) -> Result<()> {
    if !matches!(a.variant.as_str(), "beauty" | "sms-base" | "sms") {
        return Err("Optical mesh studies use beauty, sms-base or sms".into());
    }
    let hybrid = a.variant != "beauty";
    if hybrid && !d["sms"]["casters"].is_array() {
        return Err("Missing optical SMS configuration".into());
    }
    let start = Instant::now();
    let c = Camera::new(&d["camera"]);
    let width = a.width;
    let height = (width as f64 * num(&d["camera"]["height"], 1.) / num(&d["camera"]["width"], 1.))
        .round() as usize;
    let mut params = vec![
        row(c.eye, width as f32),
        row(c.f, height as f32),
        row(c.r, num(&d["max_depth"], 16.) as f32),
        row(c.u, a.seed as f32),
        [0.; 4],
        [0.; 4],
        [0.; 4],
        [0.; 4],
    ];
    let mut sky = vec![[0.; 4]];
    if let Some(p) = d["sky"]["file"].as_str() {
        let im = image::open(p)?.to_rgb32f();
        let im = image::imageops::resize(&im, 2048, 1024, image::imageops::FilterType::Triangle);
        sky = im.pixels().map(|p| [p[0], p[1], p[2], 0.]).collect();
        params[5] = [
            im.width() as f32,
            im.height() as f32,
            num(&d["sky"]["scale"], 1.) as f32,
            0.,
        ];
        params[6] = row(
            -vec3(&d["sun"]["direction"]).normalize(),
            num(&d["sun"]["scale"], 1.) as f32,
        );
    } else {
        params[4] = row(vec3(&d["background"]), 0.)
    }
    if let Some(lights) = d["lights"].as_array() {
        params[4][3] = lights.len() as f32;
        for l in lights {
            for k in ["p", "u", "v", "le"] {
                params.push(row(vec3(&l[k]), 0.))
            }
        }
    }
    params[5][3] = num(&d["indirect_emitter_limit"], 0.) as f32;
    let bytes = fs::read(d["geometry"].as_str().ok_or("geometry")?)?;
    let mut chunks = bytes.chunks_exact(96);
    let mut faces = Vec::with_capacity(chunks.len());
    let mut mats = vec![];
    let mut pixels = vec![0u32];
    let mut textures = HashMap::new();
    for (id, o) in d["objects"].as_array().ok_or("objects")?.iter().enumerate() {
        let kind = match o["type"].as_str() {
            Some("dielectric") => 1.,
            Some("thindielectric") => 2.,
            _ => 0.,
        };
        let rgb = vec3(&o["rgb"]);
        mats.push(row(rgb, kind));
        mats.push([
            num(&o["ior"], 1.5) as f32,
            num(&o["metallic"], 0.) as f32,
            num(&o["roughness"], 1.) as f32,
            if o["type"] == "principled" { 1. } else { 0. },
        ]);
        for k in ["texture", "normal"] {
            mats.push(tex(&o[k], &mut textures, &mut pixels)?)
        }
        if hybrid {
            let receiver = o["name"] == d["sms"]["receiver"];
            let caster = d["sms"]["casters"].as_array().unwrap().contains(&o["name"]);
            if receiver || caster {
                if o["normal"].is_string() {
                    return Err("SMS needs smooth surfaces".into());
                }
                mats.last_mut().unwrap()[3] = if receiver { -1. } else { -2. };
            }
        }
        for _ in 0..o["triangles"].as_u64().ok_or("triangles")? {
            let chunk = chunks.next().ok_or("short mesh")?;
            let v = |i: usize| {
                let f = |j: usize| {
                    let b = i * 32 + j * 4;
                    f32::from_le_bytes(chunk[b..b + 4].try_into().unwrap()) as f64
                };
                Vertex {
                    p: V::new(f(0), f(1), f(2)),
                    n: V::new(f(3), f(4), f(5)),
                    uv: U::new(f(6), f(7)),
                }
            };
            faces.push(Tri {
                a: v(0),
                b: v(1),
                c: v(2),
                id,
            });
        }
    }
    if chunks.len() != 0 || !chunks.remainder().is_empty() || faces.is_empty() {
        return Err("mesh counts".into());
    }
    drop(bytes);
    let count = faces.len();
    if a.variant == "sms" {
        return optical_sms::render(a, d, faces, width, height);
    }
    if count > 1 << 23 {
        return Err("Packed BVH links require exact float32 indices".into());
    }
    let mut nodes = vec![];
    flatten(&Node::build(&mut faces, 0), &mut nodes);
    let mut tris = Vec::with_capacity(count * 7);
    for t in faces {
        tris.extend([
            row(t.a.p, t.id as f32),
            row(t.b.p - t.a.p, 0.),
            row(t.c.p - t.a.p, 0.),
            row(t.a.n, t.a.uv.x as f32),
            row(t.b.n, t.b.uv.x as f32),
            row(t.c.n, t.c.uv.x as f32),
            [t.a.uv.y as f32, t.b.uv.y as f32, t.c.uv.y as f32, 0.],
        ]);
    }
    let instance = w::Instance::new(&Default::default());
    let adapter = instance
        .enumerate_adapters(w::Backends::VULKAN)
        .into_iter()
        .max_by_key(|a| a.get_info().device_type == w::DeviceType::DiscreteGpu)
        .ok_or("No Vulkan adapter")?;
    let gpu = adapter.get_info().name;
    let limits = adapter.limits();
    let largest = [
        tris.len() * 16,
        nodes.len() * 16,
        pixels.len() * 4,
        sky.len() * 16,
        width * height * 16,
        params.len() * 16,
        mats.len() * 16,
    ]
    .into_iter()
    .max()
    .unwrap();
    if largest > limits.max_storage_buffer_binding_size as usize
        || largest as u64 > limits.max_buffer_size
    {
        return Err(format!("Optical scene needs a {largest} byte storage buffer on {gpu}").into());
    }
    println!("{gpu} {count} triangles {width}x{height}");
    let (device, queue) = pollster::block_on(adapter.request_device(&w::DeviceDescriptor {
        required_limits: adapter.limits(),
        ..Default::default()
    }))?;
    let source = fs::read_to_string("examples/figures/optical.wgsl")?;
    let module = device.create_shader_module(w::ShaderModuleDescriptor {
        label: None,
        source: w::ShaderSource::Wgsl(source.into()),
    });
    let pipeline = device.create_compute_pipeline(&w::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    use w::BufferUsages as B;
    let init = |contents: &[u8]| {
        device.create_buffer_init(&w::util::BufferInitDescriptor {
            label: None,
            contents,
            usage: B::STORAGE | B::COPY_DST,
        })
    };
    let size = (width * height * 16) as u64;
    let alloc = |usage| {
        device.create_buffer(&w::BufferDescriptor {
            size,
            usage,
            label: None,
            mapped_at_creation: false,
        })
    };
    let buffers = [
        init(bytemuck::cast_slice(&params)),
        init(bytemuck::cast_slice(&tris)),
        init(bytemuck::cast_slice(&nodes)),
        init(bytemuck::cast_slice(&mats)),
        init(bytemuck::cast_slice(&pixels)),
        init(bytemuck::cast_slice(&sky)),
        alloc(B::STORAGE | B::COPY_SRC),
    ];
    let bind = device.create_bind_group(&w::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &buffers
            .iter()
            .enumerate()
            .map(|(i, b)| w::BindGroupEntry {
                binding: i as u32,
                resource: b.as_entire_binding(),
            })
            .collect::<Vec<_>>(),
    });
    let read = alloc(B::COPY_DST | B::MAP_READ);
    for begin in (0..a.spp).step_by(2) {
        let end = (begin + 2).min(a.spp);
        params[7] = [begin as f32, end as f32, a.spp as f32, 0.];
        queue.write_buffer(&buffers[0], 0, bytemuck::cast_slice(&params));
        let mut cmd = device.create_command_encoder(&Default::default());
        {
            let mut pass = cmd.begin_compute_pass(&Default::default());
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups((width as u32).div_ceil(8), (height as u32).div_ceil(8), 1);
        }
        if end == a.spp {
            cmd.copy_buffer_to_buffer(&buffers[6], 0, &read, 0, size);
        }
        queue.submit([cmd.finish()]);
        if end % 8 == 0 || end == a.spp {
            device.poll(w::PollType::wait_indefinitely())?;
        }
        if end % 64 == 0 {
            println!("{end} spp {:?}", start.elapsed());
        }
    }
    let (tx, rx) = std::sync::mpsc::channel();
    read.slice(..).map_async(w::MapMode::Read, move |v| {
        let _ = tx.send(v);
    });
    device.poll(w::PollType::wait_indefinitely())?;
    rx.recv()??;
    let mapped = read.slice(..).get_mapped_range();
    let result: Vec<_> = bytemuck::cast_slice::<u8, Row>(&mapped)
        .iter()
        .map(|p| V::new(p[0] as f64, p[1] as f64, p[2] as f64) / a.spp as f64)
        .collect();
    let path = a.out.join(if hybrid {
        format!("{}-base", a.scene)
    } else {
        a.scene.clone()
    });
    save(&path, width, height, &result)?;
    let meta = json!({"scene":a.scene,"width":width,"height":height,"samples":a.spp,"max_depth":d["max_depth"],"gpu":gpu,"triangles":count,"seed":a.seed,"seconds":start.elapsed().as_secs_f64()});
    fs::write(
        path.with_extension("json"),
        serde_json::to_string_pretty(&meta)?,
    )?;
    println!("{meta}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packed_mesh_tree_preserves_leaf_ranges() {
        let leaf = |range| Node {
            lo: V::ZERO,
            hi: V::ONE,
            children: None,
            range,
        };
        let mut root = leaf(0..10);
        root.children = Some(Box::new([leaf(0..5), leaf(5..10)]));
        let mut nodes = vec![];
        flatten(&root, &mut nodes);
        assert_eq!(
            nodes.iter().map(|row| row[3]).collect::<Vec<_>>(),
            [1., -2., 0., 5., 5., 5.]
        );
    }
    #[test]
    fn imported_camera_and_lights() {
        for raw in [
            include_str!("../../scenes/studies/glasslab.json"),
            include_str!("../../scenes/studies/bicycle.json"),
        ] {
            let d: Value = serde_json::from_str(raw).unwrap();
            let c = Camera::new(&d["camera"]);
            assert!(c.f.dot(c.r).abs() < 1e-5 && c.f.dot(c.u).abs() < 1e-5);
            assert!(c.r.cross(c.u).dot(c.f) < 0.);
            if let Some(ls) = d["lights"].as_array() {
                assert_eq!(ls.len(), 3);
                for l in ls {
                    let plane = Plane::load(l);
                    assert!(plane.n().dot(-plane.p) > 0. && plane.area() > 0.);
                }
            } else {
                assert!(d["sky"]["file"].is_string() && vec3(&d["sun"]["direction"]).length() > 0.);
            }
        }
    }
}
