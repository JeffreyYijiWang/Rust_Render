# Disney-style transmission extensions, 2015

[Burley 2015](https://blog.selfshadow.com/publications/s2015-shading-course/burley/s2015_pbs_disney_bsdf_notes.pdf) motivates integrated reflection, transmission and subsurface transport. This renderer implements a **subset**. Its solid rough dielectric follows [Walter et al.](https://www.graphics.cornell.edu/~bjw/microfacetbsdf.pdf) with a radiance-mode Jacobian. It is not a complete implementation of Burley’s diffusion model.

## Solid interface

Let η = n_next/n_current. Orient h = normalize(v + η l) toward the incident side and reject v·h ≤ 0 or l·h ≥ 0. From Snell’s law the solid-angle change is

`J = η² |l·h| / (v·h + η l·h)²`.

The density is p(h)J. The BTDF is sqrt(base) × (1−metallic) × specular_transmission × (1−F) D G |v·h| J / (η² v.z |l.z|). The extra 1/η² accounts for radiance transport. Reverse transmission therefore obeys scaled reciprocity. There is no bidirectional importance-transport mode. At total internal reflection the transmission proposal fails, and the reflection proposal retains full dielectric Fresnel. The weights do not retry a failed draw.

The CPU tracks up to 31 properly nested solid Disney interfaces. Legacy glass keeps its own independent book behavior. GPU paths use air/material front/back ratios, so nested mixed media are outside device parity. Use ior above one for solid transmission. The exact dielectric Fresnel replaces the older tinted specular control. The model retains the local 2012 diffuse response and uses correlated Smith by default.

## Thin and spatial effects

Thin mode flips the reflected microfacet direction through the tangent plane, leaving the surrounding medium unchanged. The half-vector PDF uses the reflection Jacobian. This is a thin-sheet approximation with one Fresnel factor. Diffuse transmission adds a cosine-weighted back hemisphere using a square-root color tint.

[Volume example](../../scenes/brdf/volume_scattering.json) pairs the refractive boundary with the existing homogeneous constant_medium and isotropic phase function. An exponential free path can scatter at a different location, producing spatial transport. The volume must be explicitly defined. There is no automatic BSSRDF, normalized diffusion kernel or fitted skin profile. The subsurface parameter by itself always stays local.
