# Scene files

Start with [one sphere](../scenes/single.json) or [multiple lights and a triangle](../scenes/transport.json). The existing book scenes use the same parser. Image paths resolve relative to the JSON file.

Camera controls include image_width, optional image_height, aspect_ratio, samples_per_pixel, max_depth, lookfrom, lookat, vfov, focus_dist, defocus_angle and shutter_open through shutter_close within [0,1]. Background accepts linear RGB. The materials dictionary maps names to definitions. Objects refer to those names. For a triangle, q is the first vertex and u and v are edges from it. A quad fills the corresponding parallelogram.

Example optional renderer block

```json
{"renderer":{"backend":"rayon","threads":4,"tile_size":16,"seed":42,
 "acceleration":"sah","leaf_size":4,"integrator":"mis","roulette":5,
 "progressive":true,"batch_size":4,"format":"png","stats":true}}
```

Unknown renderer fields fail deserialization. Enum values use kebab-case. Backend choices are sequential, rayon, crossbeam, hybrid, gpu, vulkan-rt and auto. Device options include gpu (index), workgroup_size (string), rt_mode (query or pipeline) and allow_fallback. See [settings](../src/settings.rs) for defaults. CLI values take priority and boolean switches enable options. Preview caps width at 320, samples at 8 and depth at 8 before explicit dimension and quality overrides.

Output uses P3 by default or PNG for a .png destination. Select P6 explicitly for binary PPM. Linear disables the square root display transform. All three formats clamp to 8-bit channels. Checkpoint writes intermediate CPU previews named by accumulated sample count. These are display files, unsuitable for resuming linear accumulation.
