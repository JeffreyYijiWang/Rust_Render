# Compare materials

## Disney BRDF parameter grid

The [1600 × 1600 chart](../../benchmarks/images/brdf/disney_grid_1600.png) uses the same scene settings as the 800 × 800 chart. Each sphere spans about 109 pixels instead of 55. To regenerate the larger version with native pixel sampling while keeping the smaller one, run

```powershell
python tools/disney_grid.py --size 1600 --samples 1024 --threads 12
```

![Disney BRDF grid from zero through one](../../benchmarks/images/brdf/disney_grid.png)

Each row holds the other material controls fixed and increases one Disney 2012 parameter in steps of 0.1. The tint rows enable the lobe being tinted. Clearcoat gloss uses full clearcoat. Subsurface is the local Disney diffuse approximation. The [scene](../../scenes/brdf/disney_grid.json) contains all 110 materials and spheres.

To reproduce the **800 × 800 labeled chart** from the repository root with Python and Pillow installed, run

```powershell
python tools/disney_grid.py --samples 1024 --threads 12
```

Use 16 samples for a quick check. Omit the thread argument to use the available logical processors. The [generator](../../tools/disney_grid.py) writes the JSON scene and invokes the [Rust example](../../examples/disney_grid.rs). Each cell is rendered in isolation with the same camera, lighting, seed and display curve. This avoids reflections between adjacent spheres. The example adds a sky, horizon and small bright source to the original [studio map](../../scenes/optics/maps/studio.exr), saving a separate [512 × 256 OpenEXR](../../scenes/optics/maps/disney_studio.exr). The script typesets the parameter names and values on the rendered chart.

For an unlabelled scene with all spheres in the same world, run

```powershell
cargo run --release -- scenes/brdf/disney_grid.json --backend rayon --threads 12 --output disney-scene.png
```

The environment lights the material even with camera_visible disabled. This scene uses CPU rendering because the GPU packer does not support HDR environments. The labeled image is saved to `benchmarks/images/brdf/disney_grid.png`.

## Reading the sheen rows

![Same Disney swatches with a rear light added in the second row](../../benchmarks/images/brdf/sheen_study.png)

In the first row the EXR provides all illumination. The second row adds a white directional light from above and behind. The only differences across columns are sheen and sheen_tint. This study uses the same grid colors, roughness, display curve and viewing distance. The background is darker to make the edges easier to inspect.

At 512 samples per pixel with seed 42, the upper arc of the sphere measured as follows in linear luminance (0.2126 R + 0.7152 G + 0.0722 B). The mask uses projected radii from 93% through 98% of the sphere radius and heights above 85% of the radius. This excludes the antialiased silhouette.

| Lighting | Sheen 0 | White sheen 1 | Increase |
|---|---:|---:|---:|
| Studio | 0.12273 | 0.15425 | 0.03152 |
| Studio and rear light | 0.18671 | 0.32825 | 0.14154 |

For this light placement the additional white sheen contributes about 4.49 times as much luminance on the sampled arc. This ratio compares the increments within each row and is specific to this setup.

The main Disney specular term and sheen are separate. Both rows use specular = 0 and roughness = 0.82. This makes normal-incidence specular reflectance zero for the dielectric. The Schlick term still increases toward grazing angles and the high roughness spreads its reflection.

In [the renderer](../../src/brdf/lobes.rs), the sheen color interpolates from white to the base color divided by its luminance. The sheen row fixes tint at zero. The sheenTint row fixes sheen at one. A saturated red tint can blend with the rust-colored base. The strength contains (1 − V·H)⁵, where H is the normalized sum of the outgoing view and light directions. With both directions nearly aligned this term approaches zero, even for a pixel near the silhouette. With opposing tangential directions and both normal cosines equal to 0.2 it becomes 0.8⁵ = 0.32768. Illumination and the incident cosine also affect the rendered result.

The [standalone rim scene](../../scenes/brdf/sheen_rim.json) renders the middle lower swatch. To reproduce the comparison using the raw linear RGB helper, install NumPy and Pillow, then run

```powershell
$env:CARGO_TARGET_DIR="$PWD\target\engine"
cargo build --release --example transport
python tools/sheen_study.py --samples 512 --threads 4
```

## Model comparison

![Five sphere comparison](../../benchmarks/images/brdf/comparison.png)

Left to right, the models are Lambertian, normalized Phong, microfacet Blinn–Phong, Cook–Torrance and Disney 2012. [The scene](../../scenes/brdf/comparison.json) uses common dimensions, base color and lights. The spheres occupy different positions, so local irradiance varies. For exact camera and location matching, run --compare-materials on [studio_lighting.json](../../scenes/brdf/studio_lighting.json). This renders all six models in separate PNGs. The optional --output is a directory in this mode. The Disney BSDF has zero transmission unless configured. See [the rough glass model](../../scenes/brdf/disney_bsdf.json) for a transmissive example.

![Matched widths](../../benchmarks/images/brdf/matched_width.png)

The second comparison uses the approximate exponent conversion outlined in [Blinn–Phong](blinn-phong.md). The [shininess sweep](../../scenes/brdf/shininess_grid.json) uses 1, 4, 8, 16, 32, 64, 128, 256 and 512. The [PBR grid](../../scenes/brdf/roughness_grid.json) and [Disney grid](../../scenes/brdf/metallic_grid.json) vary roughness from left to right and metallic from bottom to top. Each axis includes both endpoints. Change the quad edge vectors to study emitter size or camera.lookfrom for grazing views.

| Cook–Torrance | Disney 2012 |
|---|---|
| ![PBR grid](../../benchmarks/images/brdf/roughness_grid.png) | ![Disney grid](../../benchmarks/images/brdf/metallic_grid.png) |

## Editing

In a Pixels window hold left Ctrl and left click a top-level shape or press U to cycle. The title identifies the object and material. Press Y to advance properties and Page Up or Page Down to change the current value. V cycles presets and C creates a private copy for the selected shape. Otherwise all top-level uses of the name change. O explicitly writes a sibling file ending in .edited.json. Keep a unique scene name to avoid overwriting an earlier edit. The preview changes bindings between generations and reuses the CPU world. Compatible wgpu scalar edits update changed material records. Structural edits may require repacking.

For a dropdown, color picker and sliders open [material-editor.html](../../tools/material-editor.html) in a desktop Chromium browser. Open the same scene as the viewer running with --watch. The file picker grants access to the selected local file. Save replaces it after an external-change check. Save a copy writes a separate scene. The editor uses an approximate gamma-2.2 picker and preserves untouched linear values. The companion uses the JSON file as its connection to the renderer. Reloading material changes from disk can rebuild the BVH. Group members, nested instances and light geometry should be edited in JSON. There is no live browser-to-window selection link.

## Diagnostics

Use --debug-brdf diffuse, specular, sheen, coat, subsurface, transmission, d, f, g, pdf, direction, energy or invalid on CPU. These inspect the first hit. Evaluation uses the first analytic light direction or a fixed normalized studio direction. Energy averages independent BSDF draws. Display clipping can hide values above one, so inspect [furnace results](energy-conservation.md) for quantitative results. --debug-view variance measures luminance spread. Use --material-preset brushed-aluminum, polished-gold, copper, velvet or another name from [the preset library](../../scenes/brdf/presets.json).
