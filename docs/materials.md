# Surface and volume models

Lambertian reflectance ρ has BRDF ρ/π. Cosine sampling cancels the cosine and π in the throughput update. The isotropic medium instead samples a uniform sphere with density 1/(4π). A homogeneous medium with extinction σ draws a free flight −ln(U)/σ inside the boundary.

A mirror reflects d into d − 2(d·n)n. Metal fuzz perturbs that direction using the book model. It is an approximation to rough reflection. The dielectric uses Snell’s law η₁ sin θ₁ = η₂ sin θ₂. Total internal reflection forces reflection. Otherwise Schlick’s approximation uses R₀ = ((η₁ − η₂)/(η₁ + η₂))² and R = R₀ + (1 − R₀)(1 − cos θ)⁵.

Diffuse emitters can restrict emission to the front face. Quad winding determines which side is lit. See [two emitters](../scenes/transport.json), [glass](../scenes/cornell_glass_preview.json), [Perlin noise](../scenes/perlin_spheres.json) and [fog](../scenes/cornell_smoke.json).
