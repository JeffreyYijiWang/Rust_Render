# Smith masking and shadowing

For GGX set t² = ((ax v.x)² + (ay v.y)²) / v.z². The projected hidden-area ratio Λ(v) is (sqrt(1+t²)−1)/2, giving G₁(v) = 1/(1+Λ(v)). Independent Smith uses G₁(v) G₁(l). Height-correlated Smith uses 1/(1+Λ(v)+Λ(l)). Both return a geometry factor. Only the final specular evaluation divides by 4 v.z l.z.

For Beckmann the implementation uses a rational approximation to Λ with a cutoff at inverse effective slope 1.6. Blinn uses an equivalent-width GGX approximation. Disney 2012 remaps the masking width for primary reflection and uses 0.25 for clearcoat. See [Heitz (2014)](https://jcgt.org/published/0003/02/03/) and [the implementation](../../src/brdf/microfacet.rs).
