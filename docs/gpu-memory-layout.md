# Device layout

[Packed scene records](../src/packed.rs) use arrays of four 32-bit lanes to match shader offsets. Material indices replace CPU pointers. A material occupies four vectors, with parameters for scattering, emission and optional texture data. Image texels are packed as RGBA8 words. Noise tables share the texture word buffer. Primitive ordering and light references must stay consistent after BVH construction.

A four-component f32 accumulation buffer requires 16 × width × height bytes. For 121 × 97 pixels the compute output and staging buffer each occupied 187,792 bytes. Input buffers, alignment, driver allocations and acceleration structures are extra. Vulkan also needs build scratch, instance descriptors and pipeline binding records. Reported buffer totals cannot establish total driver residency.

Review host structs and both shader representations together whenever changing fields. Check upload size against adapter limits before increasing resolution or loading larger textures.
