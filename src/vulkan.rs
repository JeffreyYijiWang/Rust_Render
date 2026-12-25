//! Headless Vulkan 1.2. One submission at a time. All handles belong to one Context.
use crate::{
    packed::Packed,
    parser::Scene,
    renderer::{Image, Result},
    settings::RtMode,
};
use ash::{Device, Entry, Instance, khr, vk};
use std::{ffi::CStr, time::Instant};
type U = vk::BufferUsageFlags;
type G = vk::ShaderStageFlags;
type A = vk::AccelerationStructureTypeKHR;
struct Root {
    _entry: Entry,
    instance: Instance,
}
impl Drop for Root {
    fn drop(&mut self) {
        // SAFETY: Context destroys its device before the parent instance drops.
        unsafe {
            self.instance.destroy_instance(None);
        }
    }
}
impl Root {
    fn open() -> Result<Self> {
        // SAFETY: loader remains owned by Root, and all create-info pointers live through the call.
        unsafe {
            let entry = Entry::load()?;
            let app = vk::ApplicationInfo::default()
                .api_version(vk::API_VERSION_1_2)
                .application_name(c"Render");
            let validation = c"VK_LAYER_KHRONOS_validation";
            let layers = [validation.as_ptr()];
            let mut create = vk::InstanceCreateInfo::default().application_info(&app);
            if cfg!(debug_assertions)
                && entry
                    .enumerate_instance_layer_properties()?
                    .iter()
                    .any(|x| CStr::from_ptr(x.layer_name.as_ptr()) == validation)
            {
                create = create.enabled_layer_names(&layers);
            }
            let instance = entry.create_instance(&create, None)?;
            Ok(Self {
                _entry: entry,
                instance,
            })
        }
    }
    fn adapters(&self) -> Result<Vec<Adapter>> {
        // SAFETY: each physical device is from this live instance. Vulkan returns NUL-terminated strings.
        unsafe {
            let i = &self.instance;
            let mut devices = Vec::new();
            for p in i.enumerate_physical_devices()? {
                let limits = i.get_physical_device_properties(p);
                let extensions = i.enumerate_device_extension_properties(p)?;
                let has = |name: &CStr| {
                    extensions
                        .iter()
                        .any(|ext| CStr::from_ptr(ext.extension_name.as_ptr()) == name)
                };
                let mut accel = vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default();
                let mut query = vk::PhysicalDeviceRayQueryFeaturesKHR::default();
                let mut pipeline = vk::PhysicalDeviceRayTracingPipelineFeaturesKHR::default();
                let mut address = vk::PhysicalDeviceBufferDeviceAddressFeatures::default();
                let mut features = vk::PhysicalDeviceFeatures2::default()
                    .push_next(&mut accel)
                    .push_next(&mut query)
                    .push_next(&mut pipeline)
                    .push_next(&mut address);
                i.get_physical_device_features2(p, &mut features);
                let fp64 = features.features.shader_float64 != 0;
                let queues = i.get_physical_device_queue_family_properties(p);
                let family = queues
                    .iter()
                    .position(|q| q.queue_flags.contains(vk::QueueFlags::COMPUTE))
                    .map(|j| j as u32);
                let base = limits.api_version >= vk::API_VERSION_1_2
                    && family.is_some()
                    && address.buffer_device_address != 0
                    && accel.acceleration_structure != 0
                    && has(khr::acceleration_structure::NAME)
                    && has(khr::deferred_host_operations::NAME);
                let rt = base
                    && pipeline.ray_tracing_pipeline != 0
                    && has(khr::ray_tracing_pipeline::NAME);
                let rq = base && query.ray_query != 0 && has(khr::ray_query::NAME);
                let mem = i.get_physical_device_memory_properties(p);
                let budget = if has(ash::ext::memory_budget::NAME) {
                    let mut ext = vk::PhysicalDeviceMemoryBudgetPropertiesEXT::default();
                    let mut props =
                        vk::PhysicalDeviceMemoryProperties2::default().push_next(&mut ext);
                    i.get_physical_device_memory_properties2(p, &mut props);
                    (0..mem.memory_heap_count as usize)
                        .map(|j| {
                            format!(
                                "heap {j} budget {} used {}",
                                ext.heap_budget[j], ext.heap_usage[j]
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                } else {
                    "budget unknown".into()
                };
                let heaps = mem.memory_heaps[..mem.memory_heap_count as usize]
                    .iter()
                    .map(|h| (h.size, h.flags))
                    .collect::<Vec<_>>();
                let name = CStr::from_ptr(limits.device_name.as_ptr()).to_string_lossy();
                let description = format!(
                    "{} {:?} {:04x}:{:04x} API {}.{}.{} driver {} compute {:?} f64 {} AS {} BDA {} query {} pipeline {} storage limit {} bytes heaps {:?} {budget}",
                    name,
                    limits.device_type,
                    limits.vendor_id,
                    limits.device_id,
                    vk::api_version_major(limits.api_version),
                    vk::api_version_minor(limits.api_version),
                    vk::api_version_patch(limits.api_version),
                    limits.driver_version,
                    family,
                    fp64,
                    base,
                    address.buffer_device_address != 0,
                    rq,
                    rt,
                    limits.limits.max_storage_buffer_range,
                    heaps
                );
                devices.push(Adapter {
                    p,
                    limits,
                    mem,
                    description,
                    family,
                    rt,
                    rq,
                });
            }
            devices.sort_by_key(|a| {
                (
                    a.limits.device_type != vk::PhysicalDeviceType::DISCRETE_GPU,
                    a.limits.device_id,
                )
            });
            Ok(devices)
        }
    }
}
struct Adapter {
    p: vk::PhysicalDevice,
    limits: vk::PhysicalDeviceProperties,
    mem: vk::PhysicalDeviceMemoryProperties,
    description: String,
    family: Option<u32>,
    rt: bool,
    rq: bool,
}
pub fn info(selected: Option<usize>) -> Result<()> {
    let root = Root::open()?;
    for (i, a) in root.adapters()?.iter().enumerate() {
        if selected.is_none_or(|j| j == i) {
            println!("Vulkan {i} | {}", a.description);
        }
    }
    Ok(())
}
#[derive(Clone, Copy)]
struct Buffer {
    raw: vk::Buffer,
    mem: vk::DeviceMemory,
    address: u64,
    size: u64,
}
struct Context {
    _root: Root,
    adapter: Adapter,
    d: Device,
    acc: khr::acceleration_structure::Device,
    rt: khr::ray_tracing_pipeline::Device,
    queue: vk::Queue,
    pool: vk::CommandPool,
    cmd: vk::CommandBuffer,
    buffers: Vec<Buffer>,
    structures: Vec<vk::AccelerationStructureKHR>,
    shaders: Vec<vk::ShaderModule>,
    layout: vk::DescriptorSetLayout,
    descriptors: vk::DescriptorPool,
    pl: vk::PipelineLayout,
    pipe: vk::Pipeline,
    scratch: u64,
    handle: u32,
    align: u32,
    base: u32,
}
impl Drop for Context {
    fn drop(&mut self) {
        // SAFETY: one owner, no concurrent submission. Wait before freeing dependencies in reverse order.
        unsafe {
            let d = &self.d;
            let _ = d.device_wait_idle();
            d.destroy_command_pool(self.pool, None);
            d.destroy_pipeline(self.pipe, None);
            d.destroy_pipeline_layout(self.pl, None);
            d.destroy_descriptor_pool(self.descriptors, None);
            d.destroy_descriptor_set_layout(self.layout, None);
            for m in self.shaders.drain(..) {
                d.destroy_shader_module(m, None);
            }
            for a in self.structures.drain(..).rev() {
                self.acc.destroy_acceleration_structure(a, None);
            }
            for b in self.buffers.drain(..) {
                d.destroy_buffer(b.raw, None);
                d.free_memory(b.mem, None);
            }
            d.destroy_device(None);
        }
    }
}
impl Context {
    fn new(id: usize, pipeline: bool) -> Result<Self> {
        let root = Root::open()?;
        let a = root
            .adapters()?
            .into_iter()
            .nth(id)
            .ok_or("Vulkan adapter index unavailable")?;
        if !(if pipeline { a.rt } else { a.rq }) {
            return Err(format!("Requested Vulkan mode unavailable: {}", a.description).into());
        }
        println!("{}", a.description);
        let i = &root.instance;
        let family = a.family.ok_or("No compute queue")?;
        let priorities = [1.];
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(family)
            .queue_priorities(&priorities)];
        let names = [
            khr::acceleration_structure::NAME.as_ptr(),
            khr::deferred_host_operations::NAME.as_ptr(),
            if pipeline {
                khr::ray_tracing_pipeline::NAME
            } else {
                khr::ray_query::NAME
            }
            .as_ptr(),
        ];
        let mut address =
            vk::PhysicalDeviceBufferDeviceAddressFeatures::default().buffer_device_address(true);
        let mut accel = vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default()
            .acceleration_structure(true);
        let mut query = vk::PhysicalDeviceRayQueryFeaturesKHR::default().ray_query(true);
        let mut pipes =
            vk::PhysicalDeviceRayTracingPipelineFeaturesKHR::default().ray_tracing_pipeline(true);
        let mut create = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queues)
            .enabled_extension_names(&names)
            .push_next(&mut address)
            .push_next(&mut accel);
        create = if pipeline {
            create.push_next(&mut pipes)
        } else {
            create.push_next(&mut query)
        };
        // SAFETY: features/extensions were queried on this adapter and the queue index is valid.
        unsafe {
            let mut ap = vk::PhysicalDeviceAccelerationStructurePropertiesKHR::default();
            let mut rp = vk::PhysicalDeviceRayTracingPipelinePropertiesKHR::default();
            let mut props = vk::PhysicalDeviceProperties2::default()
                .push_next(&mut ap)
                .push_next(&mut rp);
            i.get_physical_device_properties2(a.p, &mut props);
            let d = i.create_device(a.p, &create, None)?;
            let acc = khr::acceleration_structure::Device::new(i, &d);
            let rt = khr::ray_tracing_pipeline::Device::new(i, &d);
            let queue = d.get_device_queue(family, 0);
            let mut ctx = Self {
                _root: root,
                adapter: a,
                d,
                acc,
                rt,
                queue,
                pool: Default::default(),
                cmd: Default::default(),
                buffers: vec![],
                structures: vec![],
                shaders: vec![],
                layout: Default::default(),
                descriptors: Default::default(),
                pl: Default::default(),
                pipe: Default::default(),
                scratch: ap.min_acceleration_structure_scratch_offset_alignment as u64,
                handle: rp.shader_group_handle_size,
                align: rp.shader_group_handle_alignment,
                base: rp.shader_group_base_alignment,
            };
            ctx.pool = ctx.d.create_command_pool(
                &vk::CommandPoolCreateInfo::default()
                    .queue_family_index(family)
                    .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                None,
            )?;
            ctx.cmd = ctx.d.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(ctx.pool)
                    .command_buffer_count(1),
            )?[0];
            Ok(ctx)
        }
    }
    fn buffer(&mut self, size: u64, usage: U, host: bool) -> Result<Buffer> {
        // SAFETY: all buffers are tracked immediately. Memory type and size respect driver requirements.
        unsafe {
            let raw = self.d.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(size)
                    .usage(usage | U::SHADER_DEVICE_ADDRESS),
                None,
            )?;
            self.buffers.push(Buffer {
                raw,
                mem: Default::default(),
                address: 0,
                size,
            });
            let b = self.buffers.last_mut().unwrap();
            let req = self.d.get_buffer_memory_requirements(raw);
            let flags = if host {
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT
            } else {
                vk::MemoryPropertyFlags::DEVICE_LOCAL
            };
            let mem = &self.adapter.mem;
            let ty = (0..mem.memory_type_count)
                .find(|&j| {
                    req.memory_type_bits & (1 << j) != 0
                        && mem.memory_types[j as usize].property_flags.contains(flags)
                })
                .ok_or("No compatible Vulkan memory type")?;
            let mut extra = vk::MemoryAllocateFlagsInfo::default()
                .flags(vk::MemoryAllocateFlags::DEVICE_ADDRESS);
            b.mem = self.d.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(ty)
                    .push_next(&mut extra),
                None,
            )?;
            self.d.bind_buffer_memory(raw, b.mem, 0)?;
            b.address = self
                .d
                .get_buffer_device_address(&vk::BufferDeviceAddressInfo::default().buffer(raw));
            Ok(*b)
        }
    }
    fn write(&self, b: Buffer, offset: u64, data: &[u8]) -> Result<()> {
        if offset + data.len() as u64 > b.size {
            return Err("Buffer overrun".into());
        }
        // SAFETY: host-coherent allocation, mapped after prior queue work completed, checked byte range.
        unsafe {
            let ptr = self
                .d
                .map_memory(b.mem, 0, b.size, vk::MemoryMapFlags::empty())?;
            std::ptr::copy_nonoverlapping(
                data.as_ptr(),
                ptr.cast::<u8>().add(offset as usize),
                data.len(),
            );
            self.d.unmap_memory(b.mem);
        }
        Ok(())
    }
    fn upload(&mut self, data: &[u8], usage: U) -> Result<Buffer> {
        let b = self.buffer(data.len() as u64, usage, true)?;
        self.write(b, 0, data)?;
        Ok(b)
    }
    fn submit(&self, record: impl FnOnce(vk::CommandBuffer)) -> Result<()> {
        // SAFETY: exclusive queue use. Every submission finishes before command buffer reuse.
        unsafe {
            let d = &self.d;
            let cmd = self.cmd;
            d.reset_command_buffer(cmd, vk::CommandBufferResetFlags::empty())?;
            d.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default())?;
            let barrier = vk::MemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::MEMORY_WRITE)
                .dst_access_mask(vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE);
            d.cmd_pipeline_barrier(
                cmd,
                vk::PipelineStageFlags::ALL_COMMANDS,
                vk::PipelineStageFlags::ALL_COMMANDS,
                vk::DependencyFlags::empty(),
                &[barrier],
                &[],
                &[],
            );
            record(cmd);
            d.end_command_buffer(cmd)?;
            d.queue_submit(
                self.queue,
                &[vk::SubmitInfo::default().command_buffers(&[cmd])],
                vk::Fence::null(),
            )?;
            d.queue_wait_idle(self.queue)?;
        }
        Ok(())
    }
    fn build(
        &mut self,
        ty: A,
        geoms: &[vk::AccelerationStructureGeometryKHR<'_>],
        counts: &[u32],
    ) -> Result<vk::AccelerationStructureKHR> {
        let mut info = vk::AccelerationStructureBuildGeometryInfoKHR::default()
            .ty(ty)
            .flags(vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE)
            .mode(vk::BuildAccelerationStructureModeKHR::BUILD)
            .geometries(geoms);
        let mut sizes = vk::AccelerationStructureBuildSizesInfoKHR::default();
        // SAFETY: input addresses are live and each geometry has one build range and primitive count.
        unsafe {
            self.acc.get_acceleration_structure_build_sizes(
                vk::AccelerationStructureBuildTypeKHR::DEVICE,
                &info,
                counts,
                &mut sizes,
            );
            let storage = self.buffer(
                sizes.acceleration_structure_size,
                U::ACCELERATION_STRUCTURE_STORAGE_KHR,
                false,
            )?;
            let scratch = self.buffer(
                sizes.build_scratch_size + self.scratch,
                U::STORAGE_BUFFER,
                false,
            )?;
            let handle = self.acc.create_acceleration_structure(
                &vk::AccelerationStructureCreateInfoKHR::default()
                    .ty(ty)
                    .buffer(storage.raw)
                    .size(storage.size),
                None,
            )?;
            self.structures.push(handle);
            info =
                info.dst_acceleration_structure(handle)
                    .scratch_data(vk::DeviceOrHostAddressKHR {
                        device_address: scratch.address.next_multiple_of(self.scratch),
                    });
            let ranges: Vec<_> = counts
                .iter()
                .map(|&n| vk::AccelerationStructureBuildRangeInfoKHR::default().primitive_count(n))
                .collect();
            self.submit(|cmd| {
                self.acc
                    .cmd_build_acceleration_structures(cmd, &[info], &[&ranges])
            })?;
            Ok(handle)
        }
    }
    fn acceleration(&mut self, data: &mut Packed) -> Result<vk::AccelerationStructureKHR> {
        let mut boxes = Vec::<[f32; 6]>::new();
        let mut vertices = Vec::<[f32; 3]>::new();
        let mut shapes = Vec::new();
        for (i, p) in data.prim.iter().enumerate() {
            if p.meta[0] >= 2 {
                continue;
            }
            let b = data.bounds[i];
            let lo = b.min - 0.001;
            let hi = b.max + 0.001;
            boxes.push([
                lo.x as f32,
                lo.y as f32,
                lo.z as f32,
                hi.x as f32,
                hi.y as f32,
                hi.z as f32,
            ]);
            shapes.push(*p);
        }
        data.params.extra[0] = boxes.len() as u32;
        for p in &data.prim {
            if p.meta[0] != 2 {
                continue;
            }
            shapes.push(*p);
            for d in [[0.; 4], p.b, p.c] {
                vertices.push([p.a[0] + d[0], p.a[1] + d[1], p.a[2] + d[2]]);
            }
        }
        for id in &mut data.lights {
            if data.params.options[2] > 0 {
                *id = data.prim[..*id as usize]
                    .iter()
                    .filter(|p| p.meta[0] != 2)
                    .count() as u32;
            }
        }
        shapes.extend_from_slice(&data.prim[data.bounds.len()..]);
        data.prim = shapes;
        let input = U::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_KHR;
        let mut geoms = Vec::new();
        let mut counts = Vec::new();
        if !boxes.is_empty() {
            let buf = self.upload(bytemuck::cast_slice(&boxes), input)?;
            let aabbs = vk::AccelerationStructureGeometryAabbsDataKHR::default()
                .data(vk::DeviceOrHostAddressConstKHR {
                    device_address: buf.address,
                })
                .stride(24);
            geoms.push(
                vk::AccelerationStructureGeometryKHR::default()
                    .geometry_type(vk::GeometryTypeKHR::AABBS)
                    .geometry(vk::AccelerationStructureGeometryDataKHR { aabbs }),
            );
            counts.push(boxes.len() as u32);
        }
        if !vertices.is_empty() {
            let buf = self.upload(bytemuck::cast_slice(&vertices), input)?;
            let triangles = vk::AccelerationStructureGeometryTrianglesDataKHR::default()
                .vertex_data(vk::DeviceOrHostAddressConstKHR {
                    device_address: buf.address,
                })
                .vertex_stride(12)
                .vertex_format(vk::Format::R32G32B32_SFLOAT)
                .max_vertex(vertices.len() as u32 - 1)
                .index_type(vk::IndexType::NONE_KHR);
            geoms.push(
                vk::AccelerationStructureGeometryKHR::default()
                    .geometry_type(vk::GeometryTypeKHR::TRIANGLES)
                    .geometry(vk::AccelerationStructureGeometryDataKHR { triangles }),
            );
            counts.push((vertices.len() / 3) as u32);
        }
        // A BLAS must have a single geometry type. Use one TLAS instance per type.
        let mut instances = Vec::<[u32; 16]>::new();
        for (geom, count) in geoms.iter().zip(counts) {
            let blas = self.build(A::BOTTOM_LEVEL, std::slice::from_ref(geom), &[count])?;
            // SAFETY: build submission completed, handle is owned by Context.
            let address = unsafe {
                self.acc.get_acceleration_structure_device_address(
                    &vk::AccelerationStructureDeviceAddressInfoKHR::default()
                        .acceleration_structure(blas),
                )
            };
            let mut instance = [0u32; 16];
            for i in [0, 5, 10] {
                instance[i] = 1f32.to_bits();
            }
            instance[12] = 0xff000000;
            instance[13] = u32::from(geom.geometry_type == vk::GeometryTypeKHR::TRIANGLES);
            instance[14] = address as u32;
            instance[15] = (address >> 32) as u32;
            instances.push(instance);
        }
        let buf = self.upload(bytemuck::cast_slice(&instances), input)?;
        let n = instances.len() as u32;
        let instances = vk::AccelerationStructureGeometryInstancesDataKHR::default().data(
            vk::DeviceOrHostAddressConstKHR {
                device_address: buf.address,
            },
        );
        let geom = vk::AccelerationStructureGeometryKHR::default()
            .geometry_type(vk::GeometryTypeKHR::INSTANCES)
            .geometry(vk::AccelerationStructureGeometryDataKHR { instances });
        self.build(A::TOP_LEVEL, &[geom], &[n])
    }
    fn bind(
        &mut self,
        buffers: &[Buffer],
        tlas: vk::AccelerationStructureKHR,
        rt: bool,
    ) -> Result<vk::DescriptorSet> {
        let flags = if rt {
            G::RAYGEN_KHR | G::INTERSECTION_KHR | G::CLOSEST_HIT_KHR
        } else {
            G::COMPUTE
        };
        let storage = vk::DescriptorType::STORAGE_BUFFER;
        let accel = vk::DescriptorType::ACCELERATION_STRUCTURE_KHR;
        let bindings: Vec<_> = (0..7)
            .map(|i| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(i)
                    .descriptor_type(if i == 6 { accel } else { storage })
                    .descriptor_count(1)
                    .stage_flags(flags)
            })
            .collect();
        // SAFETY: all bound buffers and the TLAS live until after the descriptor pool is destroyed.
        unsafe {
            let d = &self.d;
            self.layout = d.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                None,
            )?;
            let sizes = [
                vk::DescriptorPoolSize {
                    ty: storage,
                    descriptor_count: 6,
                },
                vk::DescriptorPoolSize {
                    ty: accel,
                    descriptor_count: 1,
                },
            ];
            self.descriptors = d.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .pool_sizes(&sizes)
                    .max_sets(1),
                None,
            )?;
            let layouts = [self.layout];
            let set = d.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(self.descriptors)
                    .set_layouts(&layouts),
            )?[0];
            for (i, b) in buffers.iter().enumerate() {
                let info = [vk::DescriptorBufferInfo::default()
                    .buffer(b.raw)
                    .range(b.size)];
                d.update_descriptor_sets(
                    &[vk::WriteDescriptorSet::default()
                        .dst_set(set)
                        .dst_binding(i as u32)
                        .descriptor_type(storage)
                        .buffer_info(&info)],
                    &[],
                );
            }
            let structures = [tlas];
            let mut write = vk::WriteDescriptorSetAccelerationStructureKHR::default()
                .acceleration_structures(&structures);
            d.update_descriptor_sets(
                &[vk::WriteDescriptorSet::default()
                    .dst_set(set)
                    .dst_binding(6)
                    .descriptor_type(accel)
                    .descriptor_count(1)
                    .push_next(&mut write)],
                &[],
            );
            self.pl = d.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts),
                None,
            )?;
            Ok(set)
        }
    }
    fn stage(
        &mut self,
        bytes: &[u8],
        stage: G,
    ) -> Result<vk::PipelineShaderStageCreateInfo<'static>> {
        let code = ash::util::read_spv(&mut std::io::Cursor::new(bytes))?;
        // SAFETY: glslc-generated SPIR-V is aligned by read_spv and retained for the creation call.
        let module = unsafe {
            self.d
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None)?
        };
        self.shaders.push(module);
        Ok(vk::PipelineShaderStageCreateInfo::default()
            .stage(stage)
            .module(module)
            .name(c"main"))
    }
    fn pipeline(&mut self, rt: bool) -> Result<[vk::StridedDeviceAddressRegionKHR; 4]> {
        macro_rules! spv {
            ($s:literal) => {
                include_bytes!(concat!(env!("OUT_DIR"), "/", $s, ".spv"))
            };
        }
        let mut regions = [vk::StridedDeviceAddressRegionKHR::default(); 4];
        // SAFETY: the shader modules, descriptor layout and shader binding buffers remain owned by this context.
        unsafe {
            if !rt {
                let stage = self.stage(spv!("comp"), G::COMPUTE)?;
                let ci = vk::ComputePipelineCreateInfo::default()
                    .layout(self.pl)
                    .stage(stage);
                self.pipe = self
                    .d
                    .create_compute_pipelines(vk::PipelineCache::null(), &[ci], None)
                    .map_err(|(_, e)| e)?[0];
                return Ok(regions);
            }
            let stages = [
                self.stage(spv!("rgen"), G::RAYGEN_KHR)?,
                self.stage(spv!("rmiss"), G::MISS_KHR)?,
                self.stage(spv!("rchit"), G::CLOSEST_HIT_KHR)?,
                self.stage(spv!("rint"), G::INTERSECTION_KHR)?,
            ];
            use vk::RayTracingShaderGroupTypeKHR as T;
            let no = vk::SHADER_UNUSED_KHR;
            let group = vk::RayTracingShaderGroupCreateInfoKHR::default()
                .general_shader(no)
                .closest_hit_shader(no)
                .any_hit_shader(no)
                .intersection_shader(no);
            let groups = [
                group.ty(T::GENERAL).general_shader(0),
                group.ty(T::GENERAL).general_shader(1),
                group
                    .ty(T::PROCEDURAL_HIT_GROUP)
                    .closest_hit_shader(2)
                    .intersection_shader(3),
                group.ty(T::TRIANGLES_HIT_GROUP).closest_hit_shader(2),
            ];
            let ci = vk::RayTracingPipelineCreateInfoKHR::default()
                .layout(self.pl)
                .stages(&stages)
                .groups(&groups)
                .max_pipeline_ray_recursion_depth(1);
            self.pipe = self
                .rt
                .create_ray_tracing_pipelines(
                    vk::DeferredOperationKHR::null(),
                    vk::PipelineCache::null(),
                    &[ci],
                    None,
                )
                .map_err(|(_, e)| e)?[0];
            let h = self.handle as usize;
            let handles = self
                .rt
                .get_ray_tracing_shader_group_handles(self.pipe, 0, 4, 4 * h)?;
            let stride = self
                .handle
                .next_multiple_of(self.align)
                .next_multiple_of(self.base) as u64;
            let buf = self.buffer(stride * 5, U::SHADER_BINDING_TABLE_KHR, true)?;
            let address = buf.address.next_multiple_of(self.base as u64);
            for i in 0..4 {
                self.write(
                    buf,
                    address - buf.address + i as u64 * stride,
                    &handles[i * h..(i + 1) * h],
                )?;
            }
            for (i, region) in regions[..3].iter_mut().enumerate() {
                *region = vk::StridedDeviceAddressRegionKHR {
                    device_address: address + stride * i as u64,
                    stride,
                    size: if i == 2 { 2 * stride } else { stride },
                };
            }
        }
        Ok(regions)
    }
}

