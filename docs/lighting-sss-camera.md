# Environment lighting, diffusion and camera optics

All three features run through the CPU tile engine. The default build remains headless. A scene can use them independently. The GPU packer rejects advanced optics, nonlocal materials and infinite emitters. Select a CPU backend when previewing them.

## Infinite light

[Environment](../src/environment.rs) reads a scene-relative Radiance HDR or OpenEXR file into immutable linear RGB. The map object accepts `type: latlong`, path, intensity, rotation_y_degrees, camera_visible, sampling and color_space. The last defaults to linear. Set srgb for an encoded LDR file. The older string syntax preserves the existing nearest background lookup and half-turn azimuth shift without adding a new sampling strategy.

The north pole is +Y. Azimuth increases from +X toward +Z. A positive 90 degree rotation moves the zero meridian to +Z. Lookup subtracts this angle. Sampling adds it. Camera visibility only affects first misses. Pixel centers interpolate bilinearly across the horizontal seam and clamp vertically. On reload, matching path, modification timestamp and color space reuse shared pixels and proposal tables. A file replacement preserving the old timestamp requires restarting.

The flattened CDF stores nonnegative luminance times exact texel solid angle ΔΩ = (2π/W)(cos θ₀ − cos θ₁). Binary search skips empty plateaus. Within the selected bin azimuth and cosine are uniform. The density is 0.98 P(bin)/ΔΩ + 0.02/(4π), with a uniform fallback for black textures. The small uniform term gives support across filtered boundaries. The uniform mode uses 1/(4π) everywhere.

[Integrator](../src/integrator.rs) samples one finite emitter proposal and one infinite proposal when available. Each technique runs with probability one. The finite proposal averages over its targets. The environment sample contributes only when the unbounded time-preserving ray misses. The finite strategy only contributes at a surface. Separate competing weights apply to surface emission and escape. Camera rays and delta events retain full weights. The existing minimum ray distance of 0.001 can miss very close blockers. Existing stochastic medium traversal handles visibility in scenes without diffusion. Constant backgrounds and sky remain escape-only.

## Scattering below a surface

[Diffusion](../src/diffusion.rs) evaluates the single-scatter beam and reduced dipole terms at the three actual albedos for each homogeneous material. Each material owns immutable RGB profiles shared through the material Arc. There is no interpolated grid over unused albedos. Parameters are physical absorption and scattering divided by distance_scale, in inverse scene units. The reduced scattering coefficient is (1−g)σs for the multiple-scatter term only. The quadrature uses 96 stratified midpoint depths, 512 boundary moment samples and 128 logarithmic intervals. Zero extinction and absorption-only channels contribute zero diffuse return.

Each optical annulus stores a constant area response, the average of its endpoint Sr values. Its CDF increment is π(r₁²−r₀²)Sr. Draw uniformly in squared radius inside the selected annulus. For extinction t and projected world radius r the area PDF is t² Sr(tr)/mass. This accounts for the optical-to-world Jacobian and avoids division by radius at the origin.

At the entry point, sample dielectric reflection with the actual Fresnel probability. Otherwise choose a channel uniformly and one of two tangents or the normal with probabilities ¼, ¼ and ½. A finite chord through the sampled disk position gathers hits with the same top-level object ID at the current ray time. A reservoir selects one of N hits uniformly. Advancing t by one representable float prevents stalled traversal. The estimator sums the channel and axis mixture of projected area densities times the absolute normal projection. Multiply the physical RGB response at the true distance by N divided by that sum. This is a balance estimator using the pre-selection projection densities, compensating the sampled chord's discrete selection exactly once. Channels outside their finite support contribute zero.

The entrance transmission factor cancels branch probability. The normalized exit factor (1−F(cos θ))/(1−2M₁) multiplies the cosine proposal, both at direct samples and for continuation. Air-to-material and material-to-air radiance index factors cancel. No extra glass path is traced. This assumes the camera is outside a closed homogeneous object. Use separate top-level spheres or boxes. Avoid nested groups, overlapping media, thin shells and low-scattering materials. The finite radial tail, midpoint quadrature and semi-infinite diffusion approximation introduce error. This is independent of Disney's local control.

## Lens and sensor

[Camera](../src/camera.rs) samples one shutter time and one aperture point per draw. Use a nonnegative lens_radius or a nonzero defocus_angle. Radius from the latter is focus_dist tan(angle/2). Off-axis rays intersect the same plane perpendicular to the view axis. A zero aperture leaves the pinhole path unchanged.

[Optics](../src/optics.rs) measures film radius in half-image heights. The reference model solves ru = rd + kc1 rd² + kc2 rd⁴ using the derivative 1 + 2 kc1 rd + 4 kc2 rd³, a bounded Newton step and bisection. Invalid or nonmonotone corner coverage is rejected. The three grid fixtures show the two signs and identity.

For RGB focus, b is the positive film distance, z the reference focus distance and j the reference channel (green by default). The reference focal length is 1/(1/b + 1/z). Channel focal length scales by (nⱼ−1)/(nᵢ−1). Each focus distance is 1/(1/fᵢ−1/b). Virtual or singular focus fails validation. Three-ray mode gathers the matching RGB component from each full path. Stochastic mode selects one channel uniformly with sensor weight three. Equal indices take the ordinary ray path. This is a longitudinal RGB approximation with no wavelength transport. The existing preview reload mechanism keeps the world for camera-only changes without image textures.

## Reproduction

```powershell
$env:CARGO_TARGET_DIR="$PWD\target\engine"
cargo run --release --example maps
python tools/transport_scenes.py
cargo test --release --test transport -- --nocapture
cargo run --release -- scenes/optics/studio.json --threads 2 --output studio.png
cargo run --release -- scenes/optics/environment.json --integrator mis --output environment.png
cargo run --release --features preview -- scenes/optics/focus.json --interactive --backend hybrid --watch
```

[Experiment report](transport-results.md) · [Scene generator](../tools/transport_scenes.py) · [Fixture maps](../examples/maps.rs)

## References

The project reports describe [environment illumination](https://sinoyou.github.io/computer_graphics_project/pages/envmap.html), [subsurface scattering](https://sinoyou.github.io/computer_graphics_project/pages/subsurface.html) and [advanced camera optics](https://sinoyou.github.io/computer_graphics_project/pages/advanced%20camera.html). The numerical design follows PBRT's [infinite lights](https://pbr-book.org/3ed-2018/Light_Sources/Infinite_Area_Lights), [diffusion treatment](https://pbr-book.org/3ed-2018/Light_Transport_II_Volume_Rendering/Subsurface_Scattering_Using_the_Diffusion_Equation) and [beam integration](https://github.com/mmp/pbrt-v3/blob/master/src/core/bssrdf.cpp).
