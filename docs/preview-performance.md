# Phase 24 validation on Windows

An existing full-resolution render was active. Use these runs to reproduce functionality and inspect costs under load. Collect repeated runs on an idle machine before making speedup claims.

## Window tests

These are saved images from timed preview sessions. They capture the rendering area without desktop content or title bars. The device was an RTX 4070 Laptop GPU. Window validation used a debug build with all features. The first presentation timer for Pixels starts after surface creation. For minifb it starts before window setup.

| Path | Render size | Samples | First presentation | Snapshot |
|---|---:|---:|---:|---|
| Pixels and hybrid CPU | 96 × 64 | 8 | 0.1251 s | ![Hybrid](../benchmarks/images/preview-hybrid.png) |
| minifb and hybrid CPU | 96 × 64 | 8 | 0.1570 s | ![minifb](../benchmarks/images/preview-mini.png) |
| Vulkan query | 96 × 64 | 8 | 1.0830 s | ![Query](../benchmarks/images/preview-query.png) |
| Vulkan RT pipeline | 96 × 64 | 8 | 1.4696 s | ![Pipeline](../benchmarks/images/preview-pipeline.png) |
| Direct wgpu compute | 192 × 128 | 32 | 1.5269 s | ![Compute](../benchmarks/images/preview-compute-final.png) |

The two CPU images matched byte for byte. The direct compute snapshot matched the offline wgpu PNG with batch size one. The shared GPU accumulation buffer occupied 393,216 bytes. The matching SHA-256 digest was 5E44A7BEF843E699165AADDF44F44CAC40BBADDB2C40C2B4B6EE0D61625D0310. This comparison covers the saved image. It does not compare the physical display transfer function.

The [18-second continuous window test](../benchmarks/results/preview-window.txt) used a private JSON copy, one hybrid worker and 48 × 26 pixels. Five valid camera edits reloaded successfully. One broken edit reported a parse error and kept the scene. The final generation completed 277 spp before the timed snapshot. The measured presentation rate across 724 intervals was 40.44 FPS, with a 68.22 ms 99th-percentile interval. The path tracer averaged 35.2 samples per pixel per second for the last generation. [Process RSS samples](../benchmarks/results/preview-rss.csv) peaked at 411,725,824 bytes. The main linear image and count array used 34,944 bytes. Device setup, libraries and runtime allocations contribute to process memory. A short validation run cannot establish long-term memory stability.

## Offline tests

The regular CPU release output for single.json at width 32, four samples and two threads matched the pre-change PPM. A checkpoint at four samples, resumed to sixteen, produced the same PNG as an uninterrupted sixteen-sample run.

[CPU timings](../benchmarks/results/preview.csv) cover the four CPU schedulers, uniform and adaptive sampling, fixed and growing passes. At 32 × 18 and depth 5, a hybrid run with increasing batches reached its first completed pass in 0.55 ms and 16 spp in 3.64 ms before encoding. Adaptive sampling used 3,316 primary samples versus 9,216 uniform samples at the same cap. This does not imply equal image error. The test uses a small scene with a large background.

## Reproduce

```powershell
$env:CARGO_TARGET_DIR = "$PWD\target\engine"
cargo build --release
python benchmarks/preview.py target/engine/release/Render.exe
cargo build --all-features
python -m pip install psutil
python benchmarks/preview_reload.py target/engine/debug/Render.exe
target/engine/debug/Render.exe scenes/transport.json --interactive --backend gpu --width 192 --height 128 --window-width 576 --window-height 384 --samples 32 --threads 2 --exit-after 5 --output target/window.png
target/engine/debug/Render.exe scenes/transport.json --backend gpu --width 192 --height 128 --samples 32 --batch-size 1 --output target/offline.png
Get-FileHash target/window.png,target/offline.png
```

For the smaller window runs use width 96, height 64, depth 6, 8 samples, two threads, 480 × 320 window and seven seconds. Choose hybrid, hybrid with --window-backend minifb, or vulkan-rt with --rt-mode query or pipeline. For traces and profiling see [performance](performance.md). Manual control latency, worker utilization and long-duration memory trends remain unmeasured.
