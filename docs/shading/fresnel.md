# Interface reflectance

Let η = n_transmitted / n_incident and c = |v·h|. Snell gives cₜ² = 1 − (1−c²)/η². A nonpositive result implies total internal reflection. Otherwise exact unpolarized dielectric reflectance is half the sum of the squared ratios (c−ηcₜ)/(c+ηcₜ) and (ηc−cₜ)/(ηc+cₜ). At normal incidence both yield F₀ = ((η−1)/(η+1))². Air to glass with η = 1.5 gives 0.04.

The Schlick approximation uses F₀ + (1−F₀)(1−c)^5. PBR accepts fresnel schlick or exact. The exact option obtains dielectric reflectance from IOR. Conductors use RGB Schlick. The Disney 2012 reference scales the artist’s specular value by 0.08, while solid 2015 transmission evaluates dielectric Fresnel using the interface ratio.

[PBRT dielectric model](https://pbr-book.org/4ed/Reflection_Models/Dielectric_BSDF) · [IOR sweep](../../scenes/brdf/fresnel_grid.json)
