# Energy conservation under uniform lighting

A white furnace illuminates a surface from every direction with unit radiance. For an opaque passive reflector, the integral of the BRDF times the incident cosine over the upper hemisphere should be at most one. A lossless white reflector should return one. These bounds apply to the integrated response. A narrow specular peak can legitimately exceed one at a particular direction.

## Measured response

Each cell shows mean linear red radiance for a white material. The camera faces the surface head on in the first column and nearly grazes it in the last.

| Model | Roughness | cos θ = 1 | 0.5 | 0.1 |
|---|---:|---:|---:|---:|
| Lambertian | all tested | 1.000 | 1.000 | 1.000 |
| White metal | 0.15 | 0.999 | 0.998 | 0.970 |
| White metal | 0.50 | 0.914 | 0.855 | 0.890 |
| White metal | 1.00 | 0.304 | 0.448 | 0.758 |
| Disney 2012 | 0.15 | 1.034 | 1.066 | 1.014 |
| Disney 2012 | 0.50 | 1.050 | 1.080 | 1.197 |
| Disney 2012 | 1.00 | 1.056 | 1.104 | 1.519 |

Lambertian cosine sampling cancels the cosine and normalization exactly. The metal has metallic set to one. Its single-scattering microfacet model loses up to 69.6% at normal incidence because it omits later reflections between facets. The Disney stress test sets both sheen and clearcoat to one over white diffuse. Its additive lobes can produce excess energy. The peak mean of 1.519 has a standard error of 0.0037. This gain is much larger than the sampling uncertainty. Avoid stacking strong lobes over bright white when physical accuracy matters. Display clipping can hide the gain.

## Reproduction

Run `cargo run --release --example furnace` from the project root. The [Rust probe](../../examples/furnace.rs) uses 32,768 samples per configuration and resets the seed for each row. It averages f × |cos θ| / pdf including zero for rejected samples. The [27 recorded results](../../benchmarks/results/furnace.csv) include standard errors and signed loss equal to one minus the mean. The [visual scene](../../scenes/brdf/white_furnace.json) complements this probe. Use the linear estimates for comparisons.

This experiment covers opaque reflection. Transmission needs both hemispheres and a consistent refractive radiance convention. See [validation](validation.md) for the separate PDF and reciprocity tests.
