# Rust Ray Tracer

A Rust path tracer with JSON scenes, CPU tile scheduling, wgpu compute, Vulkan ray tracing and an interactive progressive viewer.

[Final renders](#final-renders) · [Live preview](#live-preview) · [Performance](#measured-speedup) · [Architecture](#renderer-states) · [Build and run](#offline-and-interactive-rendering) · [Full render index](docs/render-index.md)

[![Glass Lab with matched sphere caustics](benchmarks/glasslab-sms/site/matched-denoised.png)](benchmarks/glasslab-sms/site/matched-denoised.png)

## Final renders

Choose a thumbnail to open the full PNG. For interactive comparisons, open the linked HTML files from a local checkout. The [image index](docs/render-index.md) also lists diagnostic passes, references and convergence tests.

### Book scenes and PPM conversions

| Final preview | Final scene |
|---|---|
| [![Final preview](docs/showcase/final_preview.png)](docs/showcase/final_preview.png) | [![Final scene preview](docs/showcase/final_scene_preview.png)](docs/showcase/final_scene_preview.png) |
|8400 × 800 | 1200 × 675 | |

### Glass and light

| | | |
|---|---|---|
|[![Glass Lab](docs/showcase/thumbs/optical-site-glasslab-denoised.jpg)](benchmarks/optical/site/glasslab-denoised.png)<br>Glass Lab|[![Bicycle](docs/showcase/thumbs/optical-site-bicycle-denoised.jpg)](benchmarks/optical/site/bicycle-denoised.png)<br>Bicycle|[![Glass Lab, unfiltered](docs/showcase/thumbs/optical-site-glasslab-raw.jpg)](benchmarks/optical/site/glasslab-raw.png)<br>Glass Lab, unfiltered|

### Glass Lab comparison

| | | |
|---|---|---|
|[![Path tracing](docs/showcase/thumbs/glasslab-sms-site-pt-denoised.jpg)](benchmarks/glasslab-sms/site/pt-denoised.png)<br>Path tracing|[![Matched SMS](docs/showcase/thumbs/glasslab-sms-site-matched-denoised.jpg)](benchmarks/glasslab-sms/site/matched-denoised.png)<br>Matched SMS|[![Unclamped SMS](docs/showcase/thumbs/glasslab-sms-site-full-denoised.jpg)](benchmarks/glasslab-sms/site/full-denoised.png)<br>Unclamped SMS|

[Compare the raw and denoised frames](benchmarks/glasslab-sms/site/index.html) · [Bicycle without denoising](benchmarks/optical/site/bicycle-raw.png) · [Method](docs/glasslab-sms.md)

SMS handles the tabletop caustics through four glass balls. The matched version retains the original light limit. Unclamping also changes the brightness.

### Portraits and interiors

| | 
|---|
|[![Veach room](docs/showcase/thumbs/rooms-site-veach-bidir.jpg)](benchmarks/rooms/site/veach-bidir.png)<br>Veach room|
[![Water caustic](docs/showcase/thumbs/rooms-site-water-caustic.jpg)](benchmarks/rooms/site/water-caustic.png)<br>Water caustic|

[Reference slider](benchmarks/rooms/site/index.html) · [Scene details](docs/rooms.md). Both interiors use 50 camera samples per pixel and forward photon tracing.

### Surface studies

| | | |
|---|---|---|
|[![Teapot](docs/showcase/thumbs/studies-site-teapot.jpg)](benchmarks/studies/site/teapot.png)<br>Teapot|[![Material test ball](docs/showcase/thumbs/studies-site-testball.jpg)](benchmarks/studies/site/testball.png)<br>Material test ball|[![Shoes](docs/showcase/thumbs/studies-site-shoes.jpg)](benchmarks/studies/site/shoes.png)<br>Shoes|
|[![Slab](docs/showcase/thumbs/studies-site-slab.jpg)](benchmarks/studies/site/slab.png)<br>Slab|[![Curved surface](docs/showcase/thumbs/studies-site-curved.jpg)](benchmarks/studies/site/curved.png)<br>Curved surface|[![Water](docs/showcase/thumbs/studies-site-water.jpg)](benchmarks/studies/site/water.png)<br>Water|
|[![Kettle](docs/showcase/thumbs/studies-site-kettle.jpg)](benchmarks/studies/site/kettle.png)<br>Kettle|||

[Study settings and asset import](docs/surface-studies.md) · [Local gallery](benchmarks/studies/site/index.html)

### Shop window � SMS at 1600 � 1600

[![Shop window with gold and glass caustics](docs/showcase/shop/beauty.jpg)](docs/showcase/shop/beauty.png)

The square view keeps the original horizontal field of view and shows more of the shop above and below the shoes. The Rust camera pass uses 200 samples per pixel and a maximum of 50 interactions. Select a layer to open the full PNG.

| Ordinary lighting | Approximate glints |
|---|---|
| [![Ordinary lighting](docs/showcase/shop/ordinary.jpg)](docs/showcase/shop/ordinary.png) | [![Glints](docs/showcase/shop/glints.jpg)](docs/showcase/shop/glints.png) |
| **Single reflection � gold** | **Two refractions � glass** |
| [![Gold caustics](docs/showcase/shop/single.jpg)](docs/showcase/shop/single.png) | [![Glass caustics](docs/showcase/shop/multi.jpg)](docs/showcase/shop/multi.png) |

The caustic layers use a seeded specular manifold solver with 1,536 � 1,536 launch directions per light. Each layer is added in linear RGB before display encoding. [Render settings](docs/showcase/shop/settings.json) � [Solver and reproduction](docs/shop-sms.md) � [Earlier wide render with forward tracing](benchmarks/sms_figures/site/rust-13_scene-layers-42.png)

#### Inside the glass pedestal

[![Clear glass and scattering glass at the same exposure](docs/showcase/shop/pedestal.png)](docs/showcase/shop/volume/beauty.png)

Left shows the clear pedestal. Right shows the same light scattering within the glass wall. The second render uses an assumed scattering coefficient of 0.06 per scene unit. The camera and transmitted caustics both account for the loss of unscattered light.

[Full frame](docs/showcase/shop/volume/beauty.png) � [Scattering only](docs/showcase/shop/volume/scatter.png) � [Ordinary](docs/showcase/shop/volume/ordinary.png) � [Glints](docs/showcase/shop/volume/glints.png) � [Gold](docs/showcase/shop/volume/single.png) � [Glass](docs/showcase/shop/volume/multi.png) � [How it works](docs/shop-sms.md#light-inside-the-center-pedestal)

### Specular paths and glints

| | | |
|---|---|---|
|[![Gaussian glass, forward tracing](docs/showcase/thumbs/sms_figures-site-rust-6_sphere_sms-web-42.jpg)](benchmarks/sms_figures/site/rust-6_sphere_sms-web-42.png)<br>Gaussian glass, forward tracing|[![Smooth glass, angle SMS](docs/showcase/thumbs/sms_figures-site-rust-8_sphere-angle-42.jpg)](benchmarks/sms_figures/site/rust-8_sphere-angle-42.png)<br>Smooth glass, angle SMS|[![Half-vector control](docs/showcase/thumbs/sms_figures-site-rust-8_sphere-half-42.jpg)](benchmarks/sms_figures/site/rust-8_sphere-half-42.png)<br>Half-vector control|
|[![Gold, forward tracing](docs/showcase/thumbs/sms_figures-site-rust-9_plane-web-42.jpg)](benchmarks/sms_figures/site/rust-9_plane-web-42.png)<br>Gold, forward tracing|[![Wave glass, forward tracing](docs/showcase/thumbs/sms_figures-site-rust-9_sphere-web-42.jpg)](benchmarks/sms_figures/site/rust-9_sphere-web-42.png)<br>Wave glass, forward tracing|[![Shop window, layered approximation](docs/showcase/thumbs/sms_figures-site-rust-13_scene-layers-42.jpg)](benchmarks/sms_figures/site/rust-13_scene-layers-42.png)<br>Shop window, layered approximation|

### Ring and transport

| | | |
|---|---|---|
|[![Ring caustic](docs/showcase/thumbs/benchmarks-ring-ring.jpg)](benchmarks/ring/ring.png)<br>Ring caustic|[![Stationary paths](docs/showcase/thumbs/benchmarks-ring-paths.jpg)](benchmarks/ring/paths.png)<br>Stationary paths|[![Solver basins](docs/showcase/thumbs/benchmarks-ring-basins.jpg)](benchmarks/ring/basins.png)<br>Solver basins|

[Figure methods](docs/sms-figures.md) · [Ring experiment](docs/sms-ring.md) · [Paper comparison](benchmarks/ring/comparison.png)

### Measured and analytic materials

| | | |
|---|---|---|
|[![MERL 100 spheres](docs/showcase/thumbs/disney-merl-merl-spheres.jpg)](benchmarks/disney/merl/merl-spheres.png)<br>MERL 100 spheres|[![MERL 100 slices](docs/showcase/thumbs/disney-merl-merl-slices.jpg)](benchmarks/disney/merl/merl-slices.png)<br>MERL 100 slices|[![Disney in outdoor light](docs/showcase/thumbs/disney-merl-disney.jpg)](benchmarks/disney/merl/disney.png)<br>Disney in outdoor light|
|[![Fabric spheres](docs/showcase/thumbs/disney-merl-fabric-spheres.jpg)](benchmarks/disney/merl/fabric-spheres.png)<br>Fabric spheres|[![Fabric slices](docs/showcase/thumbs/disney-merl-fabric-slices.jpg)](benchmarks/disney/merl/fabric-slices.png)<br>Fabric slices|[![Roughness sweep](docs/showcase/thumbs/disney-merl-roughness-total.jpg)](benchmarks/disney/merl/roughness-total.png)<br>Roughness sweep|

### Shading controls

| | | |
|---|---|---|
|[![Disney parameter grid](docs/showcase/thumbs/images-brdf-disney_grid_1600.jpg)](benchmarks/images/brdf/disney_grid_1600.png)<br>Disney parameter grid|[![Sheen and tint](docs/showcase/thumbs/images-brdf-sheen_study.jpg)](benchmarks/images/brdf/sheen_study.png)<br>Sheen and tint|[![Material comparison](docs/showcase/thumbs/images-brdf-comparison.jpg)](benchmarks/images/brdf/comparison.png)<br>Material comparison|
|[![Anisotropy](docs/showcase/thumbs/images-brdf-anisotropic_grid.jpg)](benchmarks/images/brdf/anisotropic_grid.png)<br>Anisotropy|[![Clearcoat](docs/showcase/thumbs/images-brdf-clearcoat_grid.jpg)](benchmarks/images/brdf/clearcoat_grid.png)<br>Clearcoat|[![Fresnel](docs/showcase/thumbs/images-brdf-fresnel_grid.jpg)](benchmarks/images/brdf/fresnel_grid.png)<br>Fresnel|
|[![Metallicity](docs/showcase/thumbs/images-brdf-metallic_grid.jpg)](benchmarks/images/brdf/metallic_grid.png)<br>Metallicity|[![Roughness](docs/showcase/thumbs/images-brdf-roughness_grid.jpg)](benchmarks/images/brdf/roughness_grid.png)<br>Roughness|[![Local subsurface](docs/showcase/thumbs/images-brdf-subsurface_grid.jpg)](benchmarks/images/brdf/subsurface_grid.png)<br>Local subsurface|
|[![Transmission](docs/showcase/thumbs/images-brdf-transmission_grid.jpg)](benchmarks/images/brdf/transmission_grid.png)<br>Transmission|[![Volume scattering](docs/showcase/thumbs/images-brdf-volume_scattering.jpg)](benchmarks/images/brdf/volume_scattering.png)<br>Volume scattering|[![Parameter maps](docs/showcase/thumbs/images-brdf-mapped.jpg)](benchmarks/images/brdf/mapped.png)<br>Parameter maps|

### Lighting and optics

| | | |
|---|---|---|
|[![Diffusion and focus](docs/showcase/thumbs/benchmarks-transport-portrait.jpg)](benchmarks/transport/portrait.png)<br>Diffusion and focus|[![Studio lighting](docs/showcase/thumbs/benchmarks-transport-studio.jpg)](benchmarks/transport/studio.png)<br>Studio lighting|[![Glints](docs/showcase/thumbs/benchmarks-transport-glints-128.jpg)](benchmarks/transport/glints-128.png)<br>Glints|

## Live preview

[![Center-out progressive rendering in the material lab](docs/showcase/preview-small.gif)](docs/showcase/preview.gif)

[Full 1600 × 1600 GIF](docs/showcase/preview.gif) · [Frame timings](docs/showcase/frames.csv) · [Recorder source](examples/record_preview.rs)

The 30-second loop follows 45 frame updates from the CPU preview engine. Center-out tiles fill the view, then increasing batches refine the material gallery to 32 spp at depth 10. The readout reports capture time including PNG writes and mean samples across the frame. Playback compresses 116 seconds and holds the last frame for three seconds. The recorder runs headlessly and captures the framebuffer before window presentation. It adds the labels during GIF encoding.

### Try the viewer

~~~powershell
cargo run --release --features preview,gpu,vulkan -- scenes/transport.json --interactive --backend hybrid --watch --samples 256 --output snapshot.png
~~~

| Try this | What to watch |
|---|---|
| Move with WASD, right-drag, then stop | The moving view uses reduced resolution and depth. Refinement resumes after 200 ms by default. |
| Alt + left drag, wheel, Home | Orbit the target, change movement speed, then restore the original camera. |
| Use brackets, comma and period | Adjust defocus and focus distance. Try [the lens scene](scenes/depth_of_field.json). |
| Press B, N, H, J or M | Switch between the original integrator, normals, albedo, depth and power MIS. |
| Press T, G, Z, X or I | Change tone mapping, display transfer, exposure or invalid-color highlighting. |
| Press 1 through 6 | Select sequential, Rayon, Crossbeam, hybrid CPU, wgpu or Vulkan on supported hardware. |
| Press Space, R, P or Tab | Pause, restart accumulation, save the current image or toggle statistics. |
| Edit the JSON and save, or press L | Reload the scene. A failed reload keeps the last valid scene. |
| Ctrl + click a sphere in [the material gallery](scenes/brdf/material_gallery.json), then C, Y and Page Up | Duplicate the selected material, choose a property and increase it. V applies a preset and O saves an edited scene. |

![Transport scene and preview buffers](docs/showcase/viewer.png)

In the sample-count view, lighter pixels received more samples. The variation view displays the standard deviation of sampled luminance. Reproduce these CPU views with `--adaptive --min-samples 4 --debug-view samples` or `--debug-view variance`.

![Tone mapping and exposure examples](docs/showcase/display.png)

![Lens, texture, light, medium and glass examples](docs/showcase/scenes.png)

[Controls](docs/camera-controls.md) · [Checkpoints and resume](docs/progressive-rendering.md) · [Adaptive sampling](docs/adaptive-sampling.md) · [Camera, HDR lighting and diffusion](docs/lighting-sss-camera.md)

### Record a scene

Use a new capture directory for each run. The Python tools use Pillow 10.1 or later and Matplotlib for charts. The standard renderer needs neither Python package.

~~~powershell
cargo run --release --example record_preview -- scenes/brdf/material_gallery.json --width 1600 --height 1600 --backend hybrid --tile-order center-out --increasing --batch-size 16 --samples 32 --depth 10 --output target/film
python tools/preview_gif.py target/film target/film.gif --title "MATERIAL LAB"
python tools/preview_gif.py target/film target/thumbnail.gif 480 --title "MATERIAL LAB"
cargo build --release --bin Render
python tools/feature_plates.py target/release/Render.exe
~~~

## Measured speedup

![Render time and relative speed across seven backends](docs/showcase/speed.png)

| Backend | Median seconds | Range in seconds | Speedup |
|---|---:|---:|---:|
| Sequential | 10.817 | 10.740–11.644 | 1.00× |
| Rayon | 1.894 | 1.875–1.913 | 5.71× |
| Crossbeam | 2.200 | 2.010–2.249 | 4.92× |
| Hybrid CPU | 2.146 | 1.859–2.245 | 5.04× |
| wgpu compute | 2.080 | 2.003–2.085 | 5.20× |
| Vulkan query | 1.332 | 1.231–1.460 | 8.12× |
| Vulkan pipeline | 1.416 | 1.277–1.531 | 7.64× |

[Raw timings](docs/showcase/speed.csv) · [Benchmark script](tools/render_diagnostics.py) · [Scene](scenes/transport.json)

The fastest median came from Vulkan queries. The Vulkan ranges overlap. Rayon had the lowest CPU median. Results apply to this workload on Windows with a Core i9-13900H, 20 logical workers and an RTX 4070 Laptop GPU. Hybrid uses Rayon workers with a Crossbeam results channel.

Each release backend ran once for warm-up and three times for measurement in alternating order. Each process traced 3,145,728 primary samples at 384 × 256, 32 spp, depth 12, MIS and seed 42. Speedup divides sequential median execution time by backend median execution time. This compares current implementations on one revision. Device setup, shader preparation, dispatch and readback count toward execution time. JSON loading, CPU world construction and PNG encoding are outside that timer. Device dispatch alone is recorded separately in the CSV. Interactive frame rates can differ because the viewer can reuse device resources.

~~~powershell
cargo build --release --features gpu,preview,vulkan --bin Render
python tools/render_diagnostics.py target/release/Render.exe
python tools/render_diagnostics.py --plot
~~~

## Renderer states

[Architecture and data flow](docs/architecture.md) · [Scene loader](src/parser.rs) · [Offline dispatch](src/dispatch.rs) · [Viewer coordinator](src/viewer.rs)

```mermaid
stateDiagram-v2
    [*] --> Load
    Load --> Offline : scene and output
    Load --> Viewer : interactive
    Load --> Benchmark : benchmark flags
    Benchmark --> [*] : report
    Offline --> Save : target reached
    Save --> [*]
    state Viewer {
        [*] --> Refining
        Refining --> Refining : accumulate next batch
        Refining --> Ready : sample target reached
        Refining --> Paused : Space
        Paused --> Refining : Space
        Ready --> Motion : camera input
        Refining --> Motion : camera input
        Motion --> Motion : reduced resolution and depth
        Motion --> Refining : idle threshold
        Ready --> Restart : edit or reset
        Refining --> Restart : backend or scene change
        Restart --> Refining : discard stale frames
    }
    Viewer --> [*] : close
```

The viewer assigns each camera or scene revision an epoch. A worker publishes only frames matching the active epoch. Exposure adjustments reuse the accumulated image. Saving a snapshot leaves the viewer open.

## Material lab

![Studio material gallery at 512 samples per pixel](benchmarks/images/brdf/gallery-compute.png)

The [studio gallery](scenes/brdf/material_gallery.json) shows automotive paint, velvet and glass across the top, brushed aluminum, ceramic and glossy plastic in the middle, and gold, copper and silver below. The renderer produced this image with wgpu on an RTX 4070 Laptop GPU.

| Material | CPU | wgpu and Vulkan | Main controls |
|---|---|---|---|
| lambertian | Yes | Yes | albedo, texture |
| phong, blinn_phong | Yes | Yes | normalized, shininess, kd, ks, ka |
| pbr | Yes | Yes | base_color, metallic, roughness, distribution, fresnel, geometry |
| disney | Yes | Yes | anisotropic, sheen, tint, clearcoat, local subsurface |
| disney_bsdf | Yes | Yes | ior, specular_transmission, diffuse_transmission, thin |
| Existing metal, dielectric, diffuse_light and constant_medium | Yes | Supported device subset | Original book parameters |
| Advanced named parameter maps, HDR environment, BRDF debug views | Yes | CPU required | [Map and color conventions](docs/shading/introduction.md) |

```powershell
$env:CARGO_TARGET_DIR = "$PWD\target\engine"
cargo run --release -- scenes/brdf/comparison.json --preview --output comparison.png
cargo run --release -- scenes/brdf/studio_lighting.json --material pbr --roughness 0.35 --metallic 0.7 --output pbr.png
cargo run --release -- scenes/brdf/studio_lighting.json --compare-materials --preview --output target/models
cargo run --release --features preview -- scenes/brdf/material_gallery.json --interactive --watch --output gallery.png
cargo run --release --features gpu -- scenes/brdf/roughness_grid.json --backend gpu --output grid.png
cargo test --release --test brdf -- --nocapture
cargo bench --bench brdf --bench material_sampling --bench microfacet
```

Material overrides affect every use of the named material. The default target is subject. Supply --material-target NAME to choose a different one. In the Pixels preview, Ctrl + left click picks a top-level object. Press C to duplicate its material, Y to move through properties, Page Up or Page Down to adjust, V for a preset and O to save a sibling .edited.json file. For dropdowns and color controls open [the companion HTML editor](tools/material-editor.html) locally in Edge or Chrome and use --watch.

See [shading theory and implementation](docs/shading/introduction.md), [comparison scenes and controls](docs/shading/material-comparison.md) and [measured results](docs/shading/validation.md).

## Offline and interactive rendering

**The regular build stays offline.** Run `cargo build --release` and pass the scene and destination to the executable. `--preview` remains the fast offline preset. Only `--interactive` or its alias `--viewer` opens a window. If another render is active, set the separate target directory below and choose a new output filename.

```powershell
$env:CARGO_TARGET_DIR = "$PWD\target\engine"
cargo run --release -- scenes/final.json offline.png
cargo run --release --features gpu -- scenes/final.json --backend gpu --output compute-final.png
cargo run --release --features preview -- scenes/transport.json --interactive --backend hybrid --output snapshot.png
cargo run --release --features preview,gpu -- scenes/transport.json --interactive --backend gpu --continuous
```

Rust controls device selection, buffers and dispatch. The wgpu backend runs a WGSL compute invocation per pixel, organized into parallel workgroups. Vulkan uses hardware ray queries or an RT pipeline. CPU thread counts do not set GPU parallelism. Use `--workgroup-size 8x8` for compute and `--batch-size` to control samples per dispatch.

Move with WASD and Q/E, right-drag to look around, press Space to pause, P to save, L to reload, Tab for statistics and Esc to exit. Use `--watch` for automatic reloads. Exposure, tone mapping and gamma operate on averaged linear radiance. Motion temporarily lowers resolution and depth. Rendering refines after 200 ms of inactivity by default.

See [preview installation and JSON settings](docs/interactive-preview.md), [controls](docs/camera-controls.md), [checkpoint and resume commands](docs/progressive-rendering.md), [accumulation](docs/accumulation.md), [adaptive sampling](docs/adaptive-sampling.md), [scheduling](docs/render-scheduling.md) and [preview measurements](docs/preview-performance.md).

## Rendering engine

The command line accepts the original scene and destination pair. Run builds in a separate target directory when another render is active. Pick a different destination for every concurrent render.

```powershell
$env:CARGO_TARGET_DIR = "$PWD\target\engine"
cargo build --release
cargo test --all-targets
cargo run --release -- scenes/transport.json --backend hybrid --threads 4 --tile-size 16 --acceleration sah --integrator mis --preview --progress --stats --output test.png
cargo run --release -- scenes/transport.json reference.ppm --backend sequential --acceleration none --samples 4
cargo run --release -- scenes/cornell_glass_preview.json --backend crossbeam --threads 4 --progressive --checkpoint --batch-size 4 --output room.png
cargo run --release --features gpu,vulkan -- --gpu-info
cargo run --release --features gpu,vulkan -- scenes/transport.json --backend gpu --gpu 0 --workgroup-size 8x8 --preview --output compute.png
cargo run --release --features vulkan -- scenes/transport.json --backend vulkan-rt --rt-mode query --preview --output query.png
cargo run --release --features vulkan -- scenes/transport.json --backend vulkan-rt --rt-mode pipeline --preview --output pipeline.png
cargo run --release --features gpu,vulkan -- scenes/transport.json --width 96 --samples 4 --benchmark-all
cargo run --release --features viewer -- scenes/transport.json --preview --backend hybrid --viewer --output saved.png
```

Linux builds use the same Cargo commands. Set `export CARGO_TARGET_DIR="$PWD/target/engine"` in Bash. Install Rust 1.88 or newer, a C linker and pkg-config. For Vulkan install a compatible driver, Vulkan loader and SDK including `glslc` on PATH. On Windows use the MSVC toolchain and LunarG Vulkan SDK. On Linux the optional viewer also requires working X11 or Wayland development libraries. The CPU build needs no graphics SDK.

| Backend | Select with | Interface | Limits |
|---|---|---|---|
| Serial CPU | sequential | f64 reference | One worker |
| Rayon | rayon | f64 work stealing | Default |
| Crossbeam | crossbeam | Scoped CPU workers and bounded channels | Per-wave worker creation |
| Hybrid | hybrid | Rayon compute and Crossbeam results | Coordinator drains completed tiles |
| Compute | gpu | Optional gpu feature, WGSL, f32 | See [compute coverage](docs/gpu-compute.md) |
| Vulkan | vulkan-rt | Optional vulkan feature, ash, f32 | [Query and pipeline limits](docs/vulkan-ray-tracing.md) |

Use `--backend auto` for explicit capability-based selection. Use `--allow-fallback` to permit CPU recovery after an explicit device request. The CLI prints the reason for a fallback. Use `--help` for all options. See [architecture](docs/architecture.md), [JSON settings](docs/scene-format.md), [CPU scheduling](docs/cpu-parallelization.md), [transport](docs/sampling.md), [validation gallery](docs/rendering-gallery.md) and [performance](docs/performance.md).

The book scenes follow [Ray Tracing in One Weekend](https://raytracing.github.io/books/RayTracingInOneWeekend.html), [The Next Week](https://raytracing.github.io/books/RayTracingTheNextWeek.html) and [The Rest of Your Life](https://raytracing.github.io/books/RayTracingTheRestOfYourLife.html).

## Benchmark CPU scaling

Use a release build and close other CPU-intensive jobs. Start with a preview scene. A benchmark renders the complete scene once per worker count for warm-up and again for each measured round.

```powershell
cargo run --release -- --bench scenes/final_preview.json 1,2,4,6,8,12,14,16,20 3
```

The arguments after `--bench` are the scene, an optional comma-separated list of Rayon worker counts, an optional number of measured rounds (default 3) and an optional new output directory. The default location is a timestamped folder in `captures/`. The default worker counts include one and the available logical CPU count. A one-worker Rayon baseline is always included. To check out a different workload, run the same command with `scenes/cornell_glass_preview.json`.

- Open `report.html` locally to compare speedup, median wall time, minimum and maximum time, efficiency and throughput. The chart needs no server.
- Import `trials.csv` into a spreadsheet for individual measurements. Use `summary.csv` for one row per thread count.
- Each timed trial renders to a reusable memory buffer, including PPM encoding. Startup, scene loading, BVH construction, thread pool creation, progress output, image verification and disk writes are excluded. All trials must match the warm-up reference byte for byte.
- Primary sample throughput is width × height × samples per pixel divided by elapsed seconds. It excludes secondary rays from the count. Efficiency is speedup divided by worker count, expressed as a percentage. It does not measure CPU utilization.

For comparisons across revisions, keep the scene file, power mode, thread list and hardware fixed. Repeat with more rounds if the timing ranges overlap. The scaling command measures parallel rows. Use --benchmark-all to compare tile schedulers. The operating system schedules the workers across cores. Use a sampling profiler to investigate the cause of a slowdown.

### CPU profiling on Windows

Build an optimized binary with debug information for symbol lookup. Keep the PDB beside the executable.

```powershell
cargo build --profile profiling
.\target\profiling\Render.exe scenes/cornell_glass_preview.json target/profile.ppm
```

In Windows Performance Recorder, select CPU Usage, start recording just before running the executable and stop after it exits. In Windows Performance Analyzer, open the trace and select **Computation → CPU Usage (Sampled)**. Filter to `Render.exe`, load symbols and group by process, thread and stack. Check whether time is spent tracing intersections, sampling materials, encoding pixels or waiting between batches. For wait analysis use **CPU Usage (Precise)**. Keep profiling separate from the timing trials. See [Microsoft's WPR and WPA guide](https://learn.microsoft.com/en-us/troubleshoot/windows-server/support-tools/support-tools-xperf-wpa-wpr).

## The Rest of Your Life

Try the glass preview first. The full scene traces 360 million primary rays before counting bounces.

```powershell
cargo run --release -- scenes/cornell_glass_preview.json glass-preview.ppm
cargo run --release -- scenes/cornell_glass_final.json glass-final.ppm
```

All files below live in `scenes/`. The preview is 320 x 320. The other scenes are 600 x 600 with a maximum depth of 50.

| JSON file | Samples per pixel | What changes |
| --- | ---: | --- |
| `cornell_random.json` | 64 | Independent random pixel samples |
| `cornell_stratified.json` | 64 | One jittered sample per cell in an 8 x 8 grid |
| `cornell_uniform.json` | 1,000 | Uniform hemisphere directions with cosine weighting |
| `cornell_cosine.json` | 1,000 | Cosine-weighted directions and downward emission |
| `cornell_light_two_sided.json` | 10 | Direct sampling with a panel that also illuminates the ceiling |
| `cornell_light_only.json` | 10 | Direct sampling with a downward-facing panel |
| `cornell_mixture.json` | 10 | Equal probability of sampling the material or the light |
| `cornell_aluminum.json` | 1,000 | A reflective tall block |
| `cornell_glass_light.json` | 1,000 | Glass sphere, with the ceiling light as the sampling target |
| `cornell_glass_sphere.json` | 1,000 | Glass sphere as the sampling target |
| `cornell_glass_final.json` | 1,000 | Both the glass sphere and the light as targets |
| `cornell_glass_preview.json` | 64 | Faster preview of the same final scene |

### Choosing where to send rays

These fields go inside `camera`.

```json
{
  "stratified": true,
  "sampling": "mixture",
  "importance": ["light", "glass"]
}
```

- `stratified` defaults to `false`. When enabled, equal-area cells cover each pixel, including for non-square sample counts.
- `material` is the default sampling mode. Diffuse surfaces use a cosine-weighted hemisphere. Volumes use the full sphere. `uniform_hemisphere` changes the diffuse proposal to a uniform hemisphere.
- `targets` sends diffuse and volume samples only toward selected objects. This demonstration misses paths such as indirect wall reflections. Use `mixture` to keep those paths.
- `mixture` chooses the material distribution half the time. Otherwise it chooses uniformly among all matching quads and spheres. The estimator evaluates the full mixture density for either choice. Metal and glass keep their own reflection and refraction rules.
- `importance` lists material names for `targets` and `mixture`. The loader uses the geometry from the scene, including nested instances and shutter motion. Give an object its own material name to select it individually.
- Set `one_sided` to `true` on a `diffuse_light` material to emit only from the front. For quads the front points along `u × v`. The default is two-sided.

Run `cargo run --release --example monte_carlo` to compare the book's numerical estimators. The three estimates for the sphere and hemisphere integrals should approach 4π/3, π/2 and π/2.

## The Next Week

From the folder containing `Cargo.toml`, start with the preview.

```powershell
cargo run --release -- scenes/final_scene_preview.json book-preview.ppm
```

| Scene in `scenes/` | What to look for |
| --- | --- |
| `bouncing_spheres.json` | Moving diffuse spheres and a checkerboard ground |
| `checkered_spheres.json` | A 3D checker pattern on two curved surfaces |
| `earth.json` | Spherical UV coordinates with the [book's Earth map](https://raytracing.github.io/images/earthmap.jpg) |
| `perlin_spheres.json` | Marble veins from Perlin noise and turbulence |
| `quads.json` | Five colored parallelograms |
| `simple_light.json` | A glowing sphere and panel |
| `cornell_box.json` | Two rotated blocks and indirect light |
| `cornell_smoke.json` | Dark and light smoke in the same room |
| `final_scene_preview.json` | 400 x 400 pixels, 250 samples per pixel, depth 4 |
| `final_scene.json` | 800 x 800 pixels, 10,000 samples per pixel, depth 40 |

The two final scenes share the same geometry. The full render traces 6.4 billion primary rays, 160 times the preview count, with a higher bounce limit. Use a separate output path for each run. To make a faster draft, lower `image_width` and `samples_per_pixel` in a copy of the JSON file. Keep `earthmap.jpg` beside scenes that reference it.

### Editing the new scenes

- Set `camera.background` to a linear RGB array for constant illumination. Omit it to use the sky gradient. Black backgrounds need a visible or indirect light source.
- A sphere moves from `center` to optional `center2` over the shutter interval. Every bounce of a ray uses the same random shutter time.
- A `quad` has a corner `q` and two edge vectors `u` and `v`. A `box` has opposite corners `min` and `max`. Give each primitive a named `material`.
- Put objects into a `group` using its `objects` array. Wrap an `object` in an `instance` to apply `rotate_y` in degrees about the origin, then `translate` by a vector.
- A `constant_medium` fills a closed convex `boundary` with positive `density` and an `albedo`. Add the boundary separately if its surface should also be visible.
- Lambertian `albedo`, medium `albedo`, and diffuse light `emission` accept RGB arrays or textures. Use `{"type":"image","path":"earthmap.jpg"}`, `{"type":"noise","scale":4}`, or `{"type":"checker","scale":0.32,"even":[0.2,0.3,0.1],"odd":[0.9,0.9,0.9]}`. Image paths resolve relative to the JSON file.

The default median BVH can be replaced with SAH or brute force. Each CPU sample has a deterministic stream based on seed, pixel and sample index.

## Render a scene

Open the directory containing `Cargo.toml` in VS Code. From the parent directory `Rust_Render`, run `Set-Location .\\render` first. The commands below use PowerShell.

Save the [example scene](#example-scene) as `scenes/metal.json`. Create the directory if needed.

```powershell
New-Item -ItemType Directory -Force scenes
```

Once the scene is in place, run the following from the project root.

```powershell
cargo check
cargo run --release -- scenes/metal.json metal.ppm
Get-Content .\\metal.ppm -TotalCount 3
```

The first three lines should be

```text
P3
400 225
255
```

Open the file with a PPM-compatible viewer. Look for a blue diffuse sphere between silver and gold mirrors, a yellow ground sphere, and a sky gradient. The header confirms the dimensions and channel range. Check the image itself to verify the materials.

### Command-line arguments

```text
cargo run --release -- <scene.json> [output.ppm]
```

- Cargo forwards everything after `--` to the renderer. The first argument is required.
- The second argument defaults to `image.ppm`. The renderer stages output beside the destination before replacing the file. Avoid shell redirection with `>`.
- Paths are relative to your terminal's working directory. Quote paths containing spaces. Create the output directory before rendering.
- The renderer reports elapsed render time. The timer starts after scene loading.

```powershell
cargo run --release -- scenes/metal.json
New-Item -ItemType Directory -Force renders
cargo run --release -- scenes/metal.json "renders/metal test.ppm"
```

To run the executable directly, build it once. For a binary named `Render`, use

```powershell
cargo build --release
.\\target\\release\\Render.exe scenes/metal.json metal.ppm
```

For the isolated build directory used above, replace target with target/engine in direct executable paths.

## Windows setup

1. Install [Rust using rustup](https://rust-lang.org/tools/install/). Choose the default stable MSVC toolchain and install the Visual Studio C++ build tools and Windows SDK if prompted.
2. Restart PowerShell, then verify the installation with `rustc --version` and `cargo --version`.
3. In the project root, run `code .` or open the folder in VS Code. The rust-analyzer extension provides Rust diagnostics. CodeLLDB and Even Better TOML are optional.
4. Run `cargo check`. Cargo downloads the dependencies declared in the manifest.

### Dependencies

Use the checked-in Cargo.toml and Cargo.lock. The default build includes the CPU renderers. Optional features are gpu, vulkan and viewer.

## Example scene

Save the following as `scenes/metal.json`. For quick previews, reduce `samples_per_pixel` to 4. Restore it to 100 for smoother edges and less noise.

```json
{
  "camera": {
    "aspect_ratio": 1.7777777777777777,
    "image_width": 400,
    "samples_per_pixel": 100,
    "max_depth": 50
  },
  "materials": {
    "ground": { "type": "lambertian", "albedo": [0.8, 0.8, 0.0] },
    "blue":   { "type": "lambertian", "albedo": [0.1, 0.2, 0.5] },
    "silver": { "type": "metal", "albedo": [0.8, 0.8, 0.8] },
    "gold":   { "type": "metal", "albedo": [0.8, 0.6, 0.2] }
  },
  "objects": [
    { "type": "sphere", "center": [0.0, -100.5, -1.0], "radius": 100.0, "material": "ground" },
    { "type": "sphere", "center": [0.0, 0.0, -1.2], "radius": 0.5, "material": "blue" },
    { "type": "sphere", "center": [-1.0, 0.0, -1.0], "radius": 0.5, "material": "silver" },
    { "type": "sphere", "center": [1.0, 0.0, -1.0], "radius": 0.5, "material": "gold" }
  ]
}
```

### Scene reference

| Field | Meaning |
| --- | --- |
| `camera.aspect_ratio` | Positive width divided by height. JSON requires a number, so write the decimal value for 16/9. |
| `camera.image_width` | Positive integer pixel width. Height is the truncated width divided by aspect ratio, with a minimum of one pixel. |
| `camera.samples_per_pixel` | Positive integer number of primary rays per pixel. At 400 × 225 and 100 samples this is 9 million primary rays, plus any scattered rays. |
| `camera.max_depth` | Recursion budget. Zero returns black immediately. |
| `materials` | Dictionary keyed by user-defined names. Multiple objects may reference the same name. |
| `type` in a material | `lambertian`, `metal` with optional `fuzz`, `dielectric` with `refractive_index`, or `diffuse_light` with `emission`. |
| `albedo` | Three linear RGB attenuation values, typically between 0 and 1. |
| `objects` | Array of primitives, groups, instances and media. Spheres need a three-number `center`, positive finite `radius`, and exact material name. |

The optional camera fields below control the view. Scenes that omit them use the original pinhole camera.

| Field | Default | Meaning |
|---|---|---|
| `lookfrom` | `[0, 0, 0]` | Camera position |
| `lookat` | `[0, 0, -1]` | Point the camera faces |
| `vup` | `[0, 1, 0]` | Up direction, which must be nonzero and nonparallel to the view |
| `vfov` | `90` | Vertical field of view in degrees, greater than 0 and less than 180 |
| `focus_dist` | `1` | Positive distance to the plane in focus |
| `defocus_angle` | `0` | Aperture angle in degrees from 0 to below 180. Zero disables lens blur. |

**Try a change.** Set the right sphere's material to `"silver"` and render to a different filename. Both side spheres now share one material instance. To add a new material type, implement its scattering behavior, add a variant to `MaterialConfig`, and handle that variant in `build()`.

## Source guide

See the [architecture](docs/architecture.md), [acceleration](docs/acceleration.md), [memory management](docs/memory-management.md) and [performance findings](docs/performance-analysis.md).

## Build and troubleshoot

| Command | Use |
| --- | --- |
| `cargo check` | Check imports and types quickly |
| `cargo test` | Run unit tests |
| `cargo fmt` | Format Rust source |
| `cargo clippy` | Check for common mistakes |
| `cargo build --release` | Build the optimized executable |

### Unresolved import

Library modules are declared in src/lib.rs. The executable imports them through the render library. Check feature flags for device or viewer modules.

### Other common issues

| Symptom | Fix |
| --- | --- |
| Cargo cannot find `Cargo.toml` | Run `Get-ChildItem -Recurse -Filter Cargo.toml` and change into the project directory. |
| Missing `random_range` or `random` (E0599) | With rand 0.10, import `use rand::RngExt;` in each module calling these methods. Keep `Rng` for generic bounds. The older rand 0.9 example uses `Rng` for these methods. |
| Missing material argument | Update every `Sphere::new(center, radius, mat)` call, including tests. Use `Arc::clone(&mat)` if another sphere needs the same material. |
| `dyn Material` lacks `Debug` | If the hit record derives `Debug`, add `std::fmt::Debug` to the material trait bounds and derive `Debug` on concrete materials. |
| Unknown material | Compare the object's material string with the keys in the scene's materials dictionary, including capitalization. |
| Scene or output path missing | Run `Get-Location` and `Test-Path .\\scenes\\metal.json`. Create the destination directory before rendering. |
| Metal looks diffuse | Verify the shading branch calls `hit.mat.scatter(...)` instead of forcing the same diffuse direction for every hit. |
| Color test expects 127 for 0.5 | Update the expected value to 181 after enabling gamma-2 correction. |
| Unused imports or dead code | Remove imports that moved into another module. These warnings alone do not stop compilation. |
| ENOSPC during installation or build | Check free space with `Get-PSDrive -PSProvider FileSystem`. If needed, `cargo clean` removes generated build artifacts and forces a rebuild. |

## References

- [Ray Tracing in One Weekend](https://raytracing.github.io/books/RayTracingInOneWeekend.html)
- [Rust modules and paths](https://doc.rust-lang.org/book/ch07-02-defining-modules-to-control-scope-and-privacy.html)
- [Serde enum representations](https://serde.rs/enum-representations.html)
- [glam double-precision vector operations](https://docs.rs/glam/latest/glam/f64/struct.DVec3.html)

## CPU transport experiments

![EXR studio with nonlocal scattering and thin-lens focus](benchmarks/transport/portrait.png)

The default build still renders offline. The [lighting and optics guide](docs/lighting-sss-camera.md) covers EXR and HDR environments, nonlocal photon-beam diffusion, radial distortion and RGB thin-lens focus. The [specular manifold sampling guide](docs/sms.md) covers mirror and glass caustics, filtered reference rendering, initialization experiments and the independent procedural glint test.

```powershell
cargo run --release -- scenes/optics/studio.json --output studio.png
cargo run --release -- scenes/sms/mirror.json --sms-mode combined --output mirror.png
cargo run --release -- scenes/sms/slab.json --sms-mode sms_only --output slab.png
```

See [measurements, scope and regression checks](docs/transport-results.md) for tested combinations. These are CPU-only features. Use an explicit CPU backend for preview.
