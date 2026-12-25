# Ring caustic experiment

[Paper and Rust side by side](../benchmarks/ring/comparison.png) · [Full Rust frame](../benchmarks/ring/ring.png) · [Computed paths](../benchmarks/ring/paths.png) · [Basin maps](../benchmarks/ring/basins.png) · [Transport](../benchmarks/ring/transport.png)

## Findings

**Geometry passed.** The 128 × 16 unassisted grid recovered three visible paths using both residuals. The separate horizontal bisection test found a fourth stationary point above the rim. The largest distance to the hand-rounded tube markers was 0.002030, inside 0.003. [Coordinates and residuals](../benchmarks/ring/fixed.json) are measured before matching with the marker scene.

**Transport passed the tested controls.** The endpoint differential agrees with re-solving in two emitter directions. The planar mirror integral and synthetic two-root experiment passed. At 80 × 60 with four seeds and 8 spp, the one-trial unique estimator missed about 34% of the mean compared with a separate 512 spp uniform Bernoulli estimate of 0.02061. These are empirical tests. A finite discovery procedure can miss branches, direction tolerances can merge close solutions, and the reference has noise.

| Method | Mean linear RGB ± SE | Pixel RMSE ± SE | Largest retry count |
|---|---:|---:|---:|
| Filtered PT | 0.06795 ± 0.06795 | 3.51421 ± 3.44953 | — |
| Uniform Bernoulli | 0.02089 ± 0.00018 | 0.02378 ± 0.00053 | 49 |
| Guided mixture | 0.02103 ± 0.00038 | 0.04456 ± 0.01040 | 181 |
| Unique 1 | 0.01358 ± 0.00007 | 0.02130 ± 0.00018 | — |
| Unique 4 | 0.01844 ± 0.00003 | 0.01127 ± 0.00012 | — |
| Unique 16 | 0.02040 ± 0.00006 | 0.00984 ± 0.00050 | — |

[Per-run counters](../benchmarks/ring/runs.json) and [aggregate statistics](../benchmarks/ring/metrics.json) include an initial time estimate from pilot throughput. Wide timing variation made those targets unreliable. Use the separate [timed batches](../benchmarks/ring/timed.json) for elapsed comparisons. They stop after the first complete batch crossing 0.40 s of render time per replicate. File I/O, setup and process startup are excluded. The first observed RMSE under 0.02 is a noisy crossing, with null for no crossing.

**Visual reproduction is close.** The shadow, cusp and arcs align with Figure 4a. Gold is warmer and isolated bright samples remain. The paper panel is the published 500 × 375 display image. No linear paper buffer was available for a numerical comparison. The physical frame took 212.823 seconds for 77,760,000 primary samples on 12 Rayon workers. There were 17,523,802 visible primary SMS successes, 50,877,438 repeat walks and a maximum of 1,232 repeats. No retry cap or geometry clamp was applied. The histogram's last bin includes 16 and above. The path illustrations used 96 spp each to check the marker positions. Their imported preset remains 5,000 spp.

## Run in PowerShell

Use the repository root. These commands use Cargo's default target directory. Set $bin to the corresponding release directory if CARGO_TARGET_DIR is set. The recorded runs used target/engine/release. The renderer and diagnostics run without Mitsuba or Python.

~~~powershell
cargo test --offline --test ring three_mirrors -- --nocapture
cargo run --offline --example ring_import
cargo test --offline --lib --test ring --test partition
cargo fmt --check
cargo clippy --offline --all-targets -- -D warnings
cargo build --offline --release --bin Render --example ring --example transport
$bin = "target/release"
$b = "$bin/examples/ring.exe"
$t = "$bin/examples/transport.exe"
$r = "benchmarks/ring"
$s = "scenes/ring/ring.json"
$env:RAYON_NUM_THREADS = "12"
& $b fixed
& $b replay 0.42 0.55 angle
& $b replay 0 0 mapped notebook
& $b replay 0.42 0.55 direct endpoints 4.218 0 -3.074 -11.982 10 8.050
& $b count
& $b basin
& $b basin mapped
& $b fractal
& $t $s 120 4 42 12 "$r/smoke/preview.f32" combined uniform 0
~~~

