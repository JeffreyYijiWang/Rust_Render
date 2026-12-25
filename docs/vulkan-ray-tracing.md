# Vulkan ray tracing

The vulkan feature runs glslc during the build. Install the Vulkan SDK and ensure glslc is visible on PATH. The [ash backend](../src/vulkan.rs) checks device feature chains and queue capabilities before creating resources. Native triangles and procedural bounding boxes occupy separate bottom-level acceleration structures. A top-level structure references those instances.

* Query mode runs [compute](../shaders/path.comp), testing procedural candidates and resolving committed hits using ray queries.
* Pipeline mode uses [ray generation](../shaders/path.rgen), [intersection](../shaders/path.rint), [closest hit](../shaders/path.rchit) and [miss](../shaders/path.rmiss) stages. Shader binding records respect handle and base alignment. The path loop runs in ray generation. Motion requires a shared shutter time for procedural intersection, so moving scenes can require one dispatch per sample.

Both modes share [integration code](../shaders/integrate.glsl). They ran on the RTX laptop GPU. Software BVH builder choices do not control the driver's acceleration structure builder. Debug validation depends on installed layers. See [Khronos ray tracing guidance](https://docs.vulkan.org/guide/latest/extensions/ray_tracing.html) and [synchronization](gpu-synchronization.md).
