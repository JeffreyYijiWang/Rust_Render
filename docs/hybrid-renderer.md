# Hybrid scheduling

Rayon workers compute tiles and Crossbeam carries completions. A coordinator outside the compute pool drains the bounded result channel, so even a one-worker pool can make progress. Only that coordinator updates image state. Completed tiles can be merged before the last job finishes. The wave boundary still limits overlap between waves.

```sh
cargo run --release -- scenes/transport.json --backend hybrid --threads 2 --progressive --batch-size 2 --checkpoint --preview --output hybrid.png
```

This configuration exercises both the completion channel and PNG writer. To measure scheduling separately, omit checkpoint output and compare trial medians in [the benchmark suite](performance.md).
