use super::*;
use glam::Vec3;
pub struct Atlas {
    n: usize,
    d: f64,
    data: Vec<Vec3>,
}
impl Atlas {
    fn weights(n: usize, d: f64, p: V) -> Option<[(usize, f32); 4]> {
        let u = U::new(p.x, p.z) / d + U::splat((n - 1) as f64 * 0.5);
        if u.min_element() < 0. || u.max_element() >= (n - 1) as f64 {
            return None;
        }
        let i = u.x as usize + n * u.y as usize;
        let a = u.x.fract() as f32;
        let b = u.y.fract() as f32;
        Some([
            (i, (1. - a) * (1. - b)),
            (i + 1, a * (1. - b)),
            (i + n, (1. - a) * b),
            (i + n + 1, a * b),
        ])
    }
    pub fn eval(&self, p: V) -> V {
        Self::weights(self.n, self.d, p).map_or(V::ZERO, |w| {
            w.iter()
                .map(|&(i, t)| self.data[i] * t)
                .sum::<Vec3>()
                .as_dvec3()
        })
    }
}
pub fn atlas(s: &World, a: &Args) -> Atlas {
    let n = (a.width * 3 / 2).clamp(256, 2048);
    let d = if s.sphere { 2.04 * s.radius } else { 42. } / n as f64;
    let g = a.grid;
    let area = if s.sphere {
        TAU * s.radius.powi(2)
    } else {
        s.plane.area()
    };
    let chunks: Vec<_> = (0..8)
        .into_par_iter()
        .map(|id| {
            let mut data = vec![Vec3::ZERO; n * n];
            let mut rng = StdRng::seed_from_u64(a.seed.wrapping_add(id));
            for i in (id as usize..g).step_by(8) {
                for j in 0..g {
                    let uv = (U::new(i as _, j as _) + pair(&mut rng)) / g as f64;
                    let p = if s.sphere {
                        let t = U::from_angle(uv.y * TAU) * (1. - uv.x * uv.x).sqrt();
                        s.center + s.radius * V::new(t.x, uv.x, t.y)
                    } else {
                        s.plane.at(uv)
                    };
                    let y = s.light.at(pair(&mut rng));
                    let Some(w) = s.outgoing(p, y) else { continue };
                    if w.y >= 0. || (w.dot(s.caster.normal(p)) < 0.) != s.sphere {
                        continue;
                    }
                    let q = p - w * (p.y / w.y);
                    if s.sphere && q.distance_squared(s.center) > s.radius.powi(2) {
                        continue;
                    }
                    if let Some(weights) = Atlas::weights(n, d, q) {
                        let v = (s.flux(p, y) * (area / (g as f64 * d).powi(2))).as_vec3();
                        for (k, weight) in weights {
                            data[k] += v * weight
                        }
                    }
                }
            }
            data
        })
        .collect();
    let mut data = vec![Vec3::ZERO; n * n];
    for c in chunks {
        for (x, y) in data.iter_mut().zip(c) {
            *x += y
        }
    }
    for k in [1, n, 1, n] {
        let tmp = data.clone();
        for i in n..n * n - n {
            data[i] = (tmp[i - k] + 2. * tmp[i] + tmp[i + k]) * 0.25
        }
    }
    Atlas { n, d, data }
}
pub fn run(s: &World, a: &Args) -> Result<()> {
    let doc: Value = serde_json::from_slice(&fs::read(
        "scenes/sms_figures/10_plane_notebook_smoothed.json",
    )?)?;
    let smooth = World::load(
        &doc,
        Path::new(doc["source"].as_str().unwrap()).parent().unwrap(),
    )?;
    let mut rng = StdRng::seed_from_u64(a.seed);
    let x = s
        .floor
        .hit(s.camera.eye, s.camera.ray(201. / 400., 271. / 400.))
        .ok_or("floor probe")?;
    let y = s.light.at(pair(&mut rng));
    let detail = Walk {
        s,
        x,
        y,
        half: false,
        offset: None,
    };
    let mut report = vec![];
    let mut smooth_roots = vec![];
    let n = 300;
    for (k, name) in [
        "solutions_map_normalmapped",
        "solutions_map_smooth",
        "twostage_seeds",
    ]
    .iter()
    .enumerate()
    {
        let walk = if k == 0 {
            detail
        } else {
            Walk {
                s: &smooth,
                x: V::new(-2.942, 0., 5.837),
                ..detail
            }
        };
        let mut stats = Stats::default();
        let mut roots: Vec<Root> = vec![];
        let dir = |p: V| (p - walk.x).normalize();
        for _ in 0..if k == 2 { 1000 } else { 500 } {
            let w = if k == 2 {
                Walk {
                    offset: Some(detail.gaussian(&mut rng, true)),
                    ..walk
                }
            } else {
                walk
            };
            if let Some(r) = w.newton(s.caster.at(rng.random(), rng.random()), &mut stats)
                && !roots
                    .iter()
                    .any(|q| (1. - dir(q.p).dot(dir(r.p))).abs() < 1e-5)
            {
                roots.push(r)
            }
        }
        let mut im = image::RgbImage::new(n, n);
        if k < 2 {
            let mut csv = String::new();
            for i in 0..n {
                for j in 0..n {
                    let p = s
                        .caster
                        .at(i as f64 / (n - 1) as f64, j as f64 / (n - 1) as f64);
                    let id = walk.newton(p, &mut stats).and_then(|r| {
                        roots
                            .iter()
                            .enumerate()
                            .min_by(|(_, a), (_, b)| {
                                dir(r.p)
                                    .distance_squared(dir(a.p))
                                    .total_cmp(&dir(r.p).distance_squared(dir(b.p)))
                            })
                            .map(|(i, _)| i)
                    });
                    if let Some(t) = id {
                        let h = t as f64 / roots.len() as f64;
                        im.put_pixel(
                            j,
                            i,
                            image::Rgb(if k == 1 {
                                [140, 235, 126]
                            } else {
                                [0., 4., 2.].map(|v| {
                                    ((((6. * h + v) % 6. - 3.).abs() - 1.).clamp(0., 1.) * 255.)
                                        as u8
                                })
                            }),
                        )
                    }
                    csv += &format!(
                        "{}{}",
                        id.map_or(-1, |t| t as i32),
                        if j == n - 1 { "\n" } else { "," }
                    )
                }
            }
            fs::write(a.out.join(format!("{name}.csv")), csv)?;
        } else {
            im.fill(210)
        }
        let mut im = image::imageops::resize(&im, 900, 900, image::imageops::FilterType::Nearest);
        let mut records = vec![];
        for r in roots {
            let uv = s.plane.uv(r.p);
            if k == 1 {
                smooth_roots.push(uv);
            }
            records.push(json!({"p":r.p.to_array(),"uv":uv.to_array(),"steps":r.steps,"residual":r.residual}));
            for dx in -6..=6 {
                for dy in -6..=6 {
                    if k == 0 || dx * dx + dy * dy > 36 {
                        continue;
                    }
                    if let Some(px) = im.get_pixel_mut_checked(
                        ((899. * uv.y) as i32 + dx) as _,
                        ((899. * uv.x) as i32 + dy) as _,
                    ) {
                        px.0 = if k == 2 {
                            px.0.map(|v| (v as f64 * 0.9) as u8)
                        } else {
                            [0; 3]
                        };
                        if k == 2 {
                            px.0[1] += 24
                        }
                    }
                }
            }
        }
        if k == 2 {
            for uv in &smooth_roots {
                for dx in -2..=2 {
                    for dy in -2..=2 {
                        if let Some(p) = im.get_pixel_mut_checked(
                            ((899. * uv.y) as i32 + dx) as _,
                            ((899. * uv.x) as i32 + dy) as _,
                        ) {
                            p.0 = [0; 3];
                        }
                    }
                }
            }
        }
        im.save(a.out.join(format!("{name}.png")))?;
        println!("{name} {}", records.len());
        report.push(json!({"name":name,"roots":records,"stats":stats,"x":walk.x.to_array(),"y":y.to_array(),"seed":a.seed}))
    }
    fs::write(
        a.out.join("solutions.json"),
        serde_json::to_string_pretty(&report)?,
    )?;
    Ok(())
}
