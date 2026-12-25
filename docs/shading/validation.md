# Material validation

## Directional checks

Run `cargo test --release --test brdf -- --nocapture`. Tests cover randomized reciprocal reflection, scaled transmission reciprocity, Lambertian cancellation, an ideal conducting mirror, grazing angles, total internal reflection, degenerate vectors, projected NDF and visible-normal normalization, scene loading, sampling histograms and material editing. Values below use 24,000 draws and an independent quasi-uniform directional integral for a view cosine of 0.64. The transmission case includes both hemispheres.

| Model | PDF integral | Valid draws | Integrated red | Sampled red |
|---|---:|---:|---:|---:|
| Lambert | 1.00000 | 1.00000 | 0.60000 | 0.60000 |
| Phong | 1.00000 | 1.00000 | 0.72800 | 0.72729 |
| Blinn | 0.99381 | 0.99383 | 0.55534 | 0.55630 |
| PBR | 0.97688 | 0.97700 | 0.56100 | 0.56003 |
| Disney | 0.96982 | 0.97229 | 0.64386 | 0.64320 |
| Disney transmission | 0.97688 | 0.97629 | 0.44311 | 0.44237 |

[Raw measurements](../../benchmarks/results/brdf-normalization.txt). Below-unit PDF integrals occur because some proposals are null events. The histogram test compares ten direction-cosine bins with an absolute tolerance of 0.018 each. Integrated and sampled energies must agree within 0.03 per channel on these cases. These tests check selected parameters, not a universal proof of conservation.

## Render checks

![Convergence curves](../../benchmarks/reports/brdf.svg)

The [CPU sweep](../../benchmarks/results/brdf-error.csv) uses 48 pixels across, depth six and two Rayon workers. Each model has a separate 96-sample reference with an independent seed. Runs use 1, 4, 16 and 32 samples plus a nominal 120 ms budget checked between passes. The final column marks the first tested sample count under 0.1 RMSE. The time budget may overrun. Reproduce with `python benchmarks/brdf.py target/engine/release/Render.exe` then `python benchmarks/brdf_report.py` from the project root. Install Pillow and NumPy for image analysis. A different reference and geometry response for each material means this is a convergence study, not an accuracy ranking across materials.

[Device comparison data](../../benchmarks/results/brdf-devices.csv) uses normalized RGB after clipping and gamma. It is distinct from unclipped linear radiance. The two Vulkan modes rendered the nine-object gallery at 256 × 256, 64 spp, depth 8. Display RMSE relative to the matched CPU frame was 0.05094 for each. The 144 × 38, 128 spp, depth 8 five-model comparison measured 0.02759 for wgpu versus CPU. CPU and GPU streams and precision differ. No bit-exact equivalence is assumed. The previous transport scene still produced the same SHA-256 digest at width 64 and 4 spp. Regenerate the table with `python benchmarks/brdf_compare.py` after rendering the matching frames.

| CPU | Vulkan query | Absolute difference ×4 |
|---|---|---|
| ![CPU](../../benchmarks/images/brdf/gallery-cpu.png) | ![Query](../../benchmarks/images/brdf/gallery-query.png) | ![Difference](../../benchmarks/images/brdf/gallery-query-diff.png) |

## Performance

| Kernel | Evaluation ns | Sampling ns |
|---|---:|---:|
| Lambert | 104 | 990 |
| Phong | 899 | 1,297 |
| Blinn | 1,108 | 1,669 |
| PBR | 1,221 | 1,444 |
| Disney | 1,327 | 1,794 |
| Disney BSDF | 1,556 | 2,324 |

The [microbenchmarks](../../benchmarks/results/brdf-kernels.csv) use Rust black_box and the median of five batches of 10,000 calls. Sampling includes full evaluation. The CPU was under sustained load from an unrelated render. Large timing ranges make these numbers unsuitable for a hardware ranking. Repeat on an idle system. The probe uses reflection directions, so Disney BSDF evaluation timings do not isolate refraction.

[GPU logs](../../benchmarks/results/brdf-gpu.jsonl) are from a debug host build on an RTX 4070 Laptop GPU. The 512 × 512, 512 spp gallery used 4,194,304 bytes each for accumulation and staging. wgpu timestamps measured 2.225 s of GPU work. Synchronized host batch time was 5.218 s and the full run took 17.874 s including initialization and output. The 256-wide Vulkan runs measured 0.297 s query and 0.613 s pipeline synchronized dispatch wall time. These different workloads and clocks must not be compared as speedups. Shader register pressure, divergence, bandwidth, cache misses, allocation and instruction counts were not measured.
