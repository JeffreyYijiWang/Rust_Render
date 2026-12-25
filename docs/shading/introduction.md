# Material lab

The same JSON scene can exercise empirical direct shading, analytic BRDFs, rough transmission and the original book materials. Start with [the model comparison](material-comparison.md) and [validation](validation.md).

The parser constructs named, immutable material objects. At a hit, [Material::surface](../../src/materials.rs) can produce a compact value containing texture-resolved parameters and a local frame. [Surface::evaluate and sample](../../src/brdf/lobes.rs) share the same mixture density. Legacy dielectric, fuzzy metal and volume scattering retain their book estimators. The CPU integrator supports the original path sampler for Lambertian as well as the new closure. Geometry and shading can therefore evolve separately.

| Topic | Reference |
|---|---|
| Light transport | [Equation](rendering-equation.md), [sampling](importance-sampling.md), [energy](energy-conservation.md) |
| Traditional reflection | [Lambert](lambertian.md), [Phong](phong.md), [Blinn](blinn-phong.md) |
| Microfacets | [Theory](microfacet-theory.md), [GGX](ggx.md), [Fresnel](fresnel.md), [Smith](smith-geometry.md), [Cook–Torrance](cook-torrance.md) |
| Principled materials | [2012 reflection](disney-brdf.md), [2015 transmission and volume transport](disney-bsdf.md) |

## Texture inputs

Declare named textures in the existing textures dictionary. Bind base_color_map, metallic_map, roughness_map, normal_map, emission_map, specular_map, anisotropic_map, clearcoat_map, clearcoat_roughness_map, sheen_map or transmission_map by name. For example, `"base_color_map":{"texture":"paint","color_space":"srgb"}`. Color and emission image maps default to sRGB. Decoding happens before bilinear filtering. Data maps stay linear and scalar parameters use the red channel. Map values replace parameters. Clearcoat roughness is inverted to gloss. Use uv_scale and uv_offset pairs for coordinates. Use wrap and bilinear in the image definition. Legacy texture interpretation is unchanged.

Tangents follow a horizontal axis perpendicular to the geometric normal and world up, with a pole fallback. Rotate with tangent_rotation in degrees. Normal maps transform RGB from [0,1] to [−1,1]. The geometric normal still controls legal sides. This procedural basis is approximate for arbitrarily oriented UV islands. There is no displacement, ambient occlusion multiplication or shading-normal energy correction.

## Devices

[Shared shader math](../../shaders/brdf.glsl) operates in the same local frame. build.rs translates its restricted declarations into WGSL and compiles Vulkan stages using glslc. An advanced device record uses three 64-byte blocks with parameters, sampling switches and emission. Old records keep their 64-byte layout. The flag values use exactly representable small integers in float lanes. The device paths use f32 and different random streams. Named advanced parameter maps, HDR backgrounds and BRDF diagnostic modes require CPU rendering.
