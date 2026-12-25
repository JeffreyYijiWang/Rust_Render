# Adaptive CPU sampling

```sh
cargo run --release -- scenes/transport.json --adaptive --min-samples 16 --max-samples 128 --batch-size 4 --variance-threshold 0.002 --relative-threshold 0.01 --output adaptive.png
```

Each pixel tracks count, mean luminance and the sum of squared deviations using Welford updates. At a batch boundary the estimated standard error is sqrt(M2 / (n × (n − 1))). Once at least two and the configured minimum samples have arrived, a pixel stops when that error is within the absolute threshold plus the relative threshold times absolute mean luminance. The absolute term protects dark regions. The frame stops when every pixel converges or the sample cap is reached.

Adaptive and timed sequences use independent jitter because an early prefix of an ordered stratified sequence can miss part of a pixel. Data-dependent stopping can still bias results or miss rare bright paths. Use a uniform high-sample run as a quality reference. --debug-view samples shows relative count. --debug-view variance displays luminance standard deviation. These diagnostics are CPU modes.
