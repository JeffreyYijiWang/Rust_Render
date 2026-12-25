# From JSON to pixels

The Render executable parses arguments, installs cancellation and selects rendering, benchmarking or viewing. The render library owns scene loading and transport so tests and applications can call it without invoking the CLI.

1. [Parse](../src/parser.rs) camera, named resources, object descriptions and renderer settings. CLI overrides apply before building geometry.
2. Build the CPU world and light list once. [Acceleration](acceleration.md) describes the spatial index. Each camera frame precomputes pixel deltas and defocus axes.
3. [Dispatch](../src/dispatch.rs) selects [CPU workers](cpu-parallelization.md), [compute](gpu-compute.md) or [Vulkan](vulkan-ray-tracing.md). Offline device packing rereads the source JSON. Interactive rendering retains the last accepted scene text for device uploads.
4. Each sample follows a path through the scene. [Sampling](sampling.md) and [materials](materials.md) describe the estimator. Linear RGB is accumulated before encoding.
5. [Output](../src/output.rs) stages each file beside its destination and renames it after a successful flush. See [memory management](memory-management.md) for streaming limits.

## Viewer

Build with preview plus the desired device features. Pixels and winit provide the primary window. Matching wgpu adapters use direct presentation. The alternative minifb window and Vulkan rendering use staged host images. See [preview setup](interactive-preview.md), [controls](camera-controls.md) and [measurements](preview-performance.md).

[Scene format](scene-format.md) · [Performance](performance.md) · [Gallery](rendering-gallery.md)
