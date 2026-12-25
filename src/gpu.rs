use crate::{
    packed::Packed,
    parser::Scene,
    renderer::{Image, Result},
};
use std::time::Instant;
use wgpu::{self as w, util::DeviceExt};

fn adapters() -> Vec<w::Adapter> {
    let instance = w::Instance::new(&w::InstanceDescriptor::default());
    let mut list = instance.enumerate_adapters(w::Backends::all());
    list.sort_by_key(|a| {
        let i = a.get_info();
        (
            i.device_type != w::DeviceType::DiscreteGpu,
            i.backend != w::Backend::Vulkan,
            i.device,
        )
    });
    list
}
pub fn selected_info(index: usize) -> Result<w::AdapterInfo> {
    adapters()
        .get(index)
        .map(w::Adapter::get_info)
        .ok_or_else(|| "No matching wgpu adapter".into())
}
pub fn info(selected: Option<usize>, verbose: bool) {
    for (index, a) in adapters().iter().enumerate() {
        if selected.is_some_and(|s| s != index) {
            continue;
        }
        let i = a.get_info();
        let l = a.limits();
        println!(
            "wgpu {index} | {} | {:?} {:?} | {:04x}:{:04x} {} {}",
            i.name, i.device_type, i.backend, i.vendor, i.device, i.driver, i.driver_info
        );
        if verbose {
            println!(
                "storage={} buffer={} group={}x{} max_invocations={} timestamps={} f64={} rgba32float={:?} memory_budget=unknown",
                l.max_storage_buffer_binding_size,
                l.max_buffer_size,
                l.max_compute_workgroup_size_x,
                l.max_compute_workgroup_size_y,
                l.max_compute_invocations_per_workgroup,
                a.features().contains(w::Features::TIMESTAMP_QUERY),
                a.features().contains(w::Features::SHADER_F64),
                a.get_texture_format_features(w::TextureFormat::Rgba32Float)
                    .allowed_usages
            );
        }
    }
}
pub fn run(scene: &Scene) -> Result<Image> {
    render(scene, None)
}
pub fn render(scene: &Scene, mut preview: crate::renderer::Preview<'_>) -> Result<Image> {
    let start = Instant::now();
    let s = &scene.settings;
    let mut data = Packed::new(scene)?;
    let adapter = adapters()
        .into_iter()
        .nth(s.gpu)
        .ok_or("No matching wgpu adapter")?;
    let limits = adapter.limits();
    let (x, y) = s
        .workgroup_size
        .split_once('x')
        .ok_or("Use workgroup widthxheight")?;
    let (x, y) = (x.parse::<u32>()?, y.parse::<u32>()?);
    if x == 0
        || y == 0
        || x > limits.max_compute_workgroup_size_x
        || y > limits.max_compute_workgroup_size_y
        || x.saturating_mul(y) > limits.max_compute_invocations_per_workgroup
    {
        return Err("Unsupported workgroup dimensions".into());
    }
    let bytes = data.size();
    let sizes = data.slices().map(|b| b.len() as u64);
    if sizes
        .into_iter()
        .chain([bytes])
        .any(|n| n > limits.max_buffer_size || n > limits.max_storage_buffer_binding_size as u64)
        || limits.max_storage_buffers_per_shader_stage < 7
    {
        return Err("Scene exceeds storage buffer limits".into());
    }
    println!(
        "wgpu {:?} | params,geometry,BVH,materials,textures,lights bytes {sizes:?} | HDR {bytes} readback {bytes}",
        adapter.get_info()
    );
    let timestamps = adapter.features().contains(w::Features::TIMESTAMP_QUERY);
    let features = if timestamps {
        w::Features::TIMESTAMP_QUERY
    } else {
        w::Features::empty()
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&w::DeviceDescriptor {
        label: None,
        required_features: features,
        required_limits: limits.clone(),
        memory_hints: w::MemoryHints::MemoryUsage,
        ..Default::default()
    }))?;
    let init = start.elapsed();
    device.push_error_scope(w::ErrorFilter::Validation);
    let wgsl = concat!(
        include_str!("trace.wgsl"),
        "\n",
        include_str!(concat!(env!("OUT_DIR"), "/brdf.wgsl"))
    )
    .replace("WG_X", &x.to_string())
    .replace("WG_Y", &y.to_string());
    let module = device.create_shader_module(w::ShaderModuleDescriptor {
        label: Some("trace.wgsl"),
        source: w::ShaderSource::Wgsl(wgsl.into()),
    });
    let pipeline = device.create_compute_pipeline(&w::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    if let Some(err) = pollster::block_on(device.pop_error_scope()) {
        return Err(err.into());
    }
    let compilation = start.elapsed() - init;
    let make = |size, usage| {
        device.create_buffer(&w::BufferDescriptor {
            label: None,
            size,
            usage,
            mapped_at_creation: false,
        })
    };
    use w::BufferUsages as U;
    device.push_error_scope(w::ErrorFilter::OutOfMemory);
    let mut buffers: Vec<_> = data
        .slices()
        .iter()
        .map(|bytes| {
            device.create_buffer_init(&w::util::BufferInitDescriptor {
                label: None,
                contents: bytes,
                usage: U::STORAGE | U::COPY_DST,
            })
        })
        .collect();
    buffers.push(make(bytes, U::STORAGE | U::COPY_SRC));
    let read = make(bytes, U::MAP_READ | U::COPY_DST);
    if let Some(err) = pollster::block_on(device.pop_error_scope()) {
        return Err(err.into());
    }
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
    let timer = timestamps.then(|| {
        device.create_query_set(&w::QuerySetDescriptor {
            label: None,
            ty: w::QueryType::Timestamp,
            count: 2,
        })
    });
    let resolve = make(256, U::QUERY_RESOLVE | U::COPY_SRC);
    let ticks = make(16, U::MAP_READ | U::COPY_DST);
    let map = |b: &w::Buffer| -> Result<()> {
        let (tx, rx) = std::sync::mpsc::channel();
        b.slice(..).map_async(w::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        device.poll(w::PollType::wait_indefinitely())?;
        rx.recv()??;
        Ok(())
    };
    let [width, height, _, samples] = data.params.dims;
    let mut gpu_ms = 0.;
    let mut first = 0.;
    queue.submit([]);
    device.poll(w::PollType::wait_indefinitely())?;
    let upload = start.elapsed() - init - compilation;
    let exec = Instant::now();
    for begin in (0..samples).step_by(s.batch_size) {
        if crate::renderer::cancelled() {
            return Err("Render cancelled".into());
        }
        let end = samples.min(begin.saturating_add(s.batch_size.min(u32::MAX as usize) as u32));
        let last = end == samples
            || scene
                .preview
                .time_budget
                .is_some_and(|t| exec.elapsed().as_secs_f64() >= t);
        data.params.batch[0] = begin;
        data.params.batch[1] = end;
        queue.write_buffer(&buffers[0], 0, bytemuck::bytes_of(&data.params));
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&w::ComputePassDescriptor {
                label: None,
                timestamp_writes: timer.as_ref().map(|q| w::ComputePassTimestampWrites {
                    query_set: q,
                    beginning_of_pass_write_index: Some(0),
                    end_of_pass_write_index: Some(1),
                }),
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups(width.div_ceil(x), height.div_ceil(y), 1);
        }
        if let Some(q) = &timer {
            encoder.resolve_query_set(q, 0..2, &resolve, 0);
            encoder.copy_buffer_to_buffer(&resolve, 0, &ticks, 0, 16);
        }
        if last || preview.is_some() {
            encoder.copy_buffer_to_buffer(&buffers[6], 0, &read, 0, bytes);
        }
        queue.submit([encoder.finish()]);
        if timestamps {
            map(&ticks)?;
            {
                let view = ticks.slice(..).get_mapped_range();
                let t: &[u64] = bytemuck::cast_slice(&view);
                gpu_ms +=
                    t[1].saturating_sub(t[0]) as f64 * queue.get_timestamp_period() as f64 / 1e6;
            }
            ticks.unmap();
        } else {
            device.poll(w::PollType::wait_indefinitely())?;
        }
        if begin == 0 {
            first = start.elapsed().as_secs_f64();
        }
        if !last && let Some(callback) = preview.as_mut() {
            map(&read)?;
            let mut image = data.image(&read.slice(..).get_mapped_range())?;
            read.unmap();
            image.samples = end as usize;
            callback(&image)?;
        }
        if last {
            data.params.dims[3] = end;
            break;
        }
        if s.progress {
            eprintln!("GPU {end}/{samples} spp");
        }
    }
    let wall = exec.elapsed();
    let transfer = Instant::now();
    map(&read)?;
    let mut img = data.image(&read.slice(..).get_mapped_range())?;
    read.unmap();
    img.first_preview = first;
    img.device_times = Some(
        serde_json::json!({"init_pack_s":init.as_secs_f64(),"compile_s":compilation.as_secs_f64(),"upload_setup_s":upload.as_secs_f64(),"synchronized_s":wall.as_secs_f64(),"gpu_ms":timestamps.then_some(gpu_ms),"readback_decode_s":transfer.elapsed().as_secs_f64(),"input_bytes":sizes,"hdr_bytes":bytes,"staging_bytes":bytes}),
    );
    println!(
        "init+pack {init:?} compile {compilation:?} synchronized batches {wall:?} GPU timestamp ms {:?} total {:?}",
        timestamps.then_some(gpu_ms),
        start.elapsed()
    );
    Ok(img)
}
