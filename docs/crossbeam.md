# Crossbeam

Scoped threads borrow the pass for the duration of a wave. Bounded channels convey work and completed tiles. Ownership of mutable buffers moves through the scheduler. A worker cannot write a rectangle concurrently with the coordinator consuming it. The bounded wave limits queued work even at large resolutions.

```sh
cargo run --release -- scenes/transport.json --backend crossbeam --threads 2 --tile-size 16 --preview --stats --output crossbeam.png
```

Worker creation per wave can dominate cheap workloads. Compare against Rayon at the same thread count and increase tile size before assuming the queue is the bottleneck.
