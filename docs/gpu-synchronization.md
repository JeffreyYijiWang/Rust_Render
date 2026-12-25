# Synchronization and timing

wgpu submits compute batches, copies results to a staging buffer and polls for mapping completion before reading. Mapped views must be released before unmapping. Timestamp queries, when available, measure device work separately from host submission and waiting.

The Vulkan implementation serializes acceleration builds and dispatches with queue completion waits. Buffers read by the host use coherent memory. Handles and backing allocations must remain alive through their final submission. Rust owners manage teardown of Vulkan resources around unsafe API calls. The conservative waits simplify ownership and reduce queue overlap.

Device wall time includes synchronization. It is a different measurement from wgpu timestamp duration. Initialization, shader compilation, upload, readback and output costs matter for small jobs. Viewer previews add transfers. See [comparison methodology](cpu-gpu-comparison.md).
