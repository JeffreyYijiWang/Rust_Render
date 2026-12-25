# Importance sampling

The interface uses solid angle about the hit point. Each continuous sample returns direction, raw RGB scattering value, full directional PDF, event flags and a relative index of refraction. The integrator multiplies by absolute cosine and divides by PDF once. For a delta mirror the returned coefficient already includes its discrete selection probability. The original book metal, glass and isotropic phase functions retain their own scatter records.

The proposal probabilities depend on material parameters. For Phong they use the maximum diffuse and specular channels times their coefficients. For the principled mixture, set d = (1−metallic)(1−specular_transmission). Before normalization the five weights are

1. d × (1−diffuse_transmission) for front diffuse and sheen
2. 0.25 + 0.75 metallic for primary reflection
3. 0.25 × clearcoat for GTR1 reflection
4. (1−metallic) × specular_transmission for dielectric refraction
5. d × diffuse_transmission for back diffuse

The first choice determines a proposal. Evaluation uses the entire applicable BSDF and the sum of all weighted densities for that direction. A failed hemisphere or total-internal-reflection proposal is a zero contribution. Repeating until success would require dividing the directional density by the probability of acceptance.

The cosine and uniform options choose a side by the same mixture mass and then sample that hemisphere. The ndf and vndf options preserve separate specular proposals. See [GGX](ggx.md) for visible normals. A light sample from the explicit sphere/quad list competes with the combined density, using p/(p+q) for balance or p²/(p²+q²) for power. A BSDF path hitting the same source gets its complementary weight. NEE suppresses that overlapping emission. An ideal mirror does not compete with continuous light sampling.

For comparisons use --integrator bsdf, nee, balance, mis or direct. Classic lighting always stops at its first empirical surface. [Implementation](../../src/integrator.rs) · [PBRT on Monte Carlo sampling](https://pbr-book.org/4ed/Monte_Carlo_Integration/Improving_Efficiency)
