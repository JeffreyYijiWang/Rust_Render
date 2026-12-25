# Adapter selection

```sh
cargo run --features gpu,vulkan -- --system-info --list-gpus
cargo run --features gpu,vulkan -- --gpu-info --gpu 0
```

Use the printed adapter name as well as the index. wgpu and Vulkan enumerate devices independently. Device indices may change after driver updates. The CPU build has no device enumeration dependency. Request auto to try Vulkan, then compute, then Rayon. An explicit device error terminates rendering unless --allow-fallback permits CPU recovery.

[Captured capabilities](../benchmarks/results/adapters.txt) include an NVIDIA GeForce RTX 4070 Laptop GPU and Intel integrated graphics. The NVIDIA device exposed acceleration structures, buffer device addresses, ray queries and RT pipelines. The 8,335,130,624-byte local heap is capacity. Current budget and usage can vary. Only the NVIDIA device was exercised for renders.
