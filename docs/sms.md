# Specular manifold sampling on CPU

## Scope and path partition

The optional top-level `sms` object configures a static experiment. The existing renderer integrator stays `mis` or `bsdf`. Object IDs index the JSON objects array from zero. The [mirror fixture](../scenes/sms/mirror.json) has receiver 0, caster 1 and emitter 2. An ideal rectangular metal or sphere uses reflect. A dielectric uses enter or exit and the glass sphere legitimately repeats its ID. Use a constant, one-sided rectangular diffuse_light and Lambertian receiver. The examples select one sequence deterministically, so there is no extra sequence or light-choice factor.

* **sms_only** estimates the primary camera hit → selected diffuse receiver → specified events → finite emitter class.
* **filtered_pt** independently samples the receiver with a cosine law and continues through the same event sequence. Transmission uses the deterministic branch times exact Fresnel transmission and the radiance index factor. A different hit or a miss contributes zero.
* **combined** adds the first strategy at the primary receiver and removes only matching ordinary path emission at the far end, independently of Newton success. Direct illumination and camera-visible emitters remain. Other ordinary paths still use the existing material implementation. Designated glass uses exact Fresnel on the selected prefix. The unrelated legacy glass sampler uses Schlick. Use filtered_pt for class comparisons.

The scope deliberately excludes indirect receivers, nested glass indices, mesh adjacency, transformed charts, point/distant/environment SMS endpoints, volume visibility and arbitrary chain lengths. Combined mode requires a supported smooth shape and adequate root support. Finite tolerances, unvisited basins and singular endpoints can lose energy. No nonlinear MIS heuristic uses a noisy reciprocal estimate. A guided-only seed has incomplete support on general scenes.

## Solver and diagnostics

[Solver](../src/sms/solver.rs) reprojects tangent displacements onto the same plane or sphere, so sphere poles need no UV seam switch. The smooth half-vector residual projects the normalized generalized half-vector onto the current tangent plane. Differentiation includes motion of the normal and the normalized segment directions. The angular alternative computes wrapped azimuth and polar differences for predicted and target directions, switching polar axis near a pole. Its derivatives use central differences. This variant uses forward Snell prediction and can lose valid solutions near critical angles. The physical branch, rectangle bounds, Fresnel, normal orientation and closest-hit sequence are checked separately.

The two-event system uses 2×2 Schur elimination with a pivoted dense fallback on invalid pivots or a large linear residual. Newton backtracks on residual increase. The half-vector and angular tolerances are dimensionless and radians respectively. Matching tolerance is in world units. The iteration and line_search counts limit one walk. The Bernoulli retry process has no cap. It checks renderer cancellation every 256 attempts. Extremely small basins can delay a preview. The finite difference step is one millionth of the square root of emitter area.

[Estimator](../src/sms/mod.rs) implements repeat-until-match and a separate biased unique-root sum for up to 64 trials. Uniform samples surface area. Guided initializes planar reflection by a virtual image, planar refraction by segment intersection, sphere reflection from the sum of endpoint normals and transmission from the near or far radial direction. Guided_mixture keeps a uniform fraction of 0.25 by default. Two_stage uses an auxiliary sinusoidal slope at uniform random phase to solve a constant-normal problem before refining on the full wave. It also preserves a uniform fraction. All auxiliary randomness is redrawn on each repeat. See [radiometric derivation](sms-estimator.md).

Each CPU sample has a key made from seed, linear pixel and sample index. The SMS stream has its own constant tag. The framebuffer merges worker-local trial, residual, successful solve, retained root, visible and retry statistics. Retry histogram bin 16 means at least 16. Two-stage counters include preliminary solves. Rejected trials are trials minus successes. No geometry clamp is applied. Configuring a clamp is rejected. Counters are always collected. The example replay reconstructs a primary sample from its key and scene. It does not serialize every Newton step.

## Rough reflection, waves and glints

