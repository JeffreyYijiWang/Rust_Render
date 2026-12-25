# Reproducing the measurements

Run from the repository root. Choose a fresh copy of the benchmark output directory before repeating the Python sweeps if you need to preserve earlier results. The scripts overwrite their named CSVs, charts and images. The Rust comparison creates a timestamped directory.

```powershell
$env:CARGO_TARGET_DIR = "$PWD\target\engine"
cargo test --all-targets
cargo test --all-targets --all-features
cargo clippy --all-targets --all-features -- -D warnings
cargo bench --bench kernels
cargo run --release -- --bench scenes/final_preview.json 1,2 3
cargo build --release
python -m pip install psutil numpy pillow
python benchmarks/measure.py target/engine/release/Render.exe --width 48 --samples 2 --threads 2 --rounds 3
python benchmarks/convergence.py target/engine/release/Render.exe
cargo build --all-features
python benchmarks/measure.py target/engine/debug/Render.exe --devices --width 64 --samples 8 --rounds 2
target/engine/debug/Render.exe scenes/transport.json --benchmark-all --width 32 --samples 128 --depth 6 --threads 2
```

The original [scaling chart](../benchmarks/results/reference/report.html) compares Rayon worker counts. The new --benchmark-all compares full linear frames. Trial 0 warms each configuration and trials 1–3 are measured. CPU engines persist across trials. Device initialization occurs on each call. A skipped backend indicates a capability or build issue. Inspect stderr.

For timing comparisons rebuild all features in release mode, keep power and cooling stable and repeat after other jobs finish. Use Windows Performance Recorder and Analyzer as described in the [README](../README.md#cpu-profiling-on-windows). On Linux use a profiling build and run `perf record -g -- target/profiling/Render scenes/transport.json --preview --output profile.png` followed by `perf report`. Sampling helps identify hot call stacks. Collect timing separately with profiling disabled.

[Analysis](performance-analysis.md) · [CPU and device errors](cpu-gpu-comparison.md) · [Gallery](rendering-gallery.md)
