# Seven mesh studies in Rust

[Gallery](../benchmarks/studies/site/index.html) · [Website package](../benchmarks/studies/surface-studies.zip) · [Render settings](../benchmarks/studies/site/settings.json)

The importer reads the supplied archives from Downloads or a directory passed as its first argument. It leaves the originals intact, skips the Tungsten renders and keeps the asset credits. The seven [JSON presets](../scenes/studies) are for the project's Rust `sms_figures` example. Use the same archive names after a cargo clean. The SMS XML variants supply the four research scenes. The other three use the available 0.6 XML definitions, including separate water, air, ice and glass boundaries and the tea medium. Technical variants with the same subject are represented by a single beauty render.

## Windows reproduction

Python needs NumPy, Pillow and OpenCV with EXR support. The packaging step uses [Intel Open Image Denoise](https://www.openimagedenoise.org/downloads.html) 2.5.1, extracted locally under target/oidn-tools. Set OIDN_DENOISE to the path of oidnDenoise.exe to use another installation. No denoiser is needed for Rust rendering.

```powershell
python tools/import_studies.py
$env:CARGO_TARGET_DIR="$PWD\target\engine"
cargo build --release --example sms_figures
$run="$env:CARGO_TARGET_DIR\release\examples\sms_figures.exe"
$dir="benchmarks/studies"
& $run slab beauty --width 1280 --spp 12 --grid 3072 --threads 10 --out $dir
& $run water beauty --width 1024 --spp 16 --threads 10 --out $dir
& $run curved beauty --width 960 --spp 48 --threads 10 --out $dir
& $run testball beauty --width 1280 --spp 32 --threads 10 --out $dir
& $run kettle beauty --width 960 --spp 40 --threads 10 --out $dir
& $run shoes beauty --width 960 --spp 40 --threads 10 --out $dir
& $run teapot beauty --width 1152 --spp 20 --threads 10 --out $dir
python tools/study_gallery.py
cargo test --example sms_figures --test sms_figures --test ring
```

## What the renderer computes

The [mesh study code](../examples/figures/studies.rs) uses the shop OBJ loader and BVH. The scene converter applies transform order, film aspect and the source field-of-view convention. The renderer traces jittered camera rays in parallel using deterministic per-pixel seeds. For dielectric boundaries it applies Snell refraction, internal reflection, and Fresnel branching. The tea uses RGB Beer attenuation on paths inside the liquid. The coated ball approximates the absorbing layer with one rough metal reflection between transmission events.

The slab samples a rectangular emitter and a back interface, traces two refractions and deposits flux on the wooden receiver. A separable filter smooths the resulting irradiance grid. It omits reflected branches through the slab. The metal studies sample the supplied tangent-space normal maps as linear data. Diffuse sky lighting uses nine spherical harmonic coefficients with a visibility estimate. Indirect lighting and contact shadows are approximate. HDR environment contributions are capped at 16 per channel per camera sample to limit isolated bright pixels. The water scene uses a rectangular light quadrature and a simplified reflective floor. These are scene-specific rendering paths. The paper's glint SMS, MIS, Yan and double-refraction solver comparisons are outside these beauty renders.

Original EXRs and sRGB previews are in benchmarks/studies. The site uses the EXRs with separate exposure and a highlight shoulder. Six display images have GPU denoising. The slab keeps the unmodified Rust irradiance filtering. Fine sparkle, surface texture and some residual noise can remain. The archive includes credit files. The kettle model is by PrinterKiller under CC BY. The shoe model is by Olesya Jakob. The test ball and teapot are by Benedikt Bitterli and the glass of water by aXel.
