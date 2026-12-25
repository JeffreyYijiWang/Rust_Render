# CPU transport experiments

The existing offline renderer, two Rayon workers and a separate Cargo target were used during an unrelated long render. Host contention varied considerably. Compare sample counts, estimator behavior and linear results before drawing performance conclusions. None of these numbers measures GPU speed.

## Reproduction

```powershell
$env:CARGO_TARGET_DIR="$PWD\target\engine"
$env:CARGO_BUILD_JOBS="2"
$env:RAYON_NUM_THREADS="2"
$env:CARGO_INCREMENTAL="0"
cargo fmt --check
cargo check --offline --all-targets
cargo clippy --offline --all-features --all-targets -- -D warnings
cargo test --offline --release --lib --test transport --test partition -- --nocapture
cargo build --offline --release --bin Render --examples
& target/engine/release/examples/maps.exe
python tools/transport_scenes.py
python benchmarks/transport.py target/engine/release/examples/transport.exe smoke
python benchmarks/transport.py target/engine/release/examples/transport.exe compare base
python benchmarks/transport.py target/engine/release/examples/transport.exe compare extra
python benchmarks/transport/report.py
python benchmarks/transport/chart.py
python benchmarks/transport/timed.py
python benchmarks/transport/reference.py
& target/engine/release/examples/basins.exe
& target/engine/release/examples/glints.exe scenes/sms/glints-convergence.fixture
& target/engine/release/Render.exe scenes/optics/portrait.json --threads 2 --output benchmarks/transport/portrait.png
```

Install NumPy, Pillow and psutil for the experiment scripts. Raw files contain row-major little-endian f32 linear RGB from [Image::average](../src/renderer.rs). Only display PNGs use clamping and square-root encoding. The gallery explicitly labels any display gain. The [script](../benchmarks/transport.py) saves the numerical measurements before removing its transient float buffer.

## Sampling and focus

| Test | Measurement |
|---|---|
| Unit-white illumination, Lambertian 0.6 | 0.600396 MIS, 0.601932 NEE, 0.600000 BSDF |
| HDR scene at 8 spp, mean per-component variance | 3.167 BSDF, 10.323 NEE, 2.176 uniform MIS, 0.515 importance MIS |
| Three-ray RGB, 32 draws | Mean 0.70851 ± 0.00235, RMSE 0.21511 |
| Stochastic RGB, 32 draws | Mean 0.70379 ± 0.00566, RMSE 0.41769 |
| Combined studio | RMSE 1.373 at 2 spp, 0.616 at 16 spp |

The white test integrates a six-pixel-wide image with 1,500 draws per pixel. The other values use four independent seeds (101, 202, 303 and 404) at 24 × 16. The ± values are standard errors of frame means. The full HDR image includes very bright texels. Variance is the mean sample variance across seeds over all pixels and channels. Estimates are noisy at four seeds. The RGB sensor means differ by less than one combined standard error at the tested settings. Three-ray draws trace three paths per aperture sample. Stochastic draws trace one.

| Studio at 2 spp | Studio at 16 spp |
|---|---|
| ![2 spp](../benchmarks/transport/studio-2.png) | ![16 spp](../benchmarks/transport/studio-16.png) |

The small previews use seed 42 at 144 × 96. Linear RMSE uses independent seed 71 references at the same 24 × 16 resolution as the numerical runs, with 512 spp for the HDR test, 128 for the studio, 256 three-ray draws for chromatic focus and 4,096 filtered PT samples for each caustic. All references are finite, particularly noisy on small specular paths. These errors include reference noise.

## Specular sampling

![Measured single and multiple trial estimates](../benchmarks/transport/sphere.png)

In the sphere experiment the single-attempt estimate missed about 65% of the mean measured with 64 unique-root attempts. The guided mixture reduced mean reciprocal retries from 2.815 to 1.189. The median, p95, p99 and maximum fell from 2 / 7 / 11 / 22 to 1 / 2 / 3 / 6. The corresponding average RMSE against filtered PT was 0.00312 and 0.00207. The measured times of 0.228 and 0.631 seconds per frame show why retry counts alone cannot establish a speedup. The same guided stream on one worker gave the same mean, 0.00337624, in 0.292 seconds.

For the plane, the uniform and guided reciprocal means both measured 0.0352305 at 8 spp. The corresponding filtered PT mean was 0.0359844 ± 0.0028442. The synthetic test samples 24 independent batches of 3,000 outcomes. The reciprocal result was 5.0135 ± 0.0267 (expected 5), and conditional retry means were 1.9934 and 3.9897. Unique-root means were 1.7512, 3.9314, 4.9695 and 5.0000 for M = 1, 4, 16 and 64.

[Raw runs](../benchmarks/transport/runs.jsonl) · [Summary with central ROI, errors and retry counts](../benchmarks/transport/summary.csv) · [Variance measurements](../benchmarks/transport/variance.txt) · [Single sample replay](../benchmarks/transport/replay.json)

The summary groups by method and averages four per-frame RMSEs. ROI is the middle half in both dimensions. Trial and visibility columns are summed. The rows ending in -time used a four-sample pilot to choose an integer spp for an approximate 60 ms target. These frequently ran over or under budget due to scheduling. Do not use them as matched wall times.

