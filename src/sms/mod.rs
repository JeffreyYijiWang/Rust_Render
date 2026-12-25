//! Static primary Lambertian receiver, one rectangular endpoint and one or two smooth events.
pub mod optics;
pub mod ring;
pub mod solver;
use crate::{
    hittable::{HitRecord, Interval},
    parser::Scene,
    ray::Ray,
};
use glam::DVec3 as V;
use rand::{RngExt, rngs::StdRng};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use solver::{Root, Shape, Vertex, Walk};

#[derive(Debug, Default, Clone, Serialize)]
pub struct Counters {
    pub trials: u64,
    pub evaluations: u64,
    pub success: u64,
    pub visible: u64,
    pub roots: u64,
    pub repeats: u64,
    pub max_repeats: u64,
    pub histogram: [u64; 17],
}
impl Counters {
    pub fn merge(&mut self, b: &Self) {
        self.trials += b.trials;
        self.evaluations += b.evaluations;
        self.success += b.success;
        self.visible += b.visible;
        self.roots += b.roots;
        self.repeats += b.repeats;
        self.max_repeats = self.max_repeats.max(b.max_repeats);
        for (i, n) in b.histogram.iter().enumerate() {
            self.histogram[i] += n
        }
    }
}
#[derive(Debug, Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub beckmann_alpha: f64,
    #[serde(default)]
    pub wave_slope: f64,
    pub receiver: usize,
    pub emitter: usize,
    pub casters: Vec<usize>,
    pub events: Vec<String>,
    pub mode: String,
    pub estimator: String,
    pub constraint: String,
    pub seed_strategy: String,
    pub uniform_fraction: f64,
    pub max_newton_iterations: usize,
    pub residual_tolerance: f64,
    pub match_tolerance: f64,
    pub line_search: usize,
    pub unique_root_trials: usize,
    pub chain_length: Option<usize>,
    pub clamp_geometry: bool,
    pub diagnostics: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            wave_slope: 0.,
            beckmann_alpha: 0.,
            receiver: 0,
            emitter: 2,
            casters: vec![1],
            events: vec!["reflect".into()],
            mode: "sms_only".into(),
            estimator: "bernoulli".into(),
            constraint: "half_vector".into(),
            seed_strategy: "guided_mixture".into(),
            uniform_fraction: 0.25,
            max_newton_iterations: 25,
            residual_tolerance: 1e-8,
            match_tolerance: 1e-6,
            line_search: 12,
            unique_root_trials: 16,
            chain_length: None,
            clamp_geometry: false,
            diagnostics: true,
        }
    }
}
pub struct Sms {
    pub slope_map: Option<std::sync::Arc<ring::Slopes>>,
    pub cfg: Config,
    pub chain: Vec<Vertex>,
    pub light: Shape,
    pub light_axes: [V; 2],
    pub area: f64,
    pub scale: f64,
    pub le: V,
}
impl Sms {
    pub fn parse(doc: &Value, cfg: Config) -> Result<Self, &'static str> {
        let n = cfg.casters.len();
        if !(1..=2).contains(&n)
            || cfg.events.len() != n
            || cfg.chain_length.is_some_and(|k| k != n)
            || cfg.clamp_geometry
            || !matches!(cfg.mode.as_str(), "sms_only" | "combined" | "filtered_pt")
            || !matches!(cfg.constraint.as_str(), "half_vector" | "angle_difference")
            || !matches!(cfg.estimator.as_str(), "bernoulli" | "unique")
            || !matches!(
                cfg.seed_strategy.as_str(),
                "uniform" | "guided_mixture" | "guided" | "two_stage"
            )
            || !(0. ..=1.).contains(&cfg.uniform_fraction)
            || cfg.uniform_fraction == 0.
            || !(1..=128).contains(&cfg.line_search)
            || !(1..=512).contains(&cfg.max_newton_iterations)
            || !(cfg.residual_tolerance > 0. && cfg.match_tolerance > 0.)
            || (cfg.estimator == "unique" && !(1..=64).contains(&cfg.unique_root_trials))
        {
            return Err("Invalid SMS options. Use one or two smooth events without clamping");
        }
        let objects = doc["objects"].as_array().ok_or("Expected objects")?;
        if objects.iter().any(|o| {
            !matches!(
                o["type"].as_str(),
                Some("quad" | "sphere" | "box" | "cylinder")
            ) || o["center2"].is_array()
        }) || doc["environment"].is_object()
            || doc["environment"].is_string()
            || doc["lights"].as_array().is_some_and(|l| !l.is_empty())
        {
            return Err("SMS requires static primitives and a finite area emitter");
        }
        let object = |id: usize| objects.get(id).ok_or("Unknown SMS object");
        let mat = |id| {
            Ok::<_, &'static str>(
                &doc["materials"][object(id)?["material"]
                    .as_str()
                    .ok_or("Missing SMS material")?],
            )
        };
        let vec = |v: &Value| {
            serde_json::from_value::<[f64; 3]>(v.clone())
                .map(V::from)
                .map_err(|_| "SMS needs constant RGB and explicit coordinates")
        };
        let shape = |id| {
            let o = object(id)?;
            match o["type"].as_str() {
                Some("cylinder") if n == 1 => Ok(Shape::Cylinder(
                    serde_json::from_value::<ring::Spec>(o.clone())
                        .map_err(|_| "Invalid cylinder")?
                        .build()?,
                )),
                Some("quad") => {
                    let u = vec(&o["u"])?;
                    let v = vec(&o["v"])?;
                    if u.cross(v).length() == 0. || u.normalize().dot(v.normalize()).abs() > 1e-9 {
                        return Err("SMS requires a rectangle");
                    }
                    Ok(Shape::Plane {
                        q: vec(&o["q"])?,
                        u,
                        v,
                    })
                }
                Some("sphere") => {
                    let r = o["radius"].as_f64().ok_or("Missing radius")?;
                    if r <= 0. {
                        return Err("Invalid sphere");
                    }
                    Ok(Shape::Sphere {
                        c: vec(&o["center"])?,
                        r,
                    })
                }
                _ => Err("SMS caster must be a quad, sphere or single-event cylinder"),
            }
        };
        if mat(cfg.receiver)?["type"] != "lambertian" {
            return Err("SMS requires a Lambertian receiver");
        }
        let light = shape(cfg.emitter)?;
        let Shape::Plane { u, v, .. } = light else {
            return Err("SMS needs a quad light");
        };
        let m = mat(cfg.emitter)?;
        if m["type"] != "diffuse_light" || m["one_sided"] != true {
            return Err("SMS needs one-sided emission");
        }
        let le = vec(&m["emission"])?;
        let mut chain = Vec::new();
        for (&id, event) in cfg.casters.iter().zip(&cfg.events) {
            let m = mat(id)?;
            let shape = shape(id)?;
            if matches!(shape, Shape::Cylinder(_)) && event != "reflect" {
                return Err("Cylinder SMS currently supports reflection only");
            }
            let (eta, tint) = match event.as_str() {
                "reflect" if m["type"] == "metal" && m["fuzz"].as_f64().unwrap_or(0.) == 0. => {
                    (1., vec(&m["albedo"])?)
                }
                "enter" | "exit" if m["type"] == "dielectric" => {
                    let i = m["refractive_index"].as_f64().ok_or("Missing IOR")?;
                    if i <= 1. {
                        return Err("SMS requires glass IOR > 1");
                    }
                    (if event == "enter" { i } else { 1. / i }, V::ONE)
                }
                _ => return Err("Expected smooth metal reflect or dielectric enter/exit"),
            };
            chain.push(Vertex {
                id,
                shape,
                eta,
                tint,
            });
        }
        let area = u.cross(v).length();
        if cfg.seed_strategy == "two_stage"
            && cfg.wave_slope == 0.
            && !(matches!(chain[0].shape, Shape::Cylinder(_))
                && object(chain[0].id)?["normal_map"].is_string())
        {
            return Err("Two-stage sampling needs a wave plane or mapped cylinder");
        }
        if !(0. ..=1.).contains(&cfg.beckmann_alpha)
            || !(0. ..=1.).contains(&cfg.wave_slope)
            || (cfg.beckmann_alpha + cfg.wave_slope > 0.
                && (n != 1
                    || chain[0].eta != 1.
                    || !matches!(chain[0].shape, Shape::Plane { .. })
                    || cfg.mode == "combined"
                    || cfg.beckmann_alpha * cfg.wave_slope != 0.))
        {
            return Err(
                "Wave or Beckmann experiments require a single planar reflector and sms_only or filtered_pt",
            );
        }
        Ok(Self {
            slope_map: None,
            cfg,
            chain,
            light,
            light_axes: [u.normalize(), v.normalize()],
            area,
            scale: area.sqrt(),
            le,
        })
    }
    pub fn offset(&self, rng: &mut StdRng) -> V {
        if self.cfg.beckmann_alpha == 0. {
            return V::ZERO;
        }
        let r = self.cfg.beckmann_alpha * (-(1. - rng.random::<f64>()).ln()).sqrt();
        let (s, c) = (std::f64::consts::TAU * rng.random::<f64>()).sin_cos();
        V::new(c * r, s * r, 0.)
    }
    pub fn normal(&self, p: V, n: V, offset: V) -> V {
        let u = n.any_orthonormal_vector();
        let v = n.cross(u);
        // z=1 marks the auxiliary first-stage walk with constant slope.
        let wave = if offset.z == 1. {
            0.
        } else {
            self.cfg.wave_slope * (p.dot(u) * 9.).sin()
        };
        (n + u * (offset.x + wave) + v * offset.y).normalize()
    }
    pub fn rough_weight(&self, n: V, m: V, a: V, b: V) -> f64 {
        let alpha = self.cfg.beckmann_alpha;
        if alpha == 0. {
            return 1.;
        }
        let lambda = |d: V| {
            let c = d.dot(n).abs();
            let t = c / (alpha * (1. - c * c).max(0.).sqrt());
            if t >= 1.6 {
                0.
            } else {
                (1. - 1.259 * t + 0.396 * t * t) / (3.535 * t + 2.181 * t * t)
            }
        };
        if a.dot(m) * a.dot(n) <= 0. || b.dot(m) * b.dot(n) <= 0. {
            return 0.;
        }
        a.dot(m).abs() / (a.dot(n).abs() * n.dot(m) * (1. + lambda(a) + lambda(b)))
    }
    pub fn visible(
        &self,
        scene: &Scene,
        x: V,
        y: V,
        root: &Root,
        time: f64,
        rng: &mut StdRng,
    ) -> bool {
        let mut start = x;
        for i in 0..=self.chain.len() {
            let (end, id) = if i == self.chain.len() {
                (y, self.cfg.emitter)
            } else {
                (root.p[i], self.chain[i].id)
            };
            let delta = end - start;
            let Some(h) = scene.hit(
                &Ray::new(start, delta, time),
                Interval {
                    min: 1e-7,
                    max: 1.000001,
                },
                rng,
            ) else {
                return false;
            };
            if h.object != Some(id) || (h.t - 1.).abs() > 1e-6 {
                return false;
            }
            start = end;
        }
        self.light.normal(y).dot(root.p[self.chain.len() - 1] - y) > 0.
    }
    pub fn estimate(
        &self,
        scene: &Scene,
        h: &HitRecord,
        time: f64,
        rng: &mut StdRng,
        stats: &mut Counters,
    ) -> V {
        let x = h.p;
        let y = self.light.at(rng.random(), rng.random());
        let walk = Walk {
            sms: self,
            x,
            y,
            offset: self.offset(rng),
        };
        let trial = |rng: &mut StdRng, stats: &mut Counters| {
            let guided = self.cfg.seed_strategy == "guided"
                || (self.cfg.seed_strategy == "guided_mixture"
                    && rng.random::<f64>() >= self.cfg.uniform_fraction);
            let mut p = [V::ZERO; 2];
            for (i, v) in self.chain.iter().enumerate() {
                p[i] = if v.eta < 1. {
                    v.shape.seed(y, x, false, rng, guided)
                } else {
                    v.shape.seed(x, y, v.eta == 1., rng, guided)
                }
            }
            if self.cfg.seed_strategy == "two_stage"
                && rng.random::<f64>() >= self.cfg.uniform_fraction
            {
                if let Shape::Cylinder(c) = self.chain[0].shape {
                    let uv = c.uv(p[0]);
                    let mut guide = ring::Problem::new(c, x, y);
                    guide.angular = self.cfg.constraint == "angle_difference";
                    guide.tolerance = self.cfg.residual_tolerance;
                    guide.iterations = self.cfg.max_newton_iterations;
                    guide.project = true;
                    guide.offset = self.slope_map.as_ref()?.eval(uv)[0];
                    p[0] = guide.solve(uv, self.light_axes, stats, None).ok()?.p;
                    return walk.solve(p, stats);
                }
                let phase = std::f64::consts::TAU * rng.random::<f64>();
                let first = Walk {
                    sms: self,
                    x,
                    y,
                    offset: V::new(self.cfg.wave_slope * phase.sin(), 0., 1.),
                };
                p = first.solve(p, stats)?.p;
            }
            walk.solve(p, stats)
        };
        let same = |a: &Root, b: &Root| {
            if matches!(self.chain[0].shape, Shape::Cylinder(_)) {
                return ((a.p[0] - x).normalize().dot((b.p[0] - x).normalize()) - 1.).abs()
                    < self.cfg.match_tolerance;
            }
            a.p.iter()
                .zip(b.p)
                .all(|(p, q)| p.distance(q) < self.cfg.match_tolerance)
        };
        let eval = |root: &Root, rng: &mut StdRng, stats: &mut Counters| {
            let cosine = h.normal.dot((root.p[0] - x).normalize()).max(0.);
            if cosine == 0. || !self.visible(scene, x, y, root, time, rng) {
                return V::ZERO;
            }
            stats.visible += 1;
            h.mat.continuous(h).unwrap().1
                * self.le
                * root.transport
                * (root.g * self.area * cosine / std::f64::consts::PI)
        };
        if self.cfg.estimator == "unique" {
            let mut found = [None; 64];
            let mut sum = V::ZERO;
            let mut count = 0;
            for _ in 0..self.cfg.unique_root_trials {
                if let Some(root) = trial(rng, stats)
                    && !found[..count].iter().flatten().any(|r| same(&root, r))
                {
                    sum += eval(&root, rng, stats);
                    found[count] = Some(root);
                    count += 1;
                    stats.roots += 1;
                }
            }
            return sum;
        }
        let Some(root) = trial(rng, stats) else {
            return V::ZERO;
        };
        stats.roots += 1;
        let value = eval(&root, rng, stats);
        if value == V::ZERO {
            return value;
        }
        let Some(n) = repeat_until(|| trial(rng, stats).is_some_and(|r| same(&root, &r))) else {
            return V::ZERO;
        };
        stats.repeats += n;
        stats.histogram[n.min(16) as usize] += 1;
        stats.max_repeats = stats.max_repeats.max(n);
        value * n as f64
    }
}
fn repeat_until(mut matches: impl FnMut() -> bool) -> Option<u64> {
    for n in 1u64.. {
        if matches() {
            return Some(n);
        }
        if n.is_multiple_of(256) && crate::renderer::cancelled() {
            return None;
        }
    }
    unreachable!()
}
#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    #[test]
    fn synthetic() {
        let mut scripted = [false, false, true].into_iter();
        assert_eq!(repeat_until(|| scripted.next().unwrap()), Some(3));
        for m in [0, 1, 4, 16, 64] {
            let mut sums = [0.; 4];
            let mut squares = [0.; 4];
            for seed in 0..24 {
                let mut rng = StdRng::seed_from_u64(8200 + seed);
                let mut draw = || [1, 1, 2, 0][rng.random_range(0..4)];
                let mut total = [0.; 4];
                let mut count = [0u64; 4];
                for _ in 0..3000 {
                    count[0] += 1;
                    if m == 0 {
                        let a = draw();
                        if a == 0 {
                            continue;
                        }
                        let n = repeat_until(|| draw() == a).unwrap() as f64;
                        total[0] += n * [0., 2., 3.][a];
                        total[a] += n;
                        count[a] += 1;
                    } else {
                        let mut seen = [false; 3];
                        for _ in 0..m {
                            seen[draw()] = true
                        }
                        total[0] += if seen[1] { 2. } else { 0. };
                        total[0] += if seen[2] { 3. } else { 0. }
                    }
                }
                for j in 0..3 {
                    let x = total[j] / count[j].max(1) as f64;
                    sums[j] += x;
                    squares[j] += x * x
                }
            }
            let expected = if m == 0 {
                5.
            } else {
                2. * (1. - 0.5_f64.powi(m)) + 3. * (1. - 0.75_f64.powi(m))
            };
            for j in 0..if m == 0 { 3 } else { 1 } {
                let mean = sums[j] / 24.;
                let se = ((squares[j] / 24. - mean * mean).max(0.) / 23.).sqrt();
                println!("M={m} statistic={j} mean={mean} se={se}");
                assert!((mean - [expected, 2., 4.][j]).abs() < 6. * se + 1e-5)
            }
        }
    }
}
