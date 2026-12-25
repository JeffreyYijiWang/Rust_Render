# Linear accumulation

One RGB sum in f64 occupies 24 bytes on the CPU. The fully sampled uniform framebuffer has one global count. Incremental UI updates add four bytes per pixel for counts so unfinished tiles use their own denominator. Adaptive mode adds 24 bytes per pixel for the Welford state. A display image uses four bytes per pixel. Staging, spare tiles and snapshots add to those figures.

Workers start from each pixel’s prior sum and append samples in ascending index order. They never merge unweighted averages. Zero samples resolve to black. Exposure multiplies the average by two raised to the stop value. The next steps are linear, Reinhard or ACES approximation, followed by gamma 2, gamma 2.2, sRGB or linear transfer. Set --invalid-pixels to mark invalid display inputs magenta. The integrator already sanitizes some invalid contributions.

wgpu stores RGB sums and count in a 16-byte vector. The compute display shader loads the current count alongside the color. The renderer limits sample indices to 32 bits. Very long runs eventually encounter f32 precision limits. Repeated display changes leave the sums untouched.
