# Radiance transport

For an outgoing unit direction v pointing toward the previous path vertex, the reflected and transmitted radiance is

`Lo(v) = Le(v) + ∫sphere f(v,l) Li(l) |n·l| dωl`.

Directions v and l both point away from the hit. In the local frame v.z is positive. Reflection has l.z positive and transmission has l.z negative. The geometric normal, oriented toward the viewer, additionally rejects a shading-normal event crossing the wrong surface side. Colors are linear RGB until the display resolves the accumulated sum.

Drawing l from a density p changes the integral to an expectation of f Li |n·l| / p. The path tracer carries f |n·l| / p into the next vertex. An ideal mirror instead passes a discrete coefficient. At an explicitly sampled area light the integrator traces a visibility ray, evaluates the full BSDF and combines the light and BSDF estimators. Point intensity falls as inverse squared distance. A directional source has constant incident radiance. Both are evaluated directly without a continuous light PDF.

Use top-level lights such as `[{"type":"point","position":[1,4,2],"intensity":[20,20,20]},{"type":"directional","direction":[0,-1,0],"radiance":[1,1,1]}]`. Direction means the propagation direction. CPU environment accepts a relative Radiance HDR filename and samples latitude/longitude on misses. It currently relies on material sampling. An emissive reflective material contributes when hit. For explicit area-light proposals use diffuse_light spheres or quads.

See [PBRT on light transport](https://pbr-book.org/4ed/Light_Transport_I_Surface_Reflection/A_Better_Path_Tracer) and [Ray Tracing: The Rest of Your Life](https://raytracing.github.io/books/RayTracingTheRestOfYourLife.html).
