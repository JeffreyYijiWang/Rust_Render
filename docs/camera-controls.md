# Camera and display controls

| Pixels shortcut | Effect |
|---|---|
| W / S, A / D, Q / E | Forward/back, left/right, down/up |
| Left Shift / Ctrl | Fast / slow movement |
| Arrow keys or right drag | Rotate in place |
| Alt + left drag | Orbit the target |
| Middle drag / wheel | Pan / change speed |
| Equal / minus | Narrow / widen field of view |
| Brackets / comma and period | Defocus angle / focus distance |
| Space / R / Home | Pause or resume / reset samples / restore camera |
| L / P | Reload JSON / save a snapshot |
| F / Tab / Esc | Fullscreen / statistics / release capture or close |
| 1, 2, 3, 4 | Sequential, Rayon, Crossbeam, hybrid |
| 5, 6 | wgpu, Vulkan in the selected RT mode |
| B, N, H, J, M | Original integrator, normals, albedo, depth, power MIS |
| T, G, Z / X, I | Cycle tone mapping, transfer function, adjust stops, flag invalid colors |

Movement uses elapsed seconds, smoothed velocity and quaternion rotation. Pitch stays clear of the up axis. Adjust --movement-speed, --sensitivity, --scroll-sensitivity, --damping and --capture-mouse. Motion uses one sample at reduced scale and depth. After the idle threshold the full camera is restored at the configured render scale. Window resizing scales the display independently.

P writes the image at render resolution without window decorations, using the chosen --output path. A .ppm destination selects binary PPM. Use a .png filename otherwise. Each save replaces the previous snapshot. The minifb key set includes navigation, pause, reload, saving, exposure, transfer functions, integrators and backend switching. Use Pixels for fullscreen and lens controls.
