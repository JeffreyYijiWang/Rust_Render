//! Device and queue come from Pixels. The UI only receives a buffer handle.
use super::*;
use crate::packed::Packed;
use wgpu::{self as w, BufferUsages as U, util::DeviceExt};

#[derive(Clone)]
pub struct Context(pub w::Device, pub w::Queue, pub w::AdapterInfo);
#[derive(Clone)]
pub struct Resident {
    pub hdr: w::Buffer,
    pub width: u32,
    pub height: u32,
    pub samples: u32,
}
pub struct Tracer {
    cached_materials: Vec<[[f32; 4]; 4]>,
    ctx: Context,
    pipeline: w::ComputePipeline,
    inputs: Vec<w::Buffer>,
    params: crate::packed::Params,
    group: (u32, u32),
}
fn pipeline(device: &w::Device, source: String) -> Result<w::ComputePipeline> {
    device.push_error_scope(w::ErrorFilter::Validation);
    let shader = device.create_shader_module(w::ShaderModuleDescriptor {
        label: None,
        source: w::ShaderSource::Wgsl(source.into()),
    });
    let pipeline = device.create_compute_pipeline(&w::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &shader,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    if let Some(e) = pollster::block_on(device.pop_error_scope()) {
        return Err(e.into());
    }
    Ok(pipeline)
}
fn bind(device: &w::Device, pipeline: &w::ComputePipeline, items: &[&w::Buffer]) -> w::BindGroup {
    device.create_bind_group(&w::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &items
            .iter()
            .enumerate()
            .map(|(i, b)| w::BindGroupEntry {
                binding: i as u32,
                resource: b.as_entire_binding(),
            })
            .collect::<Vec<_>>(),
    })
}
fn storage(device: &w::Device, size: u64) -> w::Buffer {
    device.create_buffer(&w::BufferDescriptor {
        label: None,
        size,
        usage: U::STORAGE | U::COPY_SRC,
        mapped_at_creation: false,
    })
}
impl Tracer {
    pub fn new(ctx: Context, scene: &Scene) -> Result<Self> {
        let data = Packed::new(scene)?;
        let d = &ctx.0;
        let l = d.limits();
        if l.max_storage_buffers_per_shader_stage < 7
            || data
                .slices()
                .iter()
                .any(|a| a.len() > l.max_storage_buffer_binding_size as usize)
        {
            return Err("Scene exceeds adapter storage limits".into());
        }
        let (x, y) = scene
            .settings
            .workgroup_size
            .split_once('x')
            .ok_or("Expected workgroup widthxheight")?;
        let group = (x.parse::<u32>()?, y.parse::<u32>()?);
        if group.0 == 0
            || group.1 == 0
            || group.0.saturating_mul(group.1) > l.max_compute_invocations_per_workgroup
        {
            return Err("Invalid workgroup".into());
        }
        let pipeline = pipeline(
            d,
            concat!(
                include_str!("../trace.wgsl"),
                "\n",
                include_str!(concat!(env!("OUT_DIR"), "/brdf.wgsl"))
            )
            .replace("WG_X", x)
            .replace("WG_Y", y),
        )?;
        let inputs = data
            .slices()
            .into_iter()
            .map(|contents| {
                d.create_buffer_init(&w::util::BufferInitDescriptor {
                    label: None,
                    contents,
                    usage: U::STORAGE | U::COPY_DST,
                })
            })
            .collect();
        Ok(Self {
            cached_materials: data.mats,
            ctx,
            pipeline,
            inputs,
            params: data.params,
            group,
        })
    }
    pub fn refresh(&mut self, scene: &Scene) -> Result<bool> {
        let data = Packed::new(scene)?;
        if self.cached_materials.len() != data.mats.len() || self.params.extra != data.params.extra
        {
            return Ok(false);
        }
        for (i, (old, next)) in self.cached_materials.iter_mut().zip(data.mats).enumerate() {
            if *old != next {
                self.ctx.1.write_buffer(
                    &self.inputs[3],
                    (i * 64) as u64,
                    bytemuck::bytes_of(&next),
                );
                *old = next;
            }
        }
        Ok(true)
    }
    pub fn trace(&self, scene: &Scene, mut ready: impl FnMut(Resident, f64)) -> Result<()> {
        let Context(d, q, _) = &self.ctx;
        let mut p = Packed::parameters(scene);
        p.options[2..].copy_from_slice(&self.params.options[2..]);
        p.extra[0] = self.params.extra[0];
        p.extra[1] = self.params.extra[1];
        p.extra[3] = self.params.extra[3];
        let [width, height, _, target] = p.dims;
        let size = width as u64 * height as u64 * 16;
        if size > d.limits().max_storage_buffer_binding_size as u64 {
            return Err("Preview HDR buffer exceeds adapter limit".into());
        }
        let hdr = storage(d, size);
        let mut items: Vec<_> = self.inputs.iter().collect();
        items.push(&hdr);
        let b = bind(d, &self.pipeline, &items);
        let start = Instant::now();
        let mut batch = 1u32;
        let mut begin = 0;
        while begin < target && !crate::renderer::cancelled() {
            let end = target.min(begin.saturating_add(batch));
            p.batch[0] = begin;
            p.batch[1] = end;
            let then = Instant::now();
            q.write_buffer(&self.inputs[0], 0, bytemuck::bytes_of(&p));
            let mut enc = d.create_command_encoder(&Default::default());
            {
                let mut pass = enc.begin_compute_pass(&Default::default());
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &b, &[]);
                pass.dispatch_workgroups(
                    width.div_ceil(self.group.0),
                    height.div_ceil(self.group.1),
                    1,
                );
            }
            q.submit([enc.finish()]);
            d.poll(w::PollType::wait_indefinitely())?;
            let ms = then.elapsed().as_secs_f64() * 1000.;
            ready(
                Resident {
                    hdr: hdr.clone(),
                    width,
                    height,
                    samples: end,
                },
                ms,
            );
            let limit = scene.settings.batch_size.clamp(1, 64) as u32;
            batch = if ms > 50. {
                (batch / 2).max(1)
            } else if ms < 12. {
                (batch * 2).min(limit)
            } else {
                batch
            };
            begin = end;
            if scene
                .preview
                .time_budget
                .is_some_and(|t| start.elapsed().as_secs_f64() >= t)
            {
                break;
            }
        }
        Ok(())
    }
}
impl Resident {
    pub fn download(&self, ctx: &Context) -> Result<Image> {
        let Context(d, q, _) = ctx;
        let size = self.hdr.size();
        let buffer = d.create_buffer(&w::BufferDescriptor {
            label: None,
            size,
            usage: U::COPY_DST | U::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = d.create_command_encoder(&Default::default());
        enc.copy_buffer_to_buffer(&self.hdr, 0, &buffer, 0, size);
        q.submit([enc.finish()]);
        let (tx, rx) = bounded(1);
        buffer.slice(..).map_async(w::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        d.poll(w::PollType::wait_indefinitely())?;
        rx.recv()??;
        let mut img = Image::new(self.width as usize, self.height as usize)?;
        let view = buffer.slice(..).get_mapped_range();
        for (dst, c) in img
            .pixels
            .iter_mut()
            .zip(bytemuck::cast_slice::<u8, [f32; 4]>(&view))
        {
            *dst = glam::DVec3::new(c[0] as f64, c[1] as f64, c[2] as f64);
            img.samples = c[3] as usize;
        }
        Ok(img)
    }
}

pub struct Resolve {
    pipeline: w::ComputePipeline,
    params: w::Buffer,
    rgba: w::Buffer,
}
impl Resolve {
    pub fn new(d: &w::Device) -> Result<Self> {
        Ok(Self {
            pipeline: pipeline(d, include_str!("resolve.wgsl").into())?,
            params: d.create_buffer(&w::BufferDescriptor {
                label: None,
                size: 32,
                usage: U::STORAGE | U::COPY_DST,
                mapped_at_creation: false,
            }),
            rgba: storage(d, 256),
        })
    }
    pub fn draw(&mut self, p: &pixels::Pixels<'_>, r: &Resident, display: Display) -> Result<()> {
        let pitch = (r.width * 4).next_multiple_of(256);
        let size = pitch as u64 * r.height as u64;
        if self.rgba.size() < size {
            self.rgba = storage(p.device(), size)
        }
        let values = [
            r.width,
            r.height,
            pitch / 4,
            display.tone,
            display.gamma,
            (display.stops as f32).to_bits(),
            display.invalid as u32,
            0,
        ];
        p.queue()
            .write_buffer(&self.params, 0, bytemuck::cast_slice(&values));
        let b = bind(
            p.device(),
            &self.pipeline,
            &[&self.params, &r.hdr, &self.rgba],
        );
        p.render_with(|enc, target, ctx| {
            {
                let mut pass = enc.begin_compute_pass(&Default::default());
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &b, &[]);
                pass.dispatch_workgroups(r.width.div_ceil(8), r.height.div_ceil(8), 1);
            }
            enc.copy_buffer_to_texture(
                w::TexelCopyBufferInfo {
                    buffer: &self.rgba,
                    layout: w::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(pitch),
                        rows_per_image: None,
                    },
                },
                ctx.texture.as_image_copy(),
                ctx.texture_extent,
            );
            ctx.scaling_renderer.render(enc, target);
            Ok(())
        })?;
        Ok(())
    }
}
