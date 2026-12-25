# Validation renders

## Vulkan pipeline · transport

![Glass, metal and diffuse spheres on checker tiles](../benchmarks/images/gallery-pipeline.png)

384 × 256, 96 samples per pixel. [Scene](../scenes/transport.json)

## wgpu compute · Cornell glass

![Glass in a Cornell box](../benchmarks/images/gallery-gpu.png)

320 × 320, 128 samples per pixel. [Preview scene](../scenes/cornell_glass_preview.json)

## Matched transport previews

All seven outputs below come from the same 64-wide, 8-sample comparison. Open the linked [measurements](../benchmarks/results/run-1798170852667/results.csv) for errors and timings.

* Sequential ![Sequential](../benchmarks/results/run-1798170852667/Sequential.png)
* Rayon ![Rayon](../benchmarks/results/run-1798170852667/Rayon.png)
* Crossbeam ![Crossbeam](../benchmarks/results/run-1798170852667/Crossbeam.png)
* Hybrid ![Hybrid](../benchmarks/results/run-1798170852667/Hybrid.png)
* Gpu ![Gpu](../benchmarks/results/run-1798170852667/Gpu.png)
* VulkanQuery ![VulkanQuery](../benchmarks/results/run-1798170852667/VulkanQuery.png)
* VulkanPipeline ![VulkanPipeline](../benchmarks/results/run-1798170852667/VulkanPipeline.png)

[CPU and GPU comparison](cpu-gpu-comparison.md) · [Sampling convergence](../benchmarks/reports/convergence.md)
