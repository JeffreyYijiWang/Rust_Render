# Disney and MERL material atlas

[Interactive atlas](../benchmarks/disney/merl/index.html) · [Measured slices](../benchmarks/disney/merl/merl-slices.png) · [Measured spheres](../benchmarks/disney/merl/merl-spheres.png) · [Outdoor Disney chart](../benchmarks/disney/merl/disney.png)

## What changed

The old grid sampled a synthetic 512 × 256 studio. The outdoor preset uses [Kloppenheim 06](https://polyhaven.com/a/kloppenheim_06) at 4096 × 2048 with yaw −103° and intensity 1.45. The new map gives smooth materials a horizon and reflected clouds. The ten rows retain the previous material values. The 1600 × 1600 grid used 512 samples per pixel on 10 Rayon workers, taking 228.19 seconds. HDR environment rendering uses the CPU here.

A slice evaluates the material directly at φd = 90°, with θh increasing rightward and θd upward. No environment, projected cosine, integration or tone-mapping shoulder enters these slices. PNG previews use a unit clamp and sRGB. Signed linear values remain in PFM. The previous Figure 17 proxy used linear RGB (0.65, 0.02, 0.01). This run explicitly uses (0.32, 0, 0) for greater color separation. The paper’s exact inputs and display settings remain unknown. The production BRDF itself was unchanged.

In the [diffuse strip](../benchmarks/disney/merl/roughness-diffuse.png), divide the bottom-right red sample by 0.32/π. At roughness 0, 0.2, 0.4, 0.6, 0.8 and 1 the ratios are 0.262, 0.814, 1.671, 2.832, 4.298 and 6.069. The lower-left value stays near 1. Disney’s grazing factor approaches 0.5 + 2 roughness × (V·H)² per direction. Near the lower-right corner V and L are nearly aligned and both graze the surface. The two factors multiply, approaching 0.25 and 6.25 in the limiting cases. The [primary highlight](../benchmarks/disney/merl/roughness-primary.png) has its own width and masking. Sheen uses (1 − V·H)⁵. It is strongest near the top of a slice and can be subtle in hemispherically integrated lighting. The fabric examples are measured responses with no Disney fit.

The measured spheres use deterministic orthographic quadrature, sharing the same directions across all 100 materials. Each pixel has 256 cosine and 768 GGX proposals across three widths. The combined PDF weights the HDR radiance and projected cosine. The MERL lookup follows the database’s square-root half-angle grid, reciprocal azimuth wrap and channel scales, with trilinear interpolation. Integration clamps negative measured channels at zero after interpolation. Angular quadrature and interpolation use f32 storage for the sphere pass. Raw slice evaluation uses f64. No denoising was applied. 
## Figure 10 verification

[Corrected plot](../benchmarks/disney/merl/fresnel.svg) · [Samples](../benchmarks/disney/merl/fresnel.csv) · [Independent PDF check](../tools/check_figure10.py)

I compared [Burley v3, pages 8–9](https://media.disneyanimation.com/uploads/production/publication_asset/48/asset/s2012_pbs_disney_brdf_notes_v3.pdf#page=8) with the measured database. The caption gives a 45°–80° scaling interval but omits a formula. The following reconstruction matches the PDF vector coordinates. The plotted values come from the original MERL tables. No PDF ordinates are used for rendering.

1. At φd = 90°, take half-angle bin indices 10 through 19 inclusive. Their centers under the reader's mapping span approximately 1.11° to 4.01°. Average the ten values and use equal weights on the three scaled linear channels.
2. For each material subtract the mean across difference angles 0° through 44°. Multiply by 2.5 divided by the sum of the resulting 45° through 84° samples. The plotted PDF has both properties to within 0.000004 in the sums. The discrepancy with the caption is empirical. The authors' original script was unavailable.
3. Plot the Schlick angular weight (1 − cos θd)⁵ as the reference. This is a relative shape plot. The exact dielectric Fresnel function of IOR 1.5 remains available in the renderer for physical evaluations.

The old plot used four interpolated angles, luminance weighting, a single zero-angle offset and a least-squares fit to an exact dielectric. That fit distorted the amplitude. After correction the maximum absolute deviation from the PDF is 2.71 × 10⁻⁷ across 100 distinct matches and 2.45 × 10⁻⁷ for the dashed reference (upper bounds). None of the measurements exceed the reference at 75°, 80° or 85°. At 89° only light-red-paint does, at 0.95523 versus 0.91573. Signed values are preserved in the CSV.

The CPU Disney branch and shared GLSL implement the revised primary anisotropic Smith term, the original fixed clearcoat masking width, Schlick tint and sheen, and the diffuse and subsurface approximation. The legacy Smith remap is opt-in. The check covers the reflective Disney model. It does not certify the later transmissive BSDF, all GPU devices or a pixel match of the paper's lighting.

## Reproduce from the project root

Python 3.11+ with NumPy and Pillow is used for packaging. The database importer accepts a local ZIP path or downloads the pinned version. Allow about 6 GB for the original archive, extracted tables and diagnostic files. The local target directory is disposable. Keep the gallery in benchmarks/disney/merl.

```powershell
python tools/import_merl.py
$env:CARGO_TARGET_DIR="$PWD\target\engine"
$env:RAYON_NUM_THREADS="10"
cargo build --release --example brdf_audit --example disney_grid
target/engine/release/examples/disney_grid.exe 512 10 1600 scenes/brdf/disney_outdoors.json target/disney-outdoors.png
target/engine/release/examples/brdf_audit.exe export --size 160 --out target/merl-export --merl target/merl --merl-lighting scenes/brdf/disney_outdoors.json --figure17-red 0.32
target/engine/release/examples/brdf_audit.exe compare --input target/merl-export
python tools/merl_site.py
cargo test --example brdf_audit --test disney
# Optional verification with PyMuPDF and the pinned paper
python tools/check_figure10.py target/disney.pdf
```

All 168 analytic cases completed 1,344 lobe comparisons with zero nonfinite samples. All 200 measured PFM buffers passed finiteness and variation checks. The white-environment quadrature test checks a 2.5% tolerance. The analytic reference checks concern implementation consistency. They do not imply a fit to the measurements.

## Credits

Wojciech Matusik, Hanspeter Pfister, Matt Brand and Leonard McMillan. A Data-Driven Reflectance Model, ACM Transactions on Graphics 22(3), 2003, pp. 759–769. [MERL data on Zenodo](https://doi.org/10.5281/zenodo.8101681). Measured data were interpolated, rendered, normalized and plotted. MERL-derived images and tables are distributed under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). The original ZIP MD5 is 7141af4c12b4c4feed299769260b3604. The HDR SHA-256 is 0E668C7A13101343D8CFF37CDAB4B440BB3483A4C8F9E8435DF53E12EB843150.
