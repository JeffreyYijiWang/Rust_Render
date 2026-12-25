use crate::{
    hittable::Interval, math::Color, parser::Scene, pdf::Sampler, ray::Ray, settings::Integrator::*,
};
use rand::{RngExt, rngs::StdRng};
#[derive(Debug, Default, Clone, serde::Serialize)]
pub struct Stats {
    pub sms: crate::sms::Counters,
    pub rays: u64,
    pub shadow: u64,
    pub max_depth: u32,
    pub boxes: u64,
    pub primitives: u64,
    pub nodes: u64,
}
impl Stats {
    pub fn merge(&mut self, b: &Self) {
        self.sms.merge(&b.sms);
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
pub fn trace(scene: &Scene, ray: Ray, rng: &mut StdRng, stats: &mut Stats) -> Color {
    let key = if scene.sms.is_some() { rng.random() } else { 0 };
    trace_keyed(scene, ray, rng, stats, key)
}
pub fn trace_keyed(
    scene: &Scene,
    mut ray: Ray,
    rng: &mut StdRng,
    stats: &mut Stats,
    key: u64,
) -> Color {
    let c = &scene.camera;
    let mode = scene.settings.integrator;
    let env = scene.environment.as_deref().filter(|e| !e.legacy);
    let explicit = matches!(mode, Nee | Mis | Balance | Power | Light | Direct)
        && (!scene.lights.targets.is_empty() || env.is_some());
    let mut escape = 1.;
    let power = matches!(mode, Mis | Power);
    let mut throughput = Color::ONE;
    let mut result = Color::ZERO;
    let mut emission_weight = 1.;
    let material = Sampler::default();
    let interval = Interval {
        min: 0.001,
        max: f64::INFINITY,
    };
    let mut media = [1.0; 32];
    let mut layer = 0;
    let mut candidate = false;
    let mut receiver_bounce = 0;
    for bounce in 0..c.max_depth {
        stats.rays += 1;
        stats.max_depth = stats.max_depth.max(bounce + 1);
        let range = if bounce == 0
            && let Some([near, far]) = c.clip
        {
            let depth = ray.direction.dot((c.lookat - c.lookfrom).normalize());
            if depth <= 0. {
                return Color::ZERO;
            }
            Interval {
                min: near / depth,
                max: far / depth,
            }
        } else {
            interval
        };
        let Some(mut h) = scene.hit(&ray, range, rng) else {
            if scene.sms.as_ref().is_some_and(|s| s.cfg.mode != "combined") {
                break;
            }
            if let Some(map) = &scene.environment {
                if bounce > 0 || map.visible {
                    result += throughput * escape * map.eval(ray.direction)
                }
                break;
            }
            let sky = c.background.unwrap_or_else(|| {
                Color::ONE.lerp(
                    Color::new(0.5, 0.7, 1.),
                    0.5 * (ray.direction.normalize().y + 1.),
                )
            });
            result += throughput * sky;
            break;
        };
        escape = 1.;
        if bounce == 0 {
            match scene.preview.debug_view.as_deref() {
                Some("uv") => return Color::new(h.uv.0, h.uv.1, 0.),
                Some("geometric-normals") => {
                    return 0.5 * (if h.front_face { h.normal } else { -h.normal } + Color::ONE);
                }
                _ => {}
            }
        }
        if let Some(s) = &scene.sms {
            let combined = s.cfg.mode == "combined";
            let ring = matches!(s.chain[0].shape, crate::sms::solver::Shape::Cylinder(_));
            if bounce == 0 || (combined && ring && h.object == Some(s.cfg.receiver)) {
                receiver_bounce = bounce;
                candidate = h.object == Some(s.cfg.receiver);
                if candidate
                    && s.cfg.mode != "filtered_pt"
                    && bounce + s.chain.len() as u32 + 1 < c.max_depth
                {
                    use rand::SeedableRng;
                    let mut sampler = StdRng::seed_from_u64(
                        key ^ 0xc0585ebae719dca1 ^ (bounce as u64).wrapping_mul(0x94d049bb133111eb),
                    );
                    result +=
                        throughput * s.estimate(scene, &h, ray.time, &mut sampler, &mut stats.sms);
                }
                if s.cfg.mode == "sms_only" || (!combined && !candidate) {
                    break;
                }
            } else if candidate {
                if let Some(v) = s.chain.get((bounce - receiver_bounce) as usize - 1) {
                    candidate = h.object == Some(v.id);
                    if candidate && s.cfg.beckmann_alpha + s.cfg.wave_slope > 0. {
                        let a = -ray.direction.normalize();
                        let n = v.shape.normal(h.p);
                        let m = s.normal(h.p, n, s.offset(rng));
                        let b = (-a).reflect(m);
                        if b.dot(h.normal) <= 0. {
                            break;
                        }
                        throughput *= v.tint * s.rough_weight(n, m, a, b);
                        ray = Ray::new(h.p, b, ray.time);
                        emission_weight = 1.;
                        continue;
                    }
                    if candidate && v.eta != 1. {
                        let d = ray.direction.normalize();
                        let cos = -h.normal.dot(d);
                        candidate = h.front_face == (v.eta > 1.);
                        if candidate {
                            let f = crate::diffusion::fresnel(cos, v.eta);
                            if f >= 1. || (combined && rng.random::<f64>() < f) {
                                if !combined {
                                    break;
                                }
                                candidate = false;
                                ray = Ray::new(h.p, d.reflect(h.normal), ray.time);
                            } else {
                                let wi = (d + cos * h.normal) / v.eta
                                    - h.normal
                                        * (1. - (1. - cos * cos) / v.eta.powi(2)).max(0.).sqrt();
                                throughput *= (if combined { 1. } else { 1. - f }) / v.eta.powi(2);
                                ray = Ray::new(h.p, wi, ray.time);
                            }
                            emission_weight = 1.;
                            continue;
                        }
                    }
                } else {
                    if h.object == Some(s.cfg.emitter) {
                        if !combined {
                            result += throughput * h.mat.emitted(&h)
                        }
                        break;
                    }
                    candidate = false;
                }
                if !candidate && !combined {
                    break;
                }
            }
        }
        let emitted = h.mat.emitted(&h);
        match mode {
            Normals => return 0.5 * (h.normal + Color::ONE),
            Depth => return Color::splat(1. / (1. + h.t * ray.direction.length())),
            Albedo => {
                if let Some(s) = h.mat.surface(&h) {
                    return s.base();
                }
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
        let wo = -ray.direction.normalize();
        if let Some(wax) = h.mat.wax() {
            let n = h.normal;
            if rng.random::<f64>() < crate::diffusion::fresnel(wo.dot(n), wax.eta) {
                ray = Ray::new(h.p, 2. * wo.dot(n) * n - wo, ray.time);
                continue;
            }
            let Some((exit, spatial)) = wax.exit(scene, &h, ray.time, rng) else {
                break;
            };
            h = exit;
            throughput *= spatial;
            let law = crate::pdf::Density::Cosine(h.normal);
            let response = |wi: Color| wax.angular(h.normal.dot(wi));
            for light in &scene.analytic {
                let (d, max, le) = light.at(h.p);
                stats.shadow += 1;
                if law.value(d) > 0.
                    && scene
                        .hit(
                            &Ray::new(h.p, d, ray.time),
                            Interval {
                                min: interval.min,
                                max,
                            },
                            rng,
                        )
                        .is_none()
                {
                    result += throughput * le * (law.value(d) * response(d));
                }
            }
            let direct = matches!(mode, Light | Direct | Nee) || bounce + 1 == c.max_depth;
            if explicit {
                let proposals = [
                    scene.lights.propose(h.p, ray.time, rng),
                    env.map(|e| e.sample(rng)),
                ];
                for (index, proposal) in proposals.into_iter().enumerate() {
                    let Some((d, p)) = proposal else { continue };
                    let q = law.value(d);
                    if q <= 0. {
                        continue;
                    }
                    stats.shadow += 1;
                    let le = match (index, scene.hit(&Ray::new(h.p, d, ray.time), interval, rng)) {
                        (0, Some(hit)) => hit.mat.emitted(&hit),
                        (1, None) => env.unwrap().eval(d),
                        _ => continue,
                    };
                    let w = if direct { 1. } else { weight(p, q, power) };
                    result += throughput * le * (w * response(d) * q / p);
                }
            }
            if matches!(mode, Light | Direct) {
                break;
            }
            let d = law.generate(rng);
            throughput *= response(d);
            if explicit {
                let pdf = scene.lights.pdf(h.p, ray.time, d);
                if pdf > 0. {
                    emission_weight = if mode == Nee {
                        0.
                    } else {
                        weight(law.value(d), pdf, power)
                    }
                }
                if let Some(map) = env {
                    escape = if mode == Nee {
                        0.
                    } else {
                        weight(law.value(d), map.pdf(d), power)
                    }
                }
            }
            ray = Ray::new(h.p, d, ray.time);
        } else if let Some(mut surface) = h.mat.surface(&h)
            && (surface.model != crate::brdf::Model::Lambertian
                || mode == Direct
                || !scene.analytic.is_empty()
                || scene.debug_brdf.is_some())
        {
            use crate::brdf::{Flags, Model};
            let solid = surface.model == Model::DisneyBsdf
                && !surface.p.thin
                && surface.p.specular_transmission > 0.;
            if solid {
                if h.front_face {
                    surface.eta = surface.p.ior / media[layer]
                } else if layer > 0 {
                    surface.eta = media[layer - 1] / media[layer]
                }
            }
            if let Some(view) = scene.debug_brdf.as_deref()
                && view != "beauty"
            {
                let wi = scene
                    .analytic
                    .first()
                    .map_or_else(|| Color::new(-0.4, 0.7, 0.6).normalize(), |x| x.at(h.p).0);
                let e = surface.evaluate(wo, wi);
                return match view {
                    "diffuse" => e.diffuse,
                    "specular" => e.specular,
                    "sheen" => e.sheen,
                    "coat" => e.coat,
                    "subsurface" => e.subsurface,
                    "transmission" => surface.evaluate(wo, -wi).transmission,
                    "d" => Color::splat(e.d),
                    "g" => Color::splat(e.g),
                    "f" => e.f,
                    "pdf" => Color::splat(e.pdf),
                    "direction" => surface
                        .sample(wo, rng)
                        .map_or(Color::ZERO, |s| 0.5 * (s.direction + Color::ONE)),
                    "energy" => surface.sample(wo, rng).map_or(Color::ZERO, |s| {
                        if s.flags & Flags::DELTA != 0 {
                            s.value
                        } else {
                            s.value * surface.cosine(s.direction) / s.pdf
                        }
                    }),
                    _ => {
                        if e.value().is_finite() && e.pdf.is_finite() {
                            Color::ZERO
                        } else {
                            Color::new(1., 0., 1.)
                        }
                    }
                };
            }
            let direct = matches!(mode, Light | Direct) || !surface.p.normalized;
            result += throughput * surface.ambient();
            for light in &scene.analytic {
                let (wi, distance, radiance) = light.at(h.p);
                let f = surface.evaluate(wo, wi).value() * surface.cosine(wi);
                if f.max_element() <= 0. {
                    continue;
                }
                stats.shadow += 1;
                if !scene.world.occluded(
                    &Ray::new(h.p, wi, ray.time),
                    Interval {
                        min: interval.min,
                        max: distance,
                    },
                    rng,
                ) {
                    result += throughput * f * radiance;
                }
            }
            if (explicit || direct)
                && let Some(map) = env
            {
                let (wi, p) = map.sample(rng);
                let e = surface.evaluate(wo, wi);
                if e.value().max_element() > 0. {
                    stats.shadow += 1;
                    if scene
                        .hit(&Ray::new(h.p, wi, ray.time), interval, rng)
                        .is_none()
                    {
                        let w = if direct || mode == Nee || bounce + 1 == c.max_depth {
                            1.
                        } else {
                            weight(p, e.pdf, power)
                        };
                        result +=
                            throughput * e.value() * map.eval(wi) * (w * surface.cosine(wi) / p);
                    }
                }
            }
            if (explicit || direct)
                && let Some((wi, p)) = scene.lights.propose(h.p, ray.time, rng)
            {
                let e = surface.evaluate(wo, wi);
                if p > 0. && e.value().max_element() > 0. {
                    stats.shadow += 1;
                    if let Some(hit) = scene.hit(&Ray::new(h.p, wi, ray.time), interval, rng) {
                        let w = if direct || mode == Nee {
                            1.
                        } else {
                            weight(p, e.pdf, power)
                        };
                        result += throughput
                            * e.value()
                            * hit.mat.emitted(&hit)
                            * (w * surface.cosine(wi) / p);
                    }
                }
            }
            if direct || bounce + 1 == c.max_depth {
                break;
            }
            let Some(sample) = surface.sample(wo, rng) else {
                break;
            };
            if sample.flags & Flags::DELTA != 0 {
                throughput *= sample.value;
            } else {
                throughput *= sample.value * (surface.cosine(sample.direction) / sample.pdf);
                if explicit {
                    if let Some(map) = env {
                        escape = if mode == Nee {
                            0.
                        } else {
                            weight(sample.pdf, map.pdf(sample.direction), power)
                        };
                    }
                    let pdf = scene.lights.pdf(h.p, ray.time, sample.direction);
                    if pdf > 0. {
                        emission_weight = if mode == Nee {
                            0.
                        } else {
                            weight(sample.pdf, pdf, power)
                        }
                    }
                }
            }
            if solid && sample.flags & Flags::TRANSMISSION != 0 {
                if h.front_face {
                    if layer + 1 >= media.len() {
                        break;
                    }
                    layer += 1;
                    media[layer] = surface.p.ior;
                } else {
                    layer = layer.saturating_sub(1);
                }
            }
            ray = Ray::new(h.p, sample.direction, ray.time);
        } else {
            if bounce + 1 == c.max_depth {
                break;
            }
            if scene
                .sms
                .as_ref()
                .is_some_and(|s| s.cfg.mode == "filtered_pt")
                && bounce == 0
            {
                let (law, albedo) = h.mat.continuous(&h).unwrap();
                ray = Ray::new(h.p, law.generate(rng), ray.time);
                throughput *= albedo;
            } else if explicit && let Some((law, albedo)) = h.mat.continuous(&h) {
                if let Some(map) = env {
                    let (d, p) = map.sample(rng);
                    let q = law.value(d);
                    if q > 0. {
                        stats.shadow += 1;
                        if scene
                            .hit(&Ray::new(h.p, d, ray.time), interval, rng)
                            .is_none()
                        {
                            let w = if matches!(mode, Nee | Light) {
                                1.
                            } else {
                                weight(p, q, power)
                            };
                            result += throughput * albedo * map.eval(d) * (w * q / p);
                        }
                    }
                }
                if let Some((d, p)) = scene.lights.propose(h.p, ray.time, rng) {
                    let scatter = law.value(d);
                    if scatter > 0. {
                        let shadow = Ray::new(h.p, d, ray.time);
                        stats.shadow += 1;
                        if let Some(light) = scene.hit(&shadow, interval, rng) {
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
                if let Some(map) = env {
                    escape = if mode == Nee {
                        0.
                    } else {
                        weight(law.value(d), map.pdf(d), power)
                    };
                }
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
