# Rayon

Engine construction creates a pool sized by the thread setting. Parallel iteration splits mutable tile buffers into disjoint jobs. Idle workers can steal pending work. The coordinator collects a wave before merging so a long tile can delay publication. The comparison driver reuses the engine over trials.

```sh
cargo run --release -- scenes/transport.json --backend rayon --threads 2 --tile-size 16 --preview --stats --output rayon.png
```

For thread scaling with the original row workload, run the [HTML benchmark](../README.md#benchmark-cpu-scaling).
