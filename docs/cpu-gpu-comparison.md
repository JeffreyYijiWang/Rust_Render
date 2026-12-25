# CPU and GPU correctness

Transport scene, 32 × 21, depth 6, seed 42, two CPU workers, debug build on Windows. Each row compares accumulated linear RGB divided by the sample count with the sequential CPU image at that same quality.

| Backend | [8 spp RMSE](../benchmarks/results/run-1798170968905/results.csv) | [128 spp RMSE](../benchmarks/results/run-1798170980519/results.csv) |
|---|---:|---:|
| Rayon, Crossbeam, hybrid | 0 | 0 |
| wgpu | 0.391489 | 0.144890 |
| Vulkan query | 0.426889 | 0.147748 |
| Vulkan pipeline | 0.427170 | 0.147427 |

The CPU schedulers preserve exact sample order. GPU f32 calculations, random generation and intersection handling differ from CPU f64. The reduction in error with more samples is consistent with stochastic variation. It does not exclude systematic bias. The tiny bright sphere can contribute linear values far above one. PSNR in the CSV uses a peak of one, so it should be interpreted cautiously for HDR data. The PNGs show encoded absolute differences.

| CPU | Compute error | Query error | Pipeline error |
|---|---|---|---|
| ![CPU](../benchmarks/results/run-1798170980519/Sequential.png) | ![Compute](../benchmarks/results/run-1798170980519/Gpu-error.png) | ![Query](../benchmarks/results/run-1798170980519/VulkanQuery-error.png) | ![Pipeline](../benchmarks/results/run-1798170980519/VulkanPipeline-error.png) |

See also [64-wide measurements with synchronized timings](../benchmarks/results/run-1798170852667/results.csv).
