# Shop window at 1600 × 1600

[Combined frame](showcase/shop/beauty.png) · [Camera lighting](showcase/shop/ordinary.png) · [Glints](showcase/shop/glints.png) · [Gold](showcase/shop/single.png) · [Glass](showcase/shop/multi.png) · [Settings](showcase/shop/settings.json)

The [Rust shop renderer](../examples/figures/shop.rs) uses the imported [Figure 13 scene](../scenes/sms_figures/13_scene.json). Its original frame is 1920 × 940. Supplying an explicit height preserves horizontal coverage and changes vertical coverage so a square image keeps the original proportions.

## Camera and solver

The camera traces 512 million jittered primary rays, 200 per pixel. Its 50-interaction limit applies to the camera chain through reflective or transmissive objects. A miss or diffuse endpoint can terminate a path earlier. Ordinary lighting uses direct lights, the environment and the existing ambient approximation. Shoe highlights use the existing rough glint model.

The [caustic solver](../examples/figures/shop_sms.rs) samples 2,359,296 directions for each of six local lights. Each forward seed follows either one gold reflection or two glass refractions. A seed suggests a visible receiver pixel. The two free variables are the launch direction in a local tangent basis. A damped Newton solve adjusts that direction to hit the camera-visible receiver point at the pixel center while enforcing reflection or Snell refraction along the chain. Finite differences estimate the change in receiver area per solid angle. The inverse of this Jacobian converts source intensity to irradiance before applying diffuse reflectance.

The pass counts distinct converged directions within each receiver pixel and light. It found 222,887 single-reflection solutions and 172,074 double-refraction solutions. It uses the scene's solver iteration limit, residual tolerance and direction uniqueness threshold. A separable filter reconstructs the two light layers. These layers replace the forward splats in the [earlier wide study](sms-figures.md).

This finite-seed estimate is biased. It can miss solutions, particularly near narrow highlights and occlusion boundaries. The 50-interaction camera cap does not increase the one- and two-event solver lengths. The result is a partial implementation of the paper. The glint layer uses approximate shading. Filtering can soften small caustics.

## Reproduce from the repository root

Use [the Figure 13 import instructions](sms-figures.md) to stage the meshes, HDR and textures. The commands below split the work so the camera and caustic passes can be inspected independently. Use a fresh directory when the scene changes. The combine command checks sizes and sample settings, but cannot detect changes to the meshes or lighting between passes.

~~~powershell
$env:CARGO_TARGET_DIR = "$PWD/target/engine"
cargo build --release --example sms_figures
$exe = "$env:CARGO_TARGET_DIR/release/examples/sms_figures.exe"
$settings = @("--width",1600,"--height",1600,"--spp",200,"--max-depth",50,"--grid",1536,"--seed",42,"--out","target/shop-200")
& $exe 13_scene camera @settings --threads 20
& $exe 13_scene caustics @settings --threads 12
& $exe 13_scene combine @settings --threads 20
python tools/shop_publish.py target/shop-200
~~~

For a single run, use `& $exe 13_scene sms-layers @settings --threads 20` in place of the three passes. That variant writes all the EXRs and PNGs directly. Its file prefix differs from the split workflow. The original `layers` variant retains forward tracing and its original aspect ratio by default.

The split workflow's [publishing tool](../tools/shop_publish.py) needs Python, NumPy, Pillow and OpenCV with EXR support. It checks dimensions, finite radiance, nonempty layers and the sum of the four linear EXRs against the combined EXR. It writes full-size PNGs, README thumbnails, a settings manifest and a local `target/shop-200/shop-1600.zip` containing all five PNGs and EXRs. The three recorded durations are independent pass times. Camera and solver work can overlap. The combine time measures only recomposition and output.

## Light inside the center pedestal

[Clear glass](showcase/shop/beauty.png) · [Scattering glass](showcase/shop/volume/beauty.png) · [Isolated scatter](showcase/shop/volume/scatter.png) · [Settings](showcase/shop/volume/settings.json)

The original scene has a blue point source inside a hollow pedestal. Focused light can cross clear glass with no visible beam. To make its path visible, this variant adds a small concentration of scatterers to the glass wall. The assumed scattering coefficient is 0.06 per scene unit. A path of length one retains about 94% of its unscattered light. This is an artistic material change, with no absorption or separate emission added.

The [volume pass](../examples/figures/shop_volume.rs) samples the internal light, refracts paths at the inner shell and deposits attenuated track lengths in a three-dimensional grid. The normal-mapped outer surface reflects a Fresnel-weighted portion back into the shell. Camera paths gather the light with an isotropic single-scattering phase function and exponential attenuation. The SMS glass paths also account for the distance inside the shell. The dedicated scatter image contains only the in-scattered component. The difference between the two beauty images also includes reduced transmission.

Only the internal point source feeds the volume. The camera pass reuses the clear image outside the projected shell bounds, so indirect views of the changed glass elsewhere are omitted. The finite grid can smooth small details. Repeated scattering between particles is omitted. The SMS solver still treats the caustic paths separately from the volume estimate.

After the camera pass above, run the following with the same settings.

~~~powershell
& $exe 13_scene volume @settings --threads 20 --sigma-s 0.06
python tools/shop_publish.py target/shop-200 --volume
~~~

The second package is `target/shop-200/shop-volume-1600.zip`. It contains the beauty image, ordinary lighting, glints, gold reflection, glass refraction and volume scattering in both PNG and linear EXR formats.
