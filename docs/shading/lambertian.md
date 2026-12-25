# Lambertian baseline

A constant reflection function f integrates to πf because ∫cos θ sin θ dθ dφ over the upper hemisphere is π. Therefore f = ρ/π gives reflected fraction ρ. Drawing a cosine-weighted direction with p = cos θ/π makes f cos θ/p exactly ρ. This cancellation explains the existing attenuation-only Lambertian path.

The new evaluation interface exposes the uncancelled expression for direct lighting and comparisons. The original book sampler still supports its configured mixture and hemisphere modes. Use [lambertian.json](../../scenes/brdf/lambertian.json). A white Lambertian inside a constant white environment should resolve to white for an unobstructed first bounce.

See [PBRT diffuse reflection](https://pbr-book.org/4ed/Reflection_Models/Diffuse_Reflection).
