# Rust Ray Tracer

A CPU ray tracer based on [Ray Tracing in One Weekend](https://raytracing.github.io/books/RayTracingInOneWeekend.html). It traces rays through a scene of spheres, simulates diffuse and mirror reflections, and writes an ASCII PPM image. Change the camera, materials, and geometry in JSON to render a new scene without editing Rust code.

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
- The second argument defaults to `image.ppm`. The renderer creates or overwrites that file directly. Avoid shell redirection with `>`.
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

**Earlier versions.** If the program asks you to choose `normals`, `hemisphere`, or `lambertian`, it still uses the earlier mode selector. That version accepts `cargo run --release -- lambertian`. The JSON version requires a main function that calls `parser::load_scene` and passes the loaded world and output path to the camera.

## Windows setup

1. Install [Rust using rustup](https://rust-lang.org/tools/install/). Choose the default stable MSVC toolchain and install the Visual Studio C++ build tools and Windows SDK if prompted.
2. Restart PowerShell, then verify the installation with `rustc --version` and `cargo --version`.
3. In the project root, run `code .` or open the folder in VS Code. The rust-analyzer extension provides Rust diagnostics. CodeLLDB and Even Better TOML are optional.
4. Run `cargo check`. Cargo downloads the dependencies declared in the manifest.

### Dependencies

For an existing checkout, use its `Cargo.toml` and `Cargo.lock`. When building the JSON version from scratch, these commands add the crates used by the examples.

```powershell
cargo add glam@0.30 rand@0.10
cargo add serde --features derive
cargo add serde_json
```

| Crate | Purpose |
| --- | --- |
| `glam` | Double-precision vectors, dot products, normalization, reflection, and interpolation |
| `rand` | Pixel jitter and random scattering directions |
| `serde` | Derives `Deserialize` for scene configuration types |
| `serde_json` | Parses the JSON scene into Rust values |

The PPM writer uses `std::io::BufWriter`. It needs no image encoding crate.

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
| `type` in a material | `lambertian` for diffuse scattering or `metal` for perfect reflection. |
| `albedo` | Three linear RGB attenuation values, typically between 0 and 1. |
| `objects` | Array of spheres. Each needs a three-number `center`, positive finite `radius`, and exact material name. |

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

| File | Responsibility |
| --- | --- |
| `src/main.rs` | Declare modules, read arguments, load the scene, and time the render |
| `src/parser.rs` | Deserialize scene settings, resolve material names, and build the camera and world |
| `src/math.rs` | Define `Real = f64` and use `glam::DVec3` for `Vec3`, `Point3`, and `Color` |
| `src/ray.rs` | Store origin and direction, evaluate `ray.at(t)` |
| `src/camera.rs` | Compute the viewport, generate rays, evaluate radiance, and average samples |
| `src/sampling.rs` | Generate offsets within a pixel and random unit vectors |
| `src/hittable.rs` | Define `Hittable`, `HitRecord`, `Interval`, and the nearest-hit search in `World` |
| `src/sphere.rs` | Solve the ray–sphere intersection and calculate the outward normal |
| `src/materials.rs` | Define `Material`, `ScatterRecord`, `Lambertian`, and `Metal` |
| `src/color.rs` | Apply gamma correction and write integer RGB values |

### How one pixel is rendered

1. **Initialize the camera.** Once per render, calculate the upper-left pixel center and the horizontal and vertical spacing between pixels.
2. **Sample the pixel.** Each call to `get_ray()` adds a random offset in `[-0.5, 0.5)` on each axis. This samples different parts of the pixel and softens jagged edges.
3. **Find the closest hit.** A ray evaluates to `origin + t * direction`. Each sphere checks the nearer quadratic root first, then the farther one. The world reduces the upper bound whenever it finds a closer hit. The lower bound of 0.001 helps avoid a scattered ray immediately hitting its starting surface.
4. **Scatter or return the sky.** A miss returns the sky gradient. On a hit, the normal faces against the incoming ray. A Lambertian material adds a random unit vector to that normal and falls back to the normal if the sum is nearly zero. Metal reflects the incoming direction about the normal.
5. **Accumulate radiance.** Multiply the recursively traced color by the material's attenuation. Stop at the depth limit or when the material absorbs the ray.
6. **Encode the pixel.** Average samples in linear space first. Apply the gamma-2 approximation once per channel using `sqrt(max(value, 0))`, clamp to `[0, 0.999]`, multiply by 256, and truncate to an integer.

If the camera still uses the original mode names, select the `Mode::Lambertian` branch that calls `hit.mat.scatter(...)`. This branch handles both diffuse and metal surfaces. If you renamed it to `Mode::PathTracing`, use that name consistently in the parser and camera.

### Ownership and lifetimes

The world owns geometry through `Vec<Box<dyn Hittable>>`. Each sphere stores an `Arc<dyn Material>`. The parser clones the shared pointer when it assigns a material to a sphere. Dropping the parser's temporary lookup table leaves those materials alive.

A hit only needs temporary access to its material. The sphere passes `self.mat.as_ref()` into `HitRecord::new`, and `HitRecord<'a>` stores `mat: &'a dyn Material`. The returned borrow is tied to the intersected object through `&self`. No reference count changes are needed for individual hits.

```rust
fn hit(&self, ray: &Ray, range: Interval) -> Option<HitRecord<'_>>;
```

A miss returns `None`. A hit returns `Some(record)`. Similarly, `Material::scatter` returns `Option<ScatterRecord>` containing attenuation and a scattered ray. The trait uses `&mut StdRng` so it can be called through `dyn Material`.

## Build and troubleshoot

| Command | Use |
| --- | --- |
| `cargo check` | Check imports and types quickly |
| `cargo test` | Run unit tests |
| `cargo fmt` | Format Rust source |
| `cargo clippy` | Check for common mistakes |
| `cargo build --release` | Build the optimized executable |

### Unresolved import (E0432)

For this single-binary layout, put these declarations once at the top of `src/main.rs`. A `mod` declaration loads a module. A `use` statement brings one of its names into scope.

```rust
mod camera;
mod color;
mod hittable;
mod materials;
mod math;
mod parser;
mod ray;
mod sampling;
mod sphere;

use crate::parser::load_scene;
```

Match filenames exactly. For example, if the file is `parse.rs`, use `mod parse;` and `use crate::parse::load_scene;` together. Check that `load_scene` is public.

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