The [wall-clock experiment](../benchmarks/transport/timed.py) instead starts four-sample batches until 1.5 seconds have elapsed, including process startup, scene loading, writing and reading the raw buffers. No walk is interrupted. The final batch may finish late. Each batch increments the seed by four. The [per-seed records](../benchmarks/transport/timed.jsonl) include actual completion times, batch sums of renderer and setup seconds, ROI error and peak renderer working set observed via psutil. A zero peak means the process exited before a reading. This is an end-to-end comparison under variable load, not a steady-state kernel benchmark.

| Wall-clock run | Mean completed spp | Mean elapsed seconds | Full RMSE | Central RMSE |
|---|---:|---:|---:|---:|
| Sphere, filtered | 28 | 1.620 | 0.02307 | 0.02005 |
| Sphere, one trial | 11 | 1.671 | 0.00309 | 0.00290 |
| Sphere, unique 16 | 4 | 2.451 | 0.00190 | 0.00165 |
| Sphere, uniform retries | 8 | 1.746 | 0.00322 | 0.00344 |
| Sphere, guided mixture | 7 | 1.982 | 0.00211 | 0.00189 |
| HDR, MIS uniform | 22 | 1.774 | 0.89489 | 1.00884 |
| HDR, MIS importance | 17 | 1.667 | 0.54412 | 0.59555 |

The virtual-image test uses a 96 × 96 midpoint integral over the reflected emitter at z = 7. Its red radiance at the fixed receiver was 0.0454373. The manifold estimate measured 0.0454284 over 2,000 draws. The independent cosine tracer measured 0.0496179 over 120,000 draws. The latter remains noisy. A second test preserved directly visible emission in combined mode.

## Coverage and limitations

![Studio, 360 × 240 at 256 spp](../benchmarks/transport/portrait.png)

The [portrait](../scenes/optics/portrait.json) combines a rotated EXR light, chrome, glass, a scattering sphere and a thin lens. It ran at 360 × 240, 256 spp, seed 42, in 54.618 seconds of rendering. The [smoke gallery](../benchmarks/transport/gallery.png) and [raw log](../benchmarks/transport/smoke.jsonl) cover the other 22 JSON fixtures at 96 × 64, 8 spp. These are diagnostic previews. The fully blocked mirror correctly rendered black.

| Feature | Compiled and executed | Evidence and open limits |
|---|---|---|
| Environment | CPU | HDR and EXR fixtures, white test, CDF mass, histogram, seam and rotation checks |
| Nonlocal diffusion | CPU | Quadrature and inverse CDF tests, identity isolation, backlit, Cornell and thickness renders. No external reference validation |
| Camera | CPU | Area, focus, inverse mapping, RGB means and deterministic streams |
| Reflection | CPU | Analytic plane at three scales and two constraints, virtual emitter, numerical derivative and endpoint perturbation checks. Sphere tested against filtered PT |
| Refraction | CPU | One planar interface measured 0.019635 ± 0.000003 at 64 spp. The 4,096 spp filtered frame measured 0.019528 |
| Two interfaces | CPU | Slab measured 0.032220 ± 0.000073 against 0.032004. Sphere measured 0.10089 ± 0.02282 against 0.08952. Individual sphere means spanned 0.06937 to 0.16780, with up to 132 retries. High variance prevents a close agreement claim |
| Beckmann mirror | CPU suffix experiment | 16 spp guided mean 0.03332, filtered 4,096 spp mean 0.03350. Constant reflectance and one planar surface only |
| Wave | CPU suffix experiment | Five roots in a center-point seed scan. Two-stage RMSE 0.01877 versus uniform 0.02466 at 16 spp. Additional stage cost increased mean time from 0.715 to 0.855 s |
| Sensor glints | Standalone Rust example | Procedural field, one plane, pinhole only. No general scene-integrator path, SIMD or file-based normal-map glints |
| Device paths | All-feature Clippy and check | New modes require CPU. No device transport measurements |

The [independent reference runs](../benchmarks/transport/references.jsonl), [dielectric estimates](../benchmarks/transport/dielectric.jsonl) and [rough and wave ablations](../benchmarks/transport/extra.jsonl) use the same 24 × 16 camera. See [the seed basins](../benchmarks/transport/basins.png) and [counts](../benchmarks/transport/basins.txt). A converged solution in this plot is only a numerical candidate. Visibility still has to be tested for transport.

The 32 × 32 [glint pair](../benchmarks/transport/glints.png) shows manifold sampling at left and dense quadrature at right. At 128 draws and a 64 × 64 subpixel grid the linear RMSE was 0.02004. At 2,048 draws and a 128 × 128 grid the means were 0.023724 and 0.023936, with RMSE 0.00456. Both budgets changed. This measures agreement for this fixture only.

## Regression boundary

The final default CPU suite passed all 46 tests. The release runs passed 17 library, nine transport and two partition tests. [Numerical test output](../benchmarks/transport/checks.txt) includes the synthetic means and the white and virtual-mirror checks. Formatting, all-target checking and all-feature strict Clippy passed.

The transport scene at width 64 and four samples with two workers retained SHA-256 E7DF807C670888F7E2C30D446B62321DFACA3F3A0805FE24D3A74307927C4314. CPU feature coverage is scoped in the [lighting guide](lighting-sss-camera.md) and [SMS guide](sms.md). No external random-walk or PBRT ground-truth render was used. No GPU implementation or live preview validation of the new features is claimed.