pub fn run(scene: &Scene) -> Result<Image> {
    render(scene, None)
}
pub fn render(scene: &Scene, mut preview: crate::renderer::Preview<'_>) -> Result<Image> {
    let start = Instant::now();
    let s = &scene.settings;
    let rt = s.rt_mode == RtMode::Pipeline;
    let mut data = Packed::new(scene)?;
    let moving = rt
        && data
            .prim
            .iter()
            .any(|p| p.meta[0] == 0 && p.a[..3] != p.b[..3]);
    let batch_size = if moving { 1 } else { s.batch_size };
    let mut ctx = Context::new(s.gpu, rt)?;
    let [w, h, _, samples] = data.params.dims;
    let bytes = data.size();
    let limit = ctx.adapter.limits.limits.max_storage_buffer_range as u64;
    if bytes > limit || data.slices().iter().any(|s| s.len() as u64 > limit) {
        return Err("Storage buffer limit exceeded".into());
    }
    let init = start.elapsed();
    let tlas = ctx.acceleration(&mut data)?;
    let build = start.elapsed() - init;
    let mut buffers = Vec::new();
    for (i, bytes) in data.slices().iter().enumerate() {
        if i != 2 {
            buffers.push(ctx.upload(bytes, U::STORAGE_BUFFER)?);
        }
    }
    let output = ctx.buffer(bytes, U::STORAGE_BUFFER, true)?;
    buffers.push(output);
    let set = ctx.bind(&buffers, tlas, rt)?;
    let setup = start.elapsed() - init - build;
    let pipeline_start = Instant::now();
    let sbt = ctx.pipeline(rt)?;
    let pipeline_time = pipeline_start.elapsed();
    let download = |data: &Packed| -> Result<Image> {
        // SAFETY: host-visible coherent buffer. Last submission completed and made all writes visible.
        unsafe {
            let p = ctx
                .d
                .map_memory(output.mem, 0, bytes, vk::MemoryMapFlags::empty())?;
            let img = data.image(std::slice::from_raw_parts(p.cast::<u8>(), bytes as usize));
            ctx.d.unmap_memory(output.mem);
            img
        }
    };
    let exec = Instant::now();
    let mut first = 0.;
    for begin in (0..samples).step_by(batch_size) {
        if crate::renderer::cancelled() {
            return Err("Render cancelled".into());
        }
        let end = begin
            .saturating_add(batch_size.min(u32::MAX as usize) as u32)
            .min(samples);
        data.params.batch[0] = begin;
        data.params.batch[1] = end;
        ctx.write(buffers[0], 0, bytemuck::bytes_of(&data.params))?;
        // SAFETY: descriptor set and pipeline use the same layout. SBT addresses are base-aligned.
        ctx.submit(|cmd| unsafe {
            let bind = if rt {
                vk::PipelineBindPoint::RAY_TRACING_KHR
            } else {
                vk::PipelineBindPoint::COMPUTE
            };
            ctx.d.cmd_bind_pipeline(cmd, bind, ctx.pipe);
            ctx.d
                .cmd_bind_descriptor_sets(cmd, bind, ctx.pl, 0, &[set], &[]);
            if rt {
                ctx.rt
                    .cmd_trace_rays(cmd, &sbt[0], &sbt[1], &sbt[2], &sbt[3], w, h, 1);
            } else {
                ctx.d.cmd_dispatch(cmd, w.div_ceil(8), h.div_ceil(8), 1);
            }
            let barrier = vk::MemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::SHADER_WRITE)
                .dst_access_mask(vk::AccessFlags::HOST_READ);
            ctx.d.cmd_pipeline_barrier(
                cmd,
                vk::PipelineStageFlags::ALL_COMMANDS,
                vk::PipelineStageFlags::HOST,
                vk::DependencyFlags::empty(),
                &[barrier],
                &[],
                &[],
            );
        })?;
        if begin == 0 {
            first = start.elapsed().as_secs_f64();
        }
        if scene
            .preview
            .time_budget
            .is_some_and(|t| exec.elapsed().as_secs_f64() >= t)
        {
            data.params.dims[3] = end;
            break;
        }
        if end != samples
            && let Some(callback) = preview.as_mut()
        {
            let mut image = download(&data)?;
            image.samples = end as usize;
            callback(&image)?;
        }
        if s.progress {
            eprintln!("Vulkan {end}/{samples} spp");
        }
    }
    let wall = exec.elapsed();
    let readback = Instant::now();
    let mut image = download(&data)?;
    image.first_preview = first;
    image.device_times = Some(
        serde_json::json!({"init_pack_s":init.as_secs_f64(),"acceleration_s":build.as_secs_f64(),"upload_setup_s":setup.as_secs_f64(),"pipeline_s":pipeline_time.as_secs_f64(),"synchronized_s":wall.as_secs_f64(),"readback_decode_s":readback.elapsed().as_secs_f64(),"requested_bytes":ctx.buffers.iter().map(|b|b.size).sum::<u64>()}),
    );
    println!(
        "Vulkan {:?} init {init:?} AS {build:?} synchronized dispatch wall {wall:?} total {:?} buffers {} bytes",
        s.rt_mode,
        start.elapsed(),
        ctx.buffers.iter().map(|b| b.size).sum::<u64>()
    );
    Ok(image)
}
