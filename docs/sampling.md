# Light transport

Outgoing radiance equals emitted radiance plus the hemisphere integral of f × incoming radiance × |n·ω| over solid angle. Monte Carlo estimation averages that integrand divided by the probability density of each sampled direction. Stratification distributes primary samples over equal-area regions of the pixel. Per-sample random streams keep CPU results independent of scheduling.

| Integrator | Purpose |
|---|---|
| normals, depth, albedo | Inspect first hits. Depth uses 1/(1 + distance) |
| path | Use the book sampler including configured importance targets |
| bsdf | Follow material samples |
| light | Estimate direct lighting at the first continuous event |
| nee | Sample an emitter and continue the material path, suppressing overlapping emission |
| balance | Weight each strategy by p/(p+q) |
| mis, power | Use p²/(p²+q²) |

For a uniform sample on a quad of area A, the solid angle density is distance²/(A × absolute light cosine). Sphere proposals sample the visible cone. The light list includes selection probability in its combined density. The closest hit on the shadow ray determines visible emission. Specular events bypass continuous-density weighting. A depth limit truncates long paths. Optional roulette uses survival probability clamped to [0.05,0.95] from maximum throughput and divides surviving weights by that probability.

See [estimator code](../src/integrator.rs) and [measured convergence](../benchmarks/reports/convergence.md).
