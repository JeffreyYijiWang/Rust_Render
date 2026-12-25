use crate::{
    hittable::Interval, math::Color, parser::Scene, pdf::Sampler, ray::Ray, settings::Integrator::*,
};
use rand::{RngExt, rngs::StdRng};
#[derive(Debug, Default, Clone, serde::Serialize)]
pub struct Stats {
    pub rays: u64,
    pub shadow: u64,
    pub max_depth: u32,
    pub boxes: u64,
    pub primitives: u64,
    pub nodes: u64,
}
impl Stats {
    pub fn merge(&mut self, b: &Self) {
        self.rays += b.rays;
        self.shadow += b.shadow;
        self.max_depth = self.max_depth.max(b.max_depth);
        self.boxes += b.boxes;
        self.nodes += b.nodes;
        self.primitives += b.primitives;
    }
}
fn weight(a: f64, b: f64, power: bool) -> f64 {
    if a <= 0. {
        return 0.;
    }
    let r = b / a;
    1. / (1. + if power { r * r } else { r })
}
pub fn trace(scene: &Scene, mut ray: Ray, rng: &mut StdRng, stats: &mut Stats) -> Color {
    let c = &scene.camera;
    let mode = scene.settings.integrator;
    let explicit =
        matches!(mode, Nee | Mis | Balance | Power | Light) && !scene.lights.targets.is_empty();
    let power = matches!(mode, Mis | Power);
    let mut throughput = Color::ONE;
    let mut result = Color::ZERO;
    let mut emission_weight = 1.;
    let material = Sampler::default();
    let interval = Interval {
        min: 0.001,
        max: f64::INFINITY,
    };
    for bounce in 0..c.max_depth {
        stats.rays += 1;
        stats.max_depth = stats.max_depth.max(bounce + 1);
        let Some(h) = scene.world.hit(&ray, interval, rng) else {
            let sky = c.background.unwrap_or_else(|| {
                Color::ONE.lerp(
                    Color::new(0.5, 0.7, 1.),
                    0.5 * (ray.direction.normalize().y + 1.),
                )
            });
            result += throughput * sky;
            break;
        };
        let emitted = h.mat.emitted(&h);
        match mode {
            Normals => return 0.5 * (h.normal + Color::ONE),
            Depth => return Color::splat(1. / (1. + h.t * ray.direction.length())),
            Albedo => {
                return h.mat.continuous(&h).map(|x| x.1).unwrap_or_else(|| {
                    h.mat
                        .scatter(&ray, &h, rng, &material)
                        .map_or(emitted, |s| s.attenuation)
                });
            }
            _ => {}
        }
        result += throughput * emission_weight * emitted;
        emission_weight = 1.;
        if bounce + 1 == c.max_depth {
            break;
        }
        if explicit && let Some((law, albedo)) = h.mat.continuous(&h) {
            if let Some((d, p)) = scene.lights.propose(h.p, ray.time, rng) {
                let scatter = law.value(d);
                if scatter > 0. {
                    let shadow = Ray::new(h.p, d, ray.time);
                    stats.shadow += 1;
                    if let Some(light) = scene.world.hit(&shadow, interval, rng) {
                        let w = if matches!(mode, Nee | Light) {
                            1.
                        } else {
                            weight(p, scatter, power)
                        };
                        result +=
                            throughput * albedo * light.mat.emitted(&light) * (w * scatter / p);
                    }
                }
            }
            if mode == Light {
                break;
            }
            let d = law.generate(rng);
            let pdf = scene.lights.pdf(h.p, ray.time, d);
            // Only suppress directly sampled emitters. A specular bounce resets the weight.
            if pdf > 0. {
                emission_weight = if mode == Nee {
                    0.
                } else {
                    weight(law.value(d), pdf, power)
                };
            }
            ray = Ray::new(h.p, d, ray.time);
            throughput *= albedo;
        } else {
            let sampler = if mode == Path { &c.sampler } else { &material };
            let Some(scatter) = h.mat.scatter(&ray, &h, rng, sampler) else {
                break;
            };
            throughput *= scatter.attenuation;
            ray = scatter.scattered;
        }
        if !throughput.is_finite() || throughput.max_element() <= 0. {
            break;
        }
        if scene
            .settings
            .roulette
            .is_some_and(|start| bounce + 1 >= start)
        {
            let chance = throughput.max_element().clamp(0.05, 0.95);
            if rng.random::<f64>() >= chance {
                break;
            }
            throughput /= chance;
        }
    }
    result
}
