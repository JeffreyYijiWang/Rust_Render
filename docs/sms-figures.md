# Specular manifold sampling studies

The [1600 � 1600 shop study](shop-sms.md) adds a separate manifold solve and a comparison with light scattering inside the pedestal. The original wide gallery below retains its forward-traced caustics.

## Which program made each image?

The Rust executable built from [examples/sms_figures.rs](../examples/sms_figures.rs) renders every scene in this gallery. It uses the project's optics, geometry and normal-map code with specialized CPU routines for the figures. The authors' Mitsuba XML files supply scene definitions. The importer converts those files into JSON. Neither the renderer nor the publishing scripts invoke Mitsuba. The original scene assets include third-party geometry, textures and an HDR panorama.

| Original Rust output | Scene and variant | What the Rust code computes |
| --- | --- | --- |
| [Gaussian glass](../benchmarks/sms_figures/site/rust-6_sphere_sms-web-42.png) | `6_sphere_sms web` | Refraction through a glass surface with Gaussian slopes. The scene name comes from the imported XML. The selected variant uses forward light tracing. |
| [Smooth glass](../benchmarks/sms_figures/site/rust-8_sphere-angle-42.png) and [control](../benchmarks/sms_figures/site/rust-8_sphere-half-42.png) | `8_sphere angle` and `8_sphere half` | SMS using two different constraint equations. The angle image also appears as a filtered comparison in the Gaussian glass section. |
| [Gold](../benchmarks/sms_figures/site/rust-9_plane-web-42.png) and [wave glass](../benchmarks/sms_figures/site/rust-9_sphere-web-42.png) | `9_plane web` and `9_sphere web` | Gold reflects, glass refracts. The web variant generates caustics by [forward tracing](../examples/figures/plots.rs) from a sampled light via the surface to the floor. |
| [Convergence plots](../benchmarks/sms_figures/solutions.json) | `10_plane_notebook plot` | Rust solver visualizations using both the smooth and detailed inputs. |
| [Shop](../benchmarks/sms_figures/site/rust-13_scene-layers-42.png) | `13_scene layers` | [Rust mesh tracing](../examples/figures/shop.rs) with direct lighting, approximate glints and projected single- and double-event caustics. This is a partial implementation of the paper's methods. |

Python copies the original Rust PNGs and prepares display derivatives. The [source map](../benchmarks/sms_figures/site/sources.json) records the settings and SHA-256 of each original, plus its WebP derivatives and filter strengths. The diagnostic PNGs in the appendix are also direct Rust outputs. After building and importing as below, run `python tools/sms_replay.py` to render in a fresh temporary directory and check each original against the published package. Exact hashes are intended for the same build, assets and machine.

Open [the gallery](../benchmarks/sms_figures/site/index.html) locally. Publish the contents of [sms-web.zip](../benchmarks/sms_figures/sms-web.zip) together. The HTML uses relative paths and requires no server or external fonts. Full-size squares are 960 × 960, the shop is 960 × 470, and the three solver plots are 900 × 900. Use 480 CSS pixels per square for high-density screens. The technical appendix contains intentionally noisy 192 × 192 samples.

## Reproduce on Windows

Run from the repository root. The Python tools use NumPy, Pillow and OpenCV with OpenEXR enabled. The source ZIP is read from Downloads by default. Pass a different ZIP path as the first argument if needed.

```powershell
python tools/import_sms.py
```

This verifies the archive manifest and imports 10 XML definitions. Sources stay in target/sms-kit/SMS. The JSON files in scenes/sms_figures are versioned inputs for the opt-in example. The regular offline renderer keeps its own scene schema. Reimport after a cargo clean. The importer refuses to overwrite modified source files. Use separate output directories for runs you want to keep.

```powershell
$env:CARGO_TARGET_DIR = "$PWD\target\engine"
cargo build --release --example sms_figures
$run = "$env:CARGO_TARGET_DIR\release\examples\sms_figures.exe"
& $run 8_sphere angle --width 960 --spp 128
& $run 8_sphere half --width 960 --spp 128
foreach ($scene in '9_plane','9_sphere') {
    foreach ($variant in 'angle','two') {
        & $run $scene $variant --width 192 --spp 8 --cap 4096
    }
}
foreach ($variant in 'mnee','mnee-biased','half','angle','two','unique-half','unique-angle','unique-two') {
    & $run 6_sphere_sms $variant --width 192 --spp 8 --cap 4096
}
& $run 6_sphere_pt pt --width 192 --spp 8
& $run 10_plane_notebook plot --seed 0
& $run 13_scene layers --width 960 --spp 16 --grid 2048
& $run 13_scene_comparison_sms layers --width 480 --spp 4 --grid 512
& $run 13_scene_comparison_pt layers --width 480 --spp 4 --grid 512
```

For the complete published set use the following after building. The first four Python steps regenerate the images and tables. The last verifies the package and writes consolidated metadata.

```powershell
cargo test --example sms_figures --test sms_figures
cargo test
python tools/sms_publish.py final
python tools/sms_publish.py panels
python tools/sms_publish.py bench
python tools/sms_publish.py site
python tools/check_sms.py
```

## Results and limits

