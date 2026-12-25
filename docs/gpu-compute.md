# wgpu compute

The [host](../src/gpu.rs) packs scene buffers and compiles [WGSL](../src/trace.wgsl). Each invocation owns a pixel, rejects out-of-bounds coordinates, iterates samples and bounces, traverses a software BVH and accumulates linear f32 radiance. Batches keep resources resident during one render. Readback supplies the CPU encoder and optional viewer.

The shared device representation covers analytic spheres with motion, quads, triangles, box faces, transformed geometry, checker and noise textures, nearest clamped images and supported homogeneous media. Medium boundaries must be stationary spheres or boxes. Use CPU rendering for wrapped or bilinear images. Shader transport and the CPU estimator use different random streams.

[Workgroup measurements](../benchmarks/results/workgroups.txt) used 121 × 97 pixels and 16 samples. The PNG hashes matched across 8×8, 16×16 and 32×8. Timestamp results were about 3.53, 5.94 and 6.23 ms respectively. Each size was measured once. Repeat on a representative workload before tuning.

[Memory](gpu-memory-layout.md) · [Synchronization](gpu-synchronization.md) · [wgpu device API](https://docs.rs/wgpu/27.0.1/wgpu/struct.Device.html)