The rough and wave fixtures are dedicated suffix experiments. Set sms_only or filtered_pt. Their settings apply to the designated caster within this experiment. Ordinary rendering with SMS disabled sees a smooth metal. The wave changes one local slope by a sine at nine radians per world unit. The rough experiment draws isotropic Beckmann slopes with radius α√(−log(1−u)) and uniform azimuth. The sampled micro-normal stays fixed over all retries. Its density is D(m)|n·m| per solid angle. Changing from reflected direction to m contributes 4|a·m|. Combined with the microfacet BRDF times the outgoing cosine and divided by the proposal, the multiplier is F G₂ |a·m| / (|a·n| |n·m|). F is the constant mirror tint and G₂ uses the correlated Beckmann Smith approximation. Macro-surface tangent directions still define the endpoint area Jacobian. The filtered reference samples the same physical slopes independently of the emitter. No GGX SMS extension is assumed.

[Glints](../examples/glints.rs) is a separate sensor-side pinhole experiment. The frontoparallel unit mirror maps a square pixel footprint to plane area B by an affine transform. The emitter is visible only to reflected rays. The slope field is a procedural sine in each coordinate. A uniform box filter averages radiance over B. For plane coordinate p, reflect its camera ray about the normalized slope normal and intersect the light plane to obtain Y(p). Its derivative includes normalization, reflection and intersection distance. Solving Y(p)=y is the endpoint form of matching the half-vector slope. Each matched root contributes A_light / (B |det dY/dp|) times the reciprocal trial count for unit emission. The separate dense estimate tests whether each subpixel ray lands inside the light. Footprints use half-open bounds. No receiver cosine or caustic geometry term enters this sensor integral. This scalar experiment does not support arbitrary image normal maps, extra occluders, lens motion, filtering across adjacent pixels or SIMD.

## Commands

```powershell
$env:CARGO_TARGET_DIR="$PWD\target\engine"
cargo build --release --bin Render --examples
cargo test --release --lib --test transport --test partition -- --nocapture
$render="target/engine/release/Render.exe"
& $render scenes/sms/mirror.json --sms-mode combined --output combined.png
& $render scenes/sms/mirror.json --sms-mode filtered_pt --samples 512 --output filtered.png
& $render scenes/sms/mirror.json --sms-estimator unique --sms-trials 16 --sms-seed uniform --output unique.png
& $render scenes/sms/wave.json --sms-seed two_stage --output wave.png
& $render scenes/sms/slab.json --sms-mode sms_only --output slab.png
& target/engine/release/examples/transport.exe scenes/sms/mirror.json 24 8 101 2 target/raw.bin sms_only guided_mixture 0 204 3
& target/engine/release/examples/basins.exe
& target/engine/release/examples/glints.exe scenes/sms/glints.fixture
python benchmarks/transport.py target/engine/release/examples/transport.exe compare base
python benchmarks/transport.py target/engine/release/examples/transport.exe compare extra
python benchmarks/transport/report.py
```

The replay arguments after the filename are width, spp, seed, threads, raw destination, mode, guide, unique trials (0 selects the fixture default), pixel and sample. In replay mode no raw file is written. The batch script requires NumPy and Pillow. Run the scene and map generators in [the optics guide](lighting-sss-camera.md) to regenerate assets.

## Research and source map

The method is based on the [EPFL publication](https://rgl.epfl.ch/publications/Zeltner2020Specular), [paper and Algorithm 2](https://d38rqfq1h7iukm.cloudfront.net/media/papers/Zeltner2020Specular.pdf) and [Mitsuba reference revision 1f0e403](https://github.com/tizian/specular-manifold-sampling/tree/1f0e40342a8760450d5aa6202ea096feaa70256a). The Rust implementation runs independently.

| Reference component | Rust counterpart |
|---|---|
| manifold_ss.h and manifold_ss.cpp | Shape, Walk, Sms::estimate and Sms::visible |
| manifold_ms.h and manifold_ms.cpp | Walk::diff, linear, dense and two endpoint solves |
| manifold_glints.h and manifold_glints.cpp | Standalone glints example with an explicit pixel-to-light Jacobian |
| path_sms_ss, path_filtered_ss, path_sms_ms and path_filtered_ms | [Integrator](../src/integrator.rs) and object-ID suffix classifier |
| path_sms_teaser and results | [Generated fixtures](../tools/transport_scenes.py) and [measurements](transport-results.md) |
