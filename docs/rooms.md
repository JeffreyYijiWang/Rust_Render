# Portraits and interiors

[Open the local gallery](../benchmarks/rooms/site/index.html) · [Scene descriptions](../scenes/studies)

The Rust `sms_figures` example loads four study JSON files. It builds a triangle BVH and renders on CPU with Rayon. The XML files supply scene descriptions only. The importer skips the archive render files and never runs Mitsuba.

## Reproduce the images

Run in PowerShell from the repository root. The importer needs Python and NumPy. Put ajax.obj, dragon.obj and plane.obj in the same folder. The two zip files should be named water-caustic.zip and veach-bidir.zip. The defaults below match the supplied paths. Use `--meshes PATH` and `--archives PATH` for other directories. Importing regenerates the four JSON files. To keep hand edits, skip import after staging the assets in target/study-assets.

```powershell
python tools/import_rooms.py
# Restore the gallery quality preset after regenerating the JSON.
python -c "import json,pathlib; p=pathlib.Path('scenes/studies/veach-bidir.json'); d=json.loads(p.read_text()); d['photon_map']={'photons_per_texel':64}; p.write_text(json.dumps(d,indent=2)+'\n')"
$env:CARGO_TARGET_DIR = "$PWD\target\engine"
cargo build --release --example sms_figures
target/engine/release/examples/sms_figures.exe water-caustic beauty --threads 10 --width 1024 --spp 50 --grid 4096 --out benchmarks/rooms
target/engine/release/examples/sms_figures.exe veach-bidir beauty --threads 10 --width 1024 --spp 50 --grid 4096 --out benchmarks/rooms
target/engine/release/examples/sms_figures.exe ajax beauty --threads 10 --width 768 --spp 32 --grid 512 --out benchmarks/rooms
target/engine/release/examples/sms_figures.exe dragon beauty --threads 10 --width 768 --spp 32 --grid 512 --out benchmarks/rooms
python tools/room_gallery.py
python tools/compare_rooms.py
```

The last step requires opencv-python with OpenEXR, Pillow, NumPy, and the Open Image Denoise CLI. Set `$env:OIDN_DENOISE` to the executable if it is outside target/oidn-tools/oidn-2.5.1.x64.windows/bin. The gallery reads linear RGB EXRs, applies high-quality HDR denoising, uses the exposure from each render record, compresses highlights and converts to sRGB. Open the PNGs in benchmarks/rooms/site for display. The PNGs next to the EXRs are renderer previews and can clip highlights. The portable room-gallery.zip contains display files and credits.

The gallery uses the archive Tungsten PNGs for the room sliders. Set `--archives` to the zip directory and `--ajax` to the original ajax-ao-ref.png if the default paths differ. Dragon compares the raw and denoised portrait. The gallery uses the Hejl–Burgess-Dawson filmic curve at unit exposure for both rooms. Its output is already display encoded. Portraits retain the previous exposure and sRGB conversion.

## Refraction and validation

Camera rays crossing a dielectric boundary multiply radiance throughput by (incident IOR / transmitted IOR)². The Fresnel sampling probability already accounts for the reflection or transmission fraction. Reflections keep unit weight. Forward photon paths transport flux and use no additional radiance conversion. For this water fixture a camera ray entering through the front pane gets 1/3.24, whereas a ray that exits back into air recovers the reciprocal factor. The scene specifies no water absorption.

The comparison script measures mean linear luminance before display processing. It reads the archive EXRs for comparison only. Interior samples avoid the waves and foreground blocks. Separate strips cover the tops of the boxes and the seams in the rooms. Pass `--folder target/rooms-edge-review/before` to measure the local 50 spp images before the edge correction.

## Photon filtering at edges

Each diffuse receiver contributes a second map of projected surface area. The renderer samples triangle area independently of the incoming photons, then applies the same bilinear weights and blur as for flux. Camera lookups divide the filtered flux by the filtered area. This removes the artificial loss of light where a filter extends past a surface. Unlit parts of a surface still contribute area, so genuine shadows remain. Opposite sides share geometric coverage but keep independent lighting. The portrait and other study renderers do not use this filter.

## Path lengths and map sizing

The importer copies the XML integrator's `maxDepth` into `max_depth` in the scene JSON. The room renderer counts edges from light to camera. A visible emitter uses one edge and direct diffuse lighting uses two. A camera ray passing through a dielectric spends another edge. Each map stores cumulative photon contributions by length. Lookups only include paths within the remaining budget. Missing depth limits on photon rooms are an error.

The maps use total diffuse triangle area, photon count and image size to set resolution, independent of the filename. Optional JSON object `photon_map` accepts `photons_per_texel` (default 8), `indirect_stride` (default 4) and `memory_mib` (default 4096 for worker map storage). These are sampling and memory controls. No brightness correction is fitted to the reference. The comparison script uses image coordinates only for measurements.

## Lighting and scope

- **Ajax** uses the supplied view, 30° vertical field of view, 768-square film, 0.2 Lambertian reflectance, background radiance 5 and floor scale (1000, 1, 1000). The focus distance of 800 has no effect on the pinhole camera. The command uses 32 samples per pixel for smoother shadows in place of the original 10.
- **Dragon** has its own camera and a vertical offset of 0.0385 to meet the same floor. Both portraits sample a warm rectangular key, cool fill, rim and occluded constant environment. They use direct lighting without diffuse interreflection.
- **Water caustic** preserves the scene's specified refractive index of 1.8. A small emitter above the waves produces concentrated light on the submerged surfaces.
- **Veach’s room** uses the two original emitters and the glass and rough conductor geometry. The spotlight housing has independent inward and outward lighting.

Both room assets come from [Benedikt Bitterli's scene collection](https://benedikt-bitterli.me/resources/) under CC0. These are scene ports. The Rust integrator uses forward photon tracing and camera rays. The archive settings for SPPM and bidirectional path tracing are not reproduced. The CLI emits grid² light paths, then samples the camera at the requested spp. The portraits ignore grid. Two filtered photon maps separate direct and refracted lighting from broader bounced light. Finite filtering can soften small details. Camera paths use the actual emitter radiance, so rare specular paths may produce bright outliers. Use the EXRs to inspect results before display processing.

```powershell
cargo test --example sms_figures --test sms_figures --test ring
cargo clippy --example sms_figures -- -D warnings
```
