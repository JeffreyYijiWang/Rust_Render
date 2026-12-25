# Blinn–Phong

[Blinn (1977)](https://www.microsoft.com/en-us/research/wp-content/uploads/1977/01/p192-blinn.pdf) describes reflection using a distribution of microfacet orientations. The familiar empirical version raises the normal/half-vector cosine to the shininess power. Select normalized false for the [direct example](../../scenes/brdf/classic_blinn_phong.json).

The normalized version uses D = (s+2) h.z^s / (2π), multiplies by Fresnel and Smith masking, and divides by 4 v.z l.z. For the Smith approximation the equivalent slope width is sqrt(2/(s+2)). This is a GGX masking approximation. Sample h.z = u^(1/(s+2)) so p(h) = D h.z. Convert it to a directional PDF by dividing by 4|v·h|.

A small light-direction change θ moves the half-vector about θ/2. Using log cos θ ≈ −θ²/2 suggests a Blinn exponent about four times the Phong exponent for similar width. [Matched example](../../scenes/brdf/matched_width.json) pairs 128 with 32. Fresnel, masking and area-light extent still affect the result.
