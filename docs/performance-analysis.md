# Performance findings

Measurements were collected on Windows with an unrelated full render consuming CPU. The small workloads below exercise the code and measurement pipeline. They cannot establish a reliable speedup or an optimal thread count.

| Experiment | Scope | Evidence |
|---|---|---|
| Original renderer | one and two Rayon workers | [trials](../benchmarks/results/reference/trials.csv) |
| CPU release | 96 runs at width 48, 2 spp, depth 6, 3 repeats | [timing chart](../benchmarks/reports/cpu.md) |
| Device debug | 66 runs across 11 scenes, 3 device modes, 2 repeats at width 64 and 8 spp | [timing chart](../benchmarks/reports/gpu.md) |
| CPU kernels | operations measured separately | [kernel data](../benchmarks/results/kernels.csv) |
| Convergence | Cornell glass at 64 × 64, depth 10 | [error chart](../benchmarks/reports/convergence.md) |

For the transport scene, sequential CPU median execution at tile size 16 was 5.00 ms and at 32 was 3.58 ms. This frame is just 48 × 32 pixels. A tile size of 64 covers the whole frame and offers no work sharing. Recheck at production resolution before choosing a size. The [raw CPU data](../benchmarks/results/cpu.csv) separates process startup, scene build, execution and encoding. Streaming PPM folds output into execution. RSS is sampled and may miss brief allocations. Device-mode thread settings describe the host request only.

The compute 121 × 97 trial at 8×8 spent about 609 ms in initialization and packing compared with 8.21 ms synchronized dispatch wall time. Reusing device and pipeline state between frames is a promising next experiment. For CPU work, sample hot stacks first, then compare BVH object tests, tile wait time and encoding separately.

Power MIS display RMSE against a different-seed 128-sample CPU reference fell from 0.1284 at 1 spp to 0.0452 at 32 spp. This comparison uses normalized 8-bit pixels after clipping and gamma. The reference itself has noise. See [linear device comparisons](cpu-gpu-comparison.md) for a separate test.
