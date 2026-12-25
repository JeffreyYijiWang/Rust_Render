# Memory and ownership

CPU linear RGB uses three f64 values per pixel. A 3840 × 2160 full accumulation buffer needs 189.84 MiB before tile storage. Encoding a PNG adds about 23.73 MiB for RGB8. Checkpoint generation can hold multiple snapshots while the bounded writer queue drains. A nonprogressive CPU PPM render streams ordered bands to limit working memory. Benchmark comparisons retain complete frames for error calculations.

Scene objects share immutable materials and textures. A hit borrows its material for the lifetime of the object. Tile scratch buffers are reused across waves. BVH interior nodes are contiguous, though leaf geometry still uses dynamic dispatch. Scene loading and device packing can temporarily duplicate texture data.

[Sampled process memory](../benchmarks/results/memory.csv) ranged from 5,304,320 to 6,086,656 bytes for the small release CPU runs. The sampler can miss transient peaks. This is process RSS including code, stacks and runtime data. See [GPU layout](gpu-memory-layout.md) for separate device allocations.
