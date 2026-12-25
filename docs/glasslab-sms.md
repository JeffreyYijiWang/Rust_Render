# Glass Lab · Specular manifold sampling

[Comparison slider](../benchmarks/glasslab-sms/site/index.html) · [Original GPU render and asset setup](optical.md)

The existing beauty render remains unchanged. The hybrid comparison separates out camera → diffuse tabletop → enter ball → leave same ball → rectangular light. The GPU excludes precisely that path class in the sms-base variant. It still traces everything else including glossy receiver paths, internal reflections and any paths through bottles or prisms. Do not add the SMS layer directly to an ordinary beauty render.

The Rust CPU pass identifies the named casters and receiver in the scene JSON. It verifies the vertex radii and derives an analytic sphere from each optical ball. For each visible receiver sample it samples every light for every ball. Conservation of the impact parameter identifies candidate branches in the plane of the sphere center and endpoints. The solver in src/sms/solver.rs refines the two positions with the half-vector constraint and computes the geometry Jacobian and Fresnel transmission. The mesh BVH checks visibility at both ends. This assumes solid, isolated spheres with no internal blockers. Smooth spheres differ slightly from the triangles used for normal path tracing.

The first comparison uses the original preview's indirect emitter limit on both estimators. The other comparison lifts it only for the SMS paths. Its extra brightness is a change of estimator settings. Neither comparison is a full arbitrary-mesh manifold solver. Both use the original 512 spp camera render settings plus 16 receiver samples per pixel for each of the 12 ball and light pairs. The two methods do different amounts of work.

## Recreate

Start with the original GlassLab render in benchmarks/optical and the current imported scene JSON. Run from the project root after setting up the Python and OIDN dependencies in [optical.md](optical.md).

```powershell
$env:CARGO_TARGET_DIR = "$PWD\target\engine"
cargo build --release --features gpu --example sms_figures
target/engine/release/examples/sms_figures.exe glasslab sms-base --width 1440 --spp 512 --out benchmarks/glasslab-sms
target/engine/release/examples/sms_figures.exe glasslab sms --width 1440 --threads 10 --spp 16 --out benchmarks/glasslab-sms
python tools/glasslab_sms.py
```

The gallery exporter adds the disjoint contributions in linear HDR before denoising or display conversion. Select Unfiltered to remove the denoiser from the comparison. The diagnostics file compares the sum removed from the GPU render to the sum computed from the matched SMS layer. No energy rescaling is applied.
