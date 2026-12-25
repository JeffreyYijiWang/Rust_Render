# Disney reflective BRDF audit

[Before and after](../benchmarks/disney/comparison.png) · [Aligned reference](../benchmarks/disney/aligned.png) · [Local viewer](../benchmarks/disney/export/index.html) · [Lighting controls](../benchmarks/disney/lighting.png) · [Display controls](../benchmarks/disney/display.png)

## Verdicts

| Area | Result | Scope |
|---|---|---|
| Disney 2012 v3 evaluation | PASS | Eight frozen fixtures, 10,000 randomized pairs, 168 sets of slices |
| Sampling | PASS | Projected GGX, visible GGX, GTR1 and null events on the tested fixtures |
| Integrator | PASS | CPU reflection, direct lighting, path throughput and environment MIS for the probes below |
| Hardware parity | PASS | Eight directional fixtures on wgpu Vulkan, Vulkan query and Vulkan ray-tracing pipeline, RTX 4070 Laptop GPU, driver 610.74 |
| Exact paper image match | INCONCLUSIVE | The original lighting, display transform and numerical presets are unknown |
| MERL measurements | PASS for Figure 10 | [Follow-up comparison](merl-atlas.md#figure-10-verification) verified all 100 measured curves against the v3 PDF. |

The original primary highlight used the historical isotropic Smith remap. The grazing metal red channel went from 19.2890 to 32.8079. The first mismatch was in evaluation, before any sampling or display. Both Vulkan paths also reused the light-list offset for the triangle offset. On the normal fixture Vulkan returned (7.7413, 0.2196, 0) while wgpu returned (0.24192, 0.14642, 0.08276). Vulkan now indexes analytic lights at the end of the material buffer. The normal fixture agrees on all three backends. The shader and CPU still use the original 0.25 masking width for coat.

## Reference and scope

[Burley, Physically-Based Shading at Disney, v3](https://media.disneyanimation.com/uploads/production/publication_asset/48/asset/s2012_pbs_disney_brdf_notes_v3.pdf) through page 27, August 12 2014, SHA-256 4C703059F6563D57B7B3ED7BE055973B434B917C47D5DE816BBA63FC271E38A3. [WDAS BRDF Explorer](https://github.com/wdas/brdf/blob/main/src/brdfs/disney.brdf) SHA-256 0916B61A70BF50C3F719F52BD27C70592D9BA8E290491B210FE7A5EFBE4A7366. Pages 26–27 override the earlier masking advice. The Explorer's input monitor conversion is omitted for linear JSON. No transmission or physical subsurface scattering enters the oracle.

Starting HEAD f661e6f37d45185fbc5335dfda334cb5fe21d0fb. [Initial worktree](../benchmarks/disney/initial.txt) and [baseline](../benchmarks/disney/baseline.txt) preserve prior changes and 53 passing tests. Cargo package Render, default features empty, library render, glam 0.34.4 DVec3, f64, rand 0.10 StdRng. The main CLI still uses the original binary. Diagnostic commands are examples and integration tests.

The replay of pixel 118800, sample 0, seed 42, fired two rays and one shadow ray. [Before](../benchmarks/disney/pixel.json) and [after](../benchmarks/disney/pixel-after.json) give the same camera ray. The red radiance changed from 0.60794165 to 0.60818740. The grid uses the MIS renderer with an HDR environment. The packed backends explicitly reject HDR environment scenes, so device tests use an analytic light. The shared GLSL feeds both GLSL and build.rs-generated WGSL.

The CPU chain runs through parser::load_scene, MaterialConfig::Disney, Advanced::parse, Material::surface, Advanced::resolve, Surface::new, Surface::evaluate and Surface::sample. The BSDF returns raw f. integrator::trace_keyed computes V = −normalize(ray.direction), uses L toward the light and applies f × cosine / pdf once to continuous paths. Light sampling and MIS call evaluate for the same solid-angle PDF. Delta events use their own discrete weights. The standard renderer writes display output separately. Diagnostic PFM files bypass exposure, cosine, tone mapping and clamping.

## Numerical evidence

[Failing tests before repair](../benchmarks/disney/red.txt) · [Release observations and all batches](../benchmarks/disney/statistics.txt) · [Vulkan failure](../benchmarks/disney/devices-red.txt) · [Device rerun](../benchmarks/disney/devices.txt).

For tests/disney.rs::frozen the RGB columns give observed linear f, rounded for readability. The last column uses the unrounded supplied targets. The independent scalar implementation in examples/audit/oracle.rs must satisfy each target first. The test uses absolute + relative tolerances of 1e−10 + 1e−9 |target| on CPU and 2e−6 + 2e−4 |target| on device.

| Fixture | Previous max error | Corrected RGB sr⁻¹ | Corrected max error |
|---|---:|---|---:|
| normal | 3.72e−15 | .24191551350, .14642254764, .08276057041 | 3.72e−15 |
| coat | 4.86e−17 | .01710722810, .01710722810, .01710722810 | 3.82e−17 |
| ss | 1.50e−15 | .11936620732, .05968310366, .01989436789 | 1.50e−15 |
| smith | 13.51888 | 32.80790059833, 20.12016710190, 11.66167810428 | 4.69e−13 |
| mixed | .00039323 | .18297866460, .09307386655, .03313733452 | 2.47e−15 |
| rotated | .03739467 | .27591759222, .14705249253, .06114242608 | 3.97e−15 |
| sheen | .02627730 | .85500145046, .51293198150, .28488566886 | 3.66e−15 |
| retro | 4.61e−15 | .43176488718, .21588244359, .07196081453 | 4.61e−15 |

Random seed 20140812. Worst absolute errors for total, combined diffuse, sheen, primary and coat were 5.12e−13, 1.78e−15, 7.44e−15, 5.12e−13 and 3.22e−13 respectively. The worst parameters and directions are in statistics.txt. The zero PFM differences are after conversion to float32. The underlying f64 values differ slightly.

| Feature and pages | Rust symbol and test | Expected and observed | Status |
|---|---|---|---|
| Base color 12–15 | Advanced::resolve, parameters_and_masks | Linear .6,.3,.1 fixture, bilinear sRGB midpoint .10793025 | PASS |
| Subsurface 14–15 | Surface::evaluate, frozen ss | .625 C/π at normal incidence | PASS |
| Metallic 12–16 | Surface::evaluate, parameters_and_masks | At one, zero diffuse and sheen, nonzero coat | PASS |
| Specular 12–16 | Params::spec, frozen normal | Default .5 maps to F0=.04, C/π+.16/π | PASS |
| Specular tint 12–16 | Advanced::parse, aliases and mixed | Colored dielectric and black fallback, mixed error 2.47e−15 | FAIL → PASS for alias |
| Roughness 14–16 | Ndf::ggx, retro and projected | Squared before per-axis floor, retro error 4.61e−15 | PASS |
| Anisotropic 25–27 | Surface::evaluate, rotated and random_pairs | Matched primary widths, axes swap detected | FAIL → PASS |
| Sheen 26 | Surface::evaluate, disney_sheen_depends_on_light_angle_and_tint | Grazing opposite directions give 0.8⁵, same directions give zero | PASS for lobe |
| Sheen tint 26 | Advanced::resolve, aliases and random_pairs | Colored sheen, peak error 7.44e−15 | FAIL → PASS for alias |
| Clearcoat 16, 24 | Ndf::d, gtr1_limit and coat | Stable denominator and 1/π limit | FAIL → PASS |
| Clearcoat gloss 16, 24 | Ndf::coat, projected | .1 and .001 widths integrate to one | PASS |
| NDF and VNDF 24–26 | Ndf::pdf, Surface::sample, pdf_and_jacobian | Full mixture matches independent density to 1e−8 relative | PASS |
| Primary and coat visibility 26–27 | Surface::evaluate, frozen | No extra denominator, primary uncorrelated, coat fixed | FAIL → PASS |
| CPU direct, path, MIS 17–19 | trace_keyed, transport.py | 12 of 12 within five SE plus 3e−6 | PASS |
| wgpu compute | evalBR, device | 8 of 8 after removing remap, max absolute 6.34e−6 | PASS |
| Vulkan query | integrate.glsl, device | 8 of 8, max 6.34e−6 | FAIL → PASS |
| Vulkan pipeline | integrate.glsl, device | 8 of 8, max 6.34e−6 | FAIL → PASS |

The isolated mutations detected legacy masking on smith, mixed, rotated and sheen. Replacing LH with NL failed mixed, rotated and retro. Swapping widths failed mixed and rotated. Removing coat failed coat, mixed and rotated. Omitting the reflection Jacobian disagreed on 1,954 projected and 1,982 visible samples out of 2,048 attempts each. The production source never needs temporary mutation.

## Integration and sampling

The release furnace compares 16 batches of 8,192 attempts per method and material, 786,432 attempts in total, against independent 512² and 1024² midpoint integration. Seeds 311 through 326. The test counts rejected draws as zeros, checks eight elevation bins plus the null bin, and retraces the same random sequence through a parsed one-bounce scene. The acceptance band is five batch SE plus refinement change plus 1e−6. SE must stay below 1% of the mean. No tested integral exceeded one. This additive model has no general unit-energy guarantee.

| Red channel | Quadrature | Projected mean ± SE | Visible mean ± SE |
|---|---:|---:|---:|
| Plastic | .640241 | .640648 ± .000499 | .640877 ± .000458 |
| Anisotropic metal | .429427 | .431068 ± .001088 | .429136 ± .000554 |
| Clearcoat | .648780 | .649806 ± .000811 | .649617 ± .000762 |

Maximum quadrature refinement change was 1.79e−6. The projected normalization test integrates over log slope with 128² and 512² cells. Unequal-width GGX moved from 0.999999999959 to 0.9999999999998. [Separate environment measurements](../benchmarks/disney/white.json) use a constant linear EXR, 32² pixels and 128 spp each. Lambertian red was .600008 with MIS, .599638 direct and .600000 path for .6 albedo. Irradiance is π under unit radiance. There is no prefiltered IBL cache, roughness LOD or split-sum LUT in this path.

## Interpreting the sphere charts

![Correction](../benchmarks/disney/comparison.png)

[Full grid of spheres](../benchmarks/disney/sphere.png) · [Total](../benchmarks/disney/total.png) · [Diffuse](../benchmarks/disney/diffuse.png) · [Primary](../benchmarks/disney/primary.png) · [Sheen](../benchmarks/disney/sheen.png) · [Coat](../benchmarks/disney/coat.png) · [Slice landmarks](../benchmarks/disney/annotated.png) · [Roughness](../benchmarks/disney/roughness.png).

The prior 1600-pixel atlas and supplied chart were aligned by individual silhouettes with labels and background excluded. The supplied image shows richer reflected terrain. The local [512 × 256 studio map](../scenes/optics/maps/disney_studio.exr) has a stylized ground and softboxes. Its measured range was .0519244–132.6557. Rotating only the map by 90° moved the features with worst lookup error 2.19e−15 across 4,096 directions. The directional production and oracle images agreed at saved precision. A wider cap spread the highlight. The matte previews use 512 cosine samples and still show integration patterns. The charts also differ in tangent orientation and brightness. The earlier atlas uses a shoulder and square root, while the audit uses fixed sRGB. These observations cannot identify the paper's exact lighting or infer linear coefficients from screenshots.

Sheen follows (1−LH)⁵. A grazing camera alone does not guarantee a bright edge. Specular masking changed the **total** sheen-row result, while its isolated cloth lobe already matched the reference. Anisotropy and metal grazing highlights were the most conspicuous numerical fixes.

### Inventory

| Figures | Classification and material |
|---|---|
| 1, 6, 10, 11 | MERL 100 measured, unavailable locally |
| 2 | Explorer application, reference only |
| 3, 4, 7 | Red plastic and specular red plastic analytic proxies at 0°, 30°, 60°, 90°. Lambert control in tests |
| 5 | Measured alumina oxide, light red paint, gold paint, green latex, orange paint, yellow matte plastic unavailable |
| 8 | Lambert control, Disney local subsurface approximation. Historical Oren–Nayar and full Hanrahan–Krueger unavailable |
| 9, 18 | [Distribution plots](../benchmarks/disney/distributions.png) for GGX, Beckmann, Blinn and GTR. Measured chrome unavailable |
| 12 | Alternative masking comparison. Legacy Smith mutation only |
| 13 | Measured black, blue, green, pink2, red2 and white fabrics unavailable |
| 14, 15 | Color-changing paints 1–3, steel, white fabric and fruitwood-241 unavailable |
| 16, 17, 19 | 110 estimated chart presets, six red-dielectric roughnesses, eleven linear gold-to-blue-rubber blends |
| 20, 21 | Layer editor and production still outside the measurement suite |

The [MERL database](https://www.merl.com/brdf/) notes a parameterization change. The optional reader targets the classic 90 × 90 × 180 format, with square-root half-angle coordinates, folded azimuth, trilinear interpolation and RGB factors (1, 1.15, 1.66)/1500. [Classic reader for comparison](https://github.com/tkuri/brdf_merl/blob/master/BRDFRead.cpp). Cross-validation against a real database and its matching reference reader remains UNTESTED.

## Reproduction

PowerShell at the Cargo root. The local export is ignored by Git and can be regenerated. Open export/index.html and choose its containing folder for file access, or serve it on loopback. The viewer reads only selected PFM pairs. The 128² run covered all 168 cases at 2,708,830 valid angular coordinates per lobe, zero nonfinite samples, and zero maximum difference in the saved pairs. A 512² run is supported but would require roughly 9 GB for linear files alone. The small smoke run used 8². [Metrics](../benchmarks/disney/export/metrics.json) give RGB RMSE, maximum, radians and relative error with floor 1e−6.

~~~powershell
$env:CARGO_TARGET_DIR="$PWD\target\engine"
$env:CARGO_INCREMENTAL="0"
$env:CARGO_BUILD_JOBS="2"
$env:RAYON_NUM_THREADS="2"
cargo fmt --all -- --check
cargo check --offline
cargo test --offline
cargo clippy --offline --all-targets
cargo test --offline --example brdf_audit
cargo test --offline --release --test disney -- --include-ignored --nocapture
cargo test --offline --features gpu,vulkan --test disney device -- --ignored --nocapture
cargo build --offline --release --bin Render --example brdf_audit --example transport
$b="target/engine/release"
$r="benchmarks/disney"
& "$b/Render.exe" scenes/brdf/disney_grid.json --width 320 --height 320 --samples 32 --threads 8 --output "$r/after.png"
& "$b/Render.exe" scenes/brdf/disney_audit.json --threads 8 --output "$r/subject.png"
& "$b/examples/transport.exe" scenes/brdf/disney_grid.json 800 64 42 8 target/unused 0 0 0 118800 0
& "$b/examples/brdf_audit.exe" export --suite disney --size 8 --out target/d-smoke
& "$b/examples/brdf_audit.exe" compare --input target/d-smoke --reference oracle
& "$b/examples/brdf_audit.exe" export --scene scenes/final.json --all-materials --size 32 --out target/d-scene
& "$b/examples/brdf_audit.exe" export --suite disney --size 128 --out "$r/export"
& "$b/examples/brdf_audit.exe" compare --input "$r/export" --reference oracle
cargo run --offline --release --example disney_lights
python benchmarks/disney/transport.py "$b/examples/transport.exe"
python benchmarks/disney/report.py "$env:TEMP/codex-clipboard-74be70c9-e5d0-4aac-985e-024b615bae87.png"
python -m http.server 8794 --bind 127.0.0.1 --directory benchmarks/disney/export
~~~

The plotting utility uses NumPy, OpenCV, Pillow and Matplotlib. Omit the optional chart argument when the original clipboard file is absent. Add --merl DIR for classic .binary files. Set --u and --v for texture probes. All native object materials are named references. The [final scene inventory](../benchmarks/disney/scene.json) identifies 401 finite closures and 61 unsupported scatterers. The loader does not define inline object materials. The local path sky and legacy input/output behavior are preserved.

The reflective type remains disney. Use geometry = "disney_legacy" to reproduce the old masking on the same grid. disney_bsdf retains its separate transmission and dielectric rules. Default RGB is .6 gray, roughness, specular and sheen tint default to .5, gloss to 1, other reference scalars to zero. Coefficients including specular are restricted to [0,1]. The names baseColor, specularTint, sheenTint and clearcoatGloss alias their snake_case spellings. Explicit sRGB image decoding happens before bilinear interpolation. Inputs must be finite and directions must be above both normals. Exact tangency and zero directions return zero. The scene format provides no imported UV tangent or handedness attribute. The renderer projects a stable tangent, applies tangent_rotation, and keeps geometric and mapped shading normals separate. Imported mesh-tangent parity remains UNTESTED.

All rendering comparisons use unclamped linear transport. No denoiser or GI postprocessing was added. The isolated directional sphere controls are deterministic evaluations. The stochastic chart uses the actual JSON loader, seed 42 and the existing studio. The [small mixed scene](../scenes/brdf/disney_audit.json) adds rectangular lights and rotates the map 35°. Per-light GI, denoising and clamp ablations beyond these controls remain UNTESTED. The hardware verdict covers the reported direct fixtures only, not arbitrary textures, extended BSDFs or all device samplers.