| Check | Status | Evidence |
| --- | --- | --- |
| Archive | Pass | Original check and comparison dry run completed. [Manifest](../scenes/sms_figures/manifest.json) includes XML hashes, plugin features and overrides. |
| Existing render | Pass for radiance and paths | Ring at width 120, 4 spp, seed 42, 8 threads, combined uniform, final argument 0. Before and after yielded 9,698 roots and 9,694 visible. SHA-256 E32B03BDB609D4473787E9390D05BAE1F432645B18B525914580CCCD682802F1 for both float buffers. |
| Timing regression | Inconclusive | One baseline took 60.66 ms. Initial retest took 115.32 ms. Seven repeats ranged from 54.08 to 74.96 ms with median 70.31 ms. The single earlier timing cannot establish a systematic slowdown. |
| Rust tests | Pass | 64 tests plus three example probes. The normally ignored Disney furnace test also passed separately in release mode. Clippy passed on the example and integration test with warnings denied. |
| 8 | Pass for local control | Mean linear RGB averaged across channels was 0.202958 for angle difference and 0.202972 for half vectors. The independent filtered forward reference was 0.201870. At 128 spp no retry cap was reached. Elapsed times were 169.79 and 102.36 seconds respectively under changing system load. |
| 9 | Partial | Both stages ran on plane and sphere. At 4,096 retries, zero cuts occurred for gold. Glass lost 129 and 117 contributions respectively. The glass means of 0.23115 and 0.24427 remain below the forward estimate of 0.29230. This discrepancy remains unresolved. |
| 6 | Partial | Both MNEE modes, three repeat estimators, three unique estimators and a cosine filtered PT control ran. The PT path filter covers the floor, one caster and area light. The control lacks the full upstream path integrator. |
| 10 | Pass for local visualization | The seed-35 camera pixel (201,271) gives (−2.94187,0,5.83677). 500 initial samples per map found 11 detailed roots and one smooth root. 1,000 offset samples produced 915 distinct first-stage directions. [World and UV coordinates](../benchmarks/sms_figures/solutions.json) allow comparisons independent of color. |
| 13 | Partial | All 173,504 triangles of the complete shop were rendered with split OBJ indices, interpolated normals and UVs, tangent frames and BVH visibility. All four layers are nonzero. The two 480 × 235 inputs use the same approximation. They cannot establish an SMS vs PT result. |
| Upstream numeric comparison | Untested | The matching Mitsuba fork was unavailable. No upstream pixels or timings are claimed. |

The repository was already modified at f661e6f37d45185fbc5335dfda334cb5fe21d0fb. Earlier individual local fixes could not all be attributed. The prior CPU renderer uses double precision, seeded sampling, existing scene acceleration, ring guidance and MIS. The suite uses eight Rayon workers and independent per-pixel seeds. It adds no GPU requirement. The ring retains its existing implementation and now shares angular math. The shop has its own triangle BVH.

## Reading the data

At 960 × 960 the Figure 8 mean absolute linear differences to the filtered forward image were 0.00462 for angle difference and 0.04434 for half vectors. Linear RMSE went the other way at 0.552 and 0.426. Rare high-intensity pixels matter here. The peak values were 519, 373 and 4.98 for angle, half and the filtered reference respectively. Clipping each linear channel to the display range before RMSE gives 0.0135 and 0.0887. The smoother appearance does not establish exact agreement in the brightest caustics.

[Fixed and timed measurements](../benchmarks/sms_figures/measurements.json) use 48 × 48, seeds 42–44 and 512 retries. Fixed runs use 2 spp. Timed runs calibrate whole samples to 0.65 seconds per render, accepting ±20% on the three-seed average. Timing excludes load and output. The mean is the average of linear RGB channels. Pixel variance averages the three-seed sample variance over channels and pixels. The reported standard error is for the image mean over the three seeds. These small trials are diagnostic. A retry cut sets the contribution to zero and biases the image. Low variance alone can hide missing energy.

[Run metadata](../benchmarks/sms_figures/runs.json) preserves branch, stage flag, seed, iterations, failures and timings. For analytical scenes the two flag denotes the smooth-offset solve followed by a detailed solve. The PT proposal is always cosine weighted. The raw EXRs, fixed sRGB PNGs and per-run JSON are local under benchmarks/sms_figures/{fixed,timed,panels,final}. Only the site and compact records are intended for distribution. The site applies an edge-preserving bilateral filter to the showcase previews only, then encodes WebP. It never normalizes each frame individually.

## Implementation notes

The angular residual uses observed minus predicted direction with a signed atan2 wrap in azimuth. The exact ±π ties retain the input sign. When x is zero and y is nonzero, the azimuth derivative remains −dx/y. Near the poles a common coordinate rotation keeps theta and phi regular. The local analytical derivative keeps that rotation fixed. The reverse Snell branch handles total internal reflection during iteration. Final directions and both visibility segments are checked before accepting a solution. The continuous fixture solver differentiates the illumination footprint on the receiver to estimate irradiance. Unique trials group directions by the source dot tolerance. Repeat estimates count failures and successful re-discovery.

The source reference is the [pinned repository](https://github.com/tizian/specular-manifold-sampling/tree/1f0e40342a8760450d5aa6202ea096feaa70256a/results). The test suite uses Rust's seeded RNG, a box pixel filter, bilinear linear-data slopes and global slope moments for the Gaussian offset. The fork's exact RNG, reconstruction filter, local LEAN filtering, spectral gold and full reflected-emitter paths are unverified or approximated. Figure 10 uses the exact grid endpoints and camera probe with a Rust light sample. The forward references use 12,288² stratified light/surface pairs, bilinear deposition, a small tent filter and 64 camera samples per pixel. They are independent visual checks for the restricted path classes.

The shop projects light flux from five spotlights and the interior point light. It separates single gold reflections and two glass refractions from direct and environment shading and approximate rough glints. It uses a simplified window, constant ambient term and screen-space filtering. Full multi-vertex mesh manifold walks, exact glint sampling, matched filtered teaser PT, indirect transport and upstream timeouts remain unsupported. Source mesh and texture credits are included in the website and in the supplied archive.
