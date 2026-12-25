# Metallic–roughness Cook–Torrance

The [1982 model](https://doi.org/10.1145/357290.357293) separates the facet distribution, Fresnel reflectance and geometric attenuation. This implementation uses the modern metallic–roughness parameterization. Set type pbr. The defaults are roughness 0.5, metallic 0, ior 1.5, ggx, smith_correlated and Schlick.

With F₀ = ((η−1)/(η+1))² or an explicit specular value, interpolate dielectric reflectance with base color by the metallic fraction. The reflected microfacet term is D F G / (4 v.z l.z). The diffuse component is kd × base × (1−metallic) × (1−Fdielectric(v.z)) × (1−Fdielectric(l.z)) / π. Applying both interface factors maintains reciprocity and intentionally absorbs energy. This differs from a single Fresnel complement used in some real-time shaders.

Choose distribution ggx, beckmann or blinn_phong. In PBR the last derives the exponent from width. Test roughness zero on a pure metal for a discrete mirror. Other narrow distributions have a minimum slope width of 0.001. A single-scattering model loses energy at high roughness. No multiple-scattering compensation or complex-index conductor model is applied.

[Studio scene](../../scenes/brdf/cook_torrance.json) · [Grid](../../scenes/brdf/roughness_grid.json)
