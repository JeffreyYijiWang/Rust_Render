# Interactive window

The default Cargo feature set is empty. Running Render with a JSON path writes an image and exits. Adding --preview alone still produces a reduced offline image. Use --interactive (or the original --viewer) to explicitly request a window. Even a window-enabled binary stays headless unless requested. A JSON preview block never opens a window by itself.

```powershell
$env:CARGO_TARGET_DIR = "$PWD\target\engine"
cargo run --release --features preview -- scenes/transport.json --interactive --threads 4 --output snapshot.png
cargo run --release --features preview,gpu -- scenes/transport.json --interactive --backend gpu
cargo run --release --features preview,vulkan-rt -- scenes/transport.json --interactive --backend vulkan-rt --rt-mode pipeline
cargo run --release --features preview-minifb -- scenes/single.json --interactive --window-backend minifb
```

[Pixels](https://docs.rs/pixels/0.16.0/pixels/struct.Pixels.html) and [winit](https://docs.rs/winit/latest/winit/application/trait.ApplicationHandler.html) handle the main window. minifb is an alternative host-buffer presenter. The preview-minifb feature also compiles the primary UI. With a matching adapter the compute path shares the Pixels device and queue, keeps input buffers and the pipeline across camera changes, and resolves HDR on the GPU. A snapshot requests a readback on a separate thread. Vulkan uses a separate device and copies completed batches through host memory on the coordinator. It recreates its device and acceleration structures on view changes. A minifb window uses staging for all devices.

Example top-level scene property

```json
"preview": {
  "window_backend": "pixels", "window_width": 960, "window_height": 540,
  "target_fps": 60, "render_scale": 1.0, "interactive_scale": 0.35,
  "interactive_depth": 3, "idle_threshold_ms": 200,
  "tile_order": "center_out", "tile_size": 16, "batch_size": 1,
  "tone_mapping": "aces", "gamma": 2.2, "exposure": 0,
  "continuous": false, "show_overlay": true
}
```

CLI overrides take priority. Use --watch for timestamp-based JSON reloads and --debounce-ms for editor save bursts. Reload parses on the coordinator. Correct JSON errors shown in the terminal and reload again. Window configuration is established at launch. Use --exit-after SECONDS for a timed window test.

[Controls](camera-controls.md) · [Scheduling](render-scheduling.md) · [Performance](preview-performance.md)

Timed runs with --exit-after and an explicit --output request one snapshot at timeout. Diagnostic options for the CPU include --debug-view uv, geometric-normals, bounces, nodes, boxes, primitives, variance and samples. The cost views apply a logarithmic scale to per-sample traversal counters.

Camera-only JSON reloads can reuse the existing CPU world. External image textures force a reload to catch edits to referenced files. Geometry or material edits rebuild the world. The file watcher monitors the JSON itself. Use L for external texture changes. A reload restarts accumulation. Use the display shortcuts for changes that preserve samples.
