# Glass Lab and Bicycle

[Open the offline comparison](../benchmarks/optical/site/index.html)

The `sms_figures` example uses the existing camera, shop triangle BVH, and image writer. The optional `optical_gpu` path uploads a flattened tree and textured vertices to wgpu. A Vulkan compute shader traces camera paths with interpolated normals, rectangular light sampling, directional sunlight, diffuse bounces, glossy reflection and Fresnel reflection or transmission. The display images come from the Rust EXRs. Neither an archive preview nor another renderer contributes pixels.

## Reproduce

From the repository root, install NumPy and Pillow for the importer. The two original ZIP files should be in Downloads or in a folder passed with `--archives`. The importer stages binary triangles and textures under target/optical and regenerates the two JSON files. Skip importing if the assets are staged and you want to retain local JSON edits. The Rust GPU build needs a Vulkan compute adapter. Run the executable from the repository root so it can read the WGSL source.

```powershell
python tools/import_optical.py
$env:CARGO_TARGET_DIR = "$PWD\target\engine"
cargo build --release --features gpu --example sms_figures
target/engine/release/examples/sms_figures.exe glasslab beauty --width 1440 --spp 512 --out benchmarks/optical
if($LASTEXITCODE -ne 0){exit 1}
target/engine/release/examples/sms_figures.exe bicycle beauty --width 1600 --spp 256 --out benchmarks/optical
python tools/optical_gallery.py
```

For display export, install opencv-python with EXR support and point `OIDN_DENOISE` at the Open Image Denoise executable if the path in tools/study_gallery.py differs on your machine. Both PNGs use the same filmic transform and the scene's `display_exposure`. The unfiltered PNG uses the linear EXR directly. The second PNG uses OIDN's high-quality HDR filter on that same EXR before display conversion. The EXR is the file for linear measurements. The renderer's own PNG next to the EXR is a simple clipped preview. The comparison PNGs and slider are in benchmarks/optical/site.

## Scene choices and limits

**Glass Lab.** The importer reads world-space positions, smooth normals, material groups, three light transforms, powers, dimensions and the 1440 × 900 camera from the OBJ and JSON. It converts rectangular light power to radiance by dividing by area and π. Glass uses the source IOR of 1.52, with colour applied on transmission. The image uses a 24-segment path limit. Following the archive preview setting, `indirect_emitter_limit` caps emitter contributions after a non-glass bounce at 6. This reduces fireflies but biases those paths. Set it to zero for unclamped rendering. Area light cards are invisible on primary camera rays. Principled shading is approximated with a diffuse and glossy mixture.

**Bicycle.** The importer follows the 324 PLY shape entries in scene_plt.xml. The still uses the static camera transform, 85° horizontal field of view, static directional sun and depth limit 15. I chose 16:9 because the file has no film dimensions. It uses the local Kloppenheim 06 sky in place of the absent LightProbes/20050806-03_hd.hdr. Supply a replacement with `--sky PATH` when importing. Texture maps are reduced to at most 1024 pixels on the long side, and the lighting panorama is sampled at 2048 × 1024. The shader is an RGB approximation. It uses conventional metal and dielectric shading in place of the source's special coating, grating, birefringence and polarized light transport. The separate marbles.pyscene file lacks the referenced geometry and was not executed.

## Checks

```powershell
cargo test --features gpu --example sms_figures --test sms_figures --test ring
cargo clippy --features gpu --example sms_figures -- -D warnings
```
