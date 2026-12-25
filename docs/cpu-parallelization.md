# Choosing a CPU renderer

Use sequential to verify the estimator, [Rayon](rayon.md) for a general starting point, [Crossbeam](crossbeam.md) to experiment with explicit work queues or [hybrid](hybrid-renderer.md) to combine work stealing and coordinator messages. All use the same pass and tile computation. No scheduler changes light transport.

Start with 16 × 16 tiles. Compare 8, 16, 32, 64 and 128 on the same image. A tile larger than the image leaves only one task. Small tiles create more opportunities to balance expensive regions at the cost of additional scheduling and copy overhead. Keep seed, samples, resolution and depth fixed. See [thread ownership](multithreading.md) and [measurements](performance-analysis.md).
