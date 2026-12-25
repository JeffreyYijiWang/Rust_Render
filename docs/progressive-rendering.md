# Progressive rendering and recovery

```powershell
cargo run --release -- scenes/single.json --progressive --batch-size 4 --increasing --checkpoint-file target/state.bin --checkpoint-interval 15 --output first.png
cargo run --release -- scenes/single.json --resume target/state.bin --samples 64 --output continued.png
cargo run --release -- scenes/transport.json --time-budget 5 --batch-size 1 --output timed.png
```

Fixed passes use the requested batch size. Increasing CPU passes start at one sample and double up to the batch limit. The last pass stops at the exact target. A time budget is checked between batches so expensive batches can overrun. Continuous interactive rendering uses a very large sample ceiling and stops on window close. Offline continuous rendering needs a time budget.

--checkpoint produces numbered intermediate CPU PNGs. --checkpoint-file stores a resumable CPU state at complete pass boundaries, including the first and last passes. The interval defaults to 30 seconds. The binary RUSTPT01 header contains an identity fingerprint, dimensions, sample index and moment count, followed by little-endian sums and optional moments. Writes use the same atomic replacement mechanism as output files. A checkpoint is separate from the final image.

Use the same scene, camera, seed, sampling settings and integrator to resume. The fingerprint includes the scene description and referenced image bytes. Changing a CLI sample target works for independent jitter. Stratification depends on the target and requires the original sample count. Use the same build for reproducibility. These checkpoints are local working files and depend on the original JSON. Do not use the same path for state, input and output.
