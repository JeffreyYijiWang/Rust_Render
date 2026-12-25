# GGX and visible normals

For slope widths ax and ay the anisotropic distribution is 1 / (π ax ay ((h.x/ax)² + (h.y/ay)² + h.z²)²). Equal widths reduce to the isotropic Trowbridge–Reitz form. Width starts from perceptual roughness squared. Sampling the projected NDF uses a uniform azimuth and radial slope sqrt(u/(1−u)), stretched by the widths.

The visible-normal sampler follows [Heitz (2018)](https://jcgt.org/published/0007/04/01/). Stretch the view vector by (ax,ay,1) and normalize. Build a tangent disk facing that vector. Sample a disk and warp the second coordinate toward the visible hemisphere boundary by a factor determined by the stretched view cosine. Reproject onto the hemisphere, stretch the resulting normal and normalize. Its density is D(h) G₁(v) max(0,v·h)/v.z. The directional reflection PDF still needs the reflection Jacobian.

Use --brdf-sampling ndf or vndf. Beckmann, cosine-power and GTR1 always use their own NDF proposals under either importance option.
