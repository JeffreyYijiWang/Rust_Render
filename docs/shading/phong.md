# Phong

[Phong’s original paper](https://users.cs.northwestern.edu/~ago820/cs395/Papers/Phong_1975.pdf) introduced an empirical highlight around the mirror reflection. The classic teaching variant here sums ambient × ka × base, diffuse × kd × cos θ and specular × ks × max(R·V,0)^s. The highlight already represents directional intensity. No extra cosine multiplies it. The ambient term is applied once, and this material terminates the path. Use [classic_phong.json](../../scenes/brdf/classic_phong.json).

With normalized true (the default), the diffuse term is kd × base / π. The specular coefficient (s+2)/(2π) follows from integrating cos^s θ × cos θ at normal incidence. The material checks per-channel diffuse plus specular reflectance. The density for drawing a direction around the mirror vector instead has coefficient (s+1)/(2π), since it integrates without the cosine. Inverting the CDF gives cos θ = u^(1/(s+1)). A sample below the surface contributes zero.

[Normalized scene](../../scenes/brdf/phong.json) · [Exponent sweep](../../scenes/brdf/shininess_grid.json)