The small diagnostics write into the smoke subdirectory. For publication sizes run the following commands.

~~~powershell
& $b count full
& $b basin full
& $b basin mapped full
& $b coverage full
& $b coverage mapped full
& $b fractal full
& $t $s 720 200 42 12 "$r/ring.f32" combined uniform 0 | Set-Content "$r/full.json"
& $t scenes/ring/ring_paths.json 500 96 42 12 "$r/markers.f32"
& $t "$r/solved_paths.json" 500 96 42 12 "$r/solved.f32"
& $t $s 320 48 42 12 "$r/pt.f32" filtered_pt uniform 0
& $t $s 320 48 42 12 "$r/sms.f32" sms_only uniform 0
& $t $s 80 8 71 12 "$r/biased.f32" sms_only uniform 4
& $t $s 80 8 71 12 "$r/guided.f32" sms_only guided_mixture 0
python benchmarks/ring/compare.py experiment $t
python benchmarks/ring/compare.py timed $t
~~~

The regular offline CLI also accepts `cargo run --release -- scenes/ring/ring.json --threads 12 --output target/ring.png`. Its standard display transform can differ from the comparison. The plotting script uses NumPy, SciPy and Pillow. To regenerate the paper panel, place the [original PDF](https://d38rqfq1h7iukm.cloudfront.net/media/papers/Zeltner2020Specular.pdf) at target/sms-ref.pdf and install PyMuPDF. Object 496 in that edition is Figure 4a. The script also accepts the extracted target/panel496.png. Keep the authors' attribution with the panel.

## Implementation notes

- The four XML files and the EXR came from the local Downloads folder. The EXR arrived beside the XML and was copied into scenes/ring/input/textures. The local generate_plots_simple.py, generate_plots_normalmapped.py and generate_fractal.py were read as specifications. The independent Rust oracle only runs in tests. See the [manifest](../scenes/ring/manifest.json) for XML lines, runtime IDs, wrappers and roles. The subset adapter disables DTDs, supports default overrides such as `-- spp=8` and expects the supplied scene structure. Reimport without overrides to restore defaults. The ordinary notebook scenes keep their path integrator.
- Conventions follow [Zeltner, Georgiev and Jakob (2020)](https://rgl.epfl.ch/publications/Zeltner2020Specular) and the [pinned implementation](https://github.com/tizian/specular-manifold-sampling/tree/1f0e40342a8760450d5aa6202ea096feaa70256a). The physical camera points from (0,40,40) to the origin, +X right. Its 28° horizontal field becomes 21.183513° vertical. The imported camera uses axial clip planes. The recorded render preceded enabling explicit clipping, with all visible geometry inside those planes. Display PNGs use a 0.5-pixel Gaussian on averaged linear pixels, then unit exposure and sRGB. This approximates Mitsuba's sample splatting. Raw RGB is headerless row-major little-endian float32 without filtering. The default notebook mirror uses white, Au uses constant RGB (1,0.766,0.336) on both sides. There is no wavelength or grazing-angle variation in this approximation.
- Radius 10, open height 4 and the rotated seam define a periodic chart with area 80π. The analytic wall is shared by camera rays, BVH, light sampling and the solver. The existing affine quad uses exact [0,1] edge tests. The emitter faces down, radiance 70000 and area 0.04. Path tubes only enter the two illustration worlds. The Newton walk reprojects from the receiver onto the analytic cylinder and halves failed steps. Visibility checks the ordered scene hits after convergence. Direct UV Newton instead backtracks on residual. The angular form switches polar axis near the pole. This is a Rust implementation with different floating point and sampling sequences.
- The EXR supplies linear signed slopes through (2 RGB − 1).xy / (2 RGB − 1).z, folding the plugin's two minus signs together. One wrapped tile, no vertical flip, pixel-center bilinear interpolation with clamped edges. Normalize the perturbed normal and project the tangent into its plane. The code differentiates interpolation analytically within a cell. It retains outward geometry inside the ring. The optional two-stage proposal freezes the initial slope in a smooth walk then refines against the actual map. Both proposal mixtures keep 25% uniform support.
- For fixed x,y the chart differential is −Jq⁻¹ Jy along orthonormal emitter axes. Its absolute determinant times 80π converts emitter area to wall area. Multiply by |ng·normalize(x−p)| / distance², receiver cosine and albedo/π, mirror tint, radiance and reciprocal endpoint density 0.04. One light is selected with certainty. The combined integrator suppresses the covered suffix even if its primary walk failed. Other PT paths remain. The isolated modes compare only camera → floor → ring → emitter. Unique sampling sums distinct visible roots. Bernoulli returns zero on primary failure and multiplies a success by the number of fresh proposals through the first repeat, including failures. It uses no extra seed PDF correction.
- Diagnostics use the notebook floor as receiver, integer film samples (161,75) and (37,140) from legacy NumPy seeds 38 and 1, divided by (250,187). Rust StdRng seed 0 fixes one emitter sample. Count rays use per-pixel seeds and 50 attempts. The 250 × 187 map skips 9,539 rays and finds three visible roots at 1,817 pixels. This is finite discovery. The smooth discovery walk uses angular constraints, mapped discovery and both basin grids use half vectors. Each uses 500 discovery starts, 20 iterations, residual 1e−5 and direction matching |1−dot| < 1e−5. Physical rendering uses 1e−4 direction matching. The smooth and mapped grids had 4,003 and 369,131 failed walks respectively. Neither grid added a new ID after discovery.
- Raw .i32 labels are little-endian row-major. −1 means failure, −2 skipped, −3 occluded. New roots receive fresh nonnegative IDs flagged in JSON. The inclusive grid stores u across columns and v down rows. Random surface samples consume [v,u]. Residual files contain one float32 per seed. Replay history contains u, v, residual, condition estimate and step multiplier. The independent cubic control uses 100 steps on [−2,1.5] × [−1,1].

## Coverage and measured time

At the [smooth notebook endpoint](../benchmarks/ring/simple_coverage.json) the uniform and guided proposals found all three roots with 8,162 and 5,313 visible successes per 10,000 trials. At the [mapped endpoint](../benchmarks/ring/normalmapped_coverage.json), uniform, guided and frozen-slope proposals found all five with 4,200, 4,704 and 6,699 successes. These are local half-vector experiments. The full smooth render uses angular constraints and uniform seeds.

| Method | Mean elapsed s | Timed RMSE ± SE | Replicates below 0.02 at least once |
|---|---:|---:|---:|
| Filtered PT | 0.519 | 0.48684 ± 0.05127 | 0/4 |
| Uniform Bernoulli | 0.439 | 0.01682 ± 0.00317 | 3/4 |
| Guided mixture | 0.451 | 0.02186 ± 0.00387 | 2/4 |
| Unique 1 | 0.424 | 0.01999 ± 0.00030 | 3/4 |
| Unique 4 | 0.439 | 0.01126 ± 0.00053 | 4/4 |
| Unique 16 | 0.472 | 0.01396 ± 0.00219 | 4/4 |

Uniform first crossed at 0.183, 0.163 and 0.442 seconds in its three successful replicates. Unique 4 crossed at 0.332, 0.077, 0.195 and 0.034 seconds but underestimates mean energy in the fixed-sample experiment. Avoid generalizing runtime rankings from these small frames. See the [count images](../benchmarks/ring/counts.png), [failed seed trace](../benchmarks/ring/replay.txt) and [test output](../benchmarks/ring/tests.txt).
