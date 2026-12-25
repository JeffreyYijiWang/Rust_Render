# Specular suffix estimator

The camera prefix ends at a directly visible Lambertian receiver x. Fix time, ordered caster IDs, branch and a uniform point y on the specified one-sided quad of area A. For local orthonormal emitter displacements s,t let C(u,y) be the tangent constraints at the specular points parameterized by local arc lengths u. Differentiating C = 0 gives two columns du/d(s,t) = −C_u⁻¹ C_(s,t). Only the first two rows move the first vertex x₁. With unit direction w from x to x₁ and orthonormal chart basis B there,

G = |w · ((B du/ds) × (B du/dt))| / |x₁ − x|².

The cross product uses the first two rows of each column. G has units sr per area. For the mirror at z = 0 and equal-height endpoints the linear map is half the identity and G at (1,0,0) is 1/(8√2). The emitter orientation is already in the columns. No additional ordinary light geometry term is needed.

For one visible root, the contribution in radiance is receiver albedo / π × max(n·w,0) × G × A × emitted radiance × chain throughput. Mirrors multiply by reflectance. Each ideal transmitted event multiplies by (1−F) and (η_in/η_out)² in radiance transport. These index factors cancel across an air-to-air slab. The reference filtered path trace samples directions from the cosine distribution, so albedo remains after cancellation. Transmitting deterministically in the filtered estimator requires retaining the transmission probability.

For a primary trial reaching root k with probability p_k, fresh independent trials at the same endpoint take N attempts including the successful repeat. E[N|k] = 1/p_k. A failed primary contributes zero. Root contribution times N therefore has the desired expectation only for isolated regular roots with positive proposal support and accurate matching. A finite Newton budget changes basin mass. A cap on repeat attempts would bias the estimate. The alternative unique-root estimator counts each root once in M trials and has inclusion probability 1−(1−p_k)^M.

The partition used for combined rendering removes only the exact supported primary receiver → specified specular event sequence → selected emitter suffix. It must do this even when the manifold solve fails. All other camera paths retain ordinary transport. The reference assumes static geometry, no medium on these segments and a single named endpoint.

See [Zeltner, Georgiev and Jakob, 2020](https://rgl.epfl.ch/publications/Zeltner2020Specular) and the [reference single-scatter code](https://github.com/tizian/specular-manifold-sampling/blob/1f0e40342a8760450d5aa6202ea096feaa70256a/src/librender/manifold_ss.cpp).
