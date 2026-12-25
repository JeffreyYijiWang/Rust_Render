# Microfacet theory

A normal distribution D gives facet area per macroscopic area and per unit solid angle of normals. Its projected-area normalization is ∫ D(h) h.z dωh = 1. Only facets with h parallel to v+l reflect l into v. The reflection Jacobian is dωh/dωl = 1/(4|v·h|). Combining the projected incoming area and conversion back to surface radiance gives the familiar 4 v.z l.z denominator.

For isotropic Beckmann the slope distribution is Gaussian. The corresponding D is exp(−tan²θ/α²)/(πα² cos⁴θ). Sampling the radial slope by inverse CDF yields α sqrt(−log(1−u)). Separate x and y scaling gives anisotropic Beckmann. For a cosine-power distribution use [Blinn–Phong](blinn-phong.md). [GGX](ggx.md) has a heavier slope tail.

Sources include [Cook and Torrance](https://doi.org/10.1145/357290.357293) and [Walter et al.](https://www.graphics.cornell.edu/~bjw/microfacetbsdf.pdf).
