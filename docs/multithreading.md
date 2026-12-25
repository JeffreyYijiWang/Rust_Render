# Scheduling and ownership

The coordinator splits a frame or output band into bounded waves of at most eight tiles per worker. Edge tiles clip to the valid dimensions. Each task receives exclusive scratch space initialized from the previous linear sum. The coordinator merges completed rectangles and local counters, preserving each pixel's sample order. Workers only borrow the immutable scene.

Cancellation is cooperative. Ctrl+C sets an atomic flag. In-progress computations may take time to return. CPU progress reports primary sample throughput, traced rays, completed work and estimated time, with periodic output throttling. Intermediate PNG checkpoints use a separate writer with one queued snapshot. A slow disk therefore applies backpressure. No worker writes to the final destination.

The legacy scaling command uses a dedicated row benchmark. For comparisons of the new tile schedulers use --benchmark-all.
