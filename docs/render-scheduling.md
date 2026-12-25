# Interactive scheduling

Window input updates a single desired camera state. A capacity-one channel wakes the coordinator. The coordinator snapshots the newest request, then releases the lock before tracing. New requests increment the generation and cancel outdated work. Publication and presentation both check the generation. In-flight workers finish or abandon their private scratch tiles before the next view is installed.

CPU tiles run through the existing Engine. The UI defaults to hybrid unless the scene or CLI selects another backend. Rayon pools persist across camera movement. Crossbeam worker scopes and hybrid coordinator scopes are still created per wave. Select --tile-order center_out, scanline, checkerboard, random or dynamic. Dynamic relies on the selected scheduler’s work distribution. A bounded wave clips partial edge rectangles. Each pixel has a deterministic stream regardless of ordering.

The coordinator publishes completed passes and intermediate CPU waves to a replaceable frame slot. CPU publication copies linear data at a limited rate. The UI resolves the current image into a reusable display buffer. Intermediate updates can be dropped if the UI lags. The final frame replaces older frames. One pending screenshot is allowed while the writer runs. Shutdown cancels work and joins the coordinator and encoder.

See [CPU parallelization](cpu-parallelization.md) and [accumulation](accumulation.md).
