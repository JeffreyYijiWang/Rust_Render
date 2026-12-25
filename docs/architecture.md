# From JSON to pixels

```mermaid
flowchart TD
    CLI["Render CLI · main.rs"] --> Parse["parser.rs · JSON and CLI overrides"]
    Parse --> Scene["Scene · camera, world, lights, materials"]
    Scene --> Offline["dispatch.rs · offline"]
    Scene --> Viewer["viewer.rs · coordinator"]
    Scene --> Compare["compare.rs · benchmark"]
    Compare --> Offline
    Offline --> CPU["renderer.rs · CPU tiles"]
    Offline --> Pack["packed.rs · device buffers"]
    Viewer --> CPU
    Viewer --> Pack
    CPU --> Path["integrator.rs · CPU path sampling"]
    Path --> Film["Linear accumulation"]
    Pack --> Compute["wgpu · trace.wgsl"]
    Pack --> RT["Vulkan · ray queries or RT pipeline"]
    Compute --> Film
    RT --> Film
    Film --> Output["output.rs · PNG or PPM"]
    Film --> Display["Exposure, tone map, transfer function"]
    Display --> Window["Pixels or minifb"]
    Window -->|Camera or scene edits| Viewer
    CPU -->|Preview callback| Recorder["record_preview · frame PNGs and CSV"]
    Recorder --> GIF["preview_gif.py · time-lapse"]
```

Sequential, Rayon, Crossbeam and hybrid all use the CPU tile engine. Hybrid combines a Rayon pool with a bounded results channel. Device backends run their own shaders. Offline `auto` tries Vulkan, wgpu and then Rayon. Nonprogressive CPU PPM output can stream bands without keeping a whole image in memory.

The [mesh and optics studies](../examples/sms_figures.rs) have a separate example entry point. Their imported scene presets, custom integrators and EXR publishing steps sit outside this CLI diagram. [Glass Lab](glasslab-sms.md) combines GPU path tracing with a CPU manifold solve for selected paths.

The Render executable parses arguments, installs cancellation and selects rendering, benchmarking or viewing. The render library owns scene loading and transport so tests and applications can call it without invoking the CLI.

1. [Parse](../src/parser.rs) camera, named resources, object descriptions and renderer settings. CLI overrides apply before building geometry.
2. Build the CPU world and light list once. [Acceleration](acceleration.md) describes the spatial index. Each camera frame precomputes pixel deltas and defocus axes.
3. [Dispatch](../src/dispatch.rs) selects [CPU workers](cpu-parallelization.md), [compute](gpu-compute.md) or [Vulkan](vulkan-ray-tracing.md). Offline device packing rereads the source JSON. Interactive rendering retains the last accepted scene text for device uploads.
4. Each sample follows a path through the scene. [Sampling](sampling.md) and [materials](materials.md) describe the estimator. Linear RGB is accumulated before encoding.
5. [Output](../src/output.rs) stages each file beside its destination and renames it after a successful flush. See [memory management](memory-management.md) for streaming limits.

## Viewer

Build with preview plus the desired device features. Pixels and winit provide the primary window. Matching wgpu adapters use direct presentation. The alternative minifb window and Vulkan rendering use staged host images. See [preview setup](interactive-preview.md), [controls](camera-controls.md) and [measurements](preview-performance.md).

[Scene format](scene-format.md) · [Performance](performance.md) · [Gallery](rendering-gallery.md)
