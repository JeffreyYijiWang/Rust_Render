# Disney reflection, 2012

The [Burley course notes](https://media.disneyanimation.com/uploads/production/publication_asset/48/asset/s2012_pbs_disney_brdf_notes_v3.pdf) combine separate artist controls for diffuse response, specular reflection, fabric sheen and clearcoat. The implementation exposes each in [Components](../../src/brdf/lobes.rs). Select disney for this reference family.

For h = normalize(l+v), define FL = (1−l.z)⁵, FV similarly, and x = roughness × (l·h)². Define B(a) = (1+(a−1)FL)(1+(a−1)FV). Burley diffuse equals base × B(0.5+2x)/π. The local approximation for scattering beneath the surface substitutes 1.25 × (B(x)(1/(l.z+v.z)−0.5)+0.5). Interpolate these responses by subsurface. Both are reduced by 1−metallic. This operation never moves a path to another surface location.

Divide base color by its 0.3/0.6/0.1 luminance to obtain a tint, falling back to white for black. Specular tint blends white toward that tint. Dielectric F₀ is 0.08 × specular × tinted color, blended toward base by metallic. Primary reflection uses anisotropic GTR2 with aspect sqrt(1−0.9 anisotropic). Divide α by aspect along the tangent and multiply it along the bitangent. α starts at roughness². The original masking remap uses isotropic (0.5 + 0.5 roughness)². Sheen adds a tinted grazing highlight proportional to (1−v·h)⁵.

Clearcoat scales a second lobe by 0.25 × clearcoat. Its GTR1 distribution is (a²−1)/(π log(a²)(1+(a²−1)h.z²)) with a = 0.1−0.099 clearcoat_gloss. The reflection uses Schlick with F₀ = 0.04 and separable GGX masking width 0.25. Inverse sampling gives h.z² = (1−a^(2u))/(1−a²).

This version uses modern visible-normal sampling as a proposal. It does not change the reference evaluation to compensate for energy loss or the extra light added by sheen and coat. Numeric floors, procedural tangent orientation and RGB transport are implementation choices. See [anisotropy](../../scenes/brdf/anisotropic_grid.json), [clearcoat](../../scenes/brdf/clearcoat_grid.json) and [sheen](../../scenes/brdf/sheen_grid.json).
