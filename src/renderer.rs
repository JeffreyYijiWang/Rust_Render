use crate::{
    camera::CameraFrame,
    integrator::{Stats, trace_keyed},
    math::Color,
    parser::Scene,
    settings::Backend,
};
use crossbeam_channel::bounded;
use rand::{SeedableRng, rngs::StdRng};
use rayon::prelude::*;
use std::{
    io::Write,
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};

pub static CANCEL: AtomicBool = AtomicBool::new(false);
pub static PAUSED: AtomicBool = AtomicBool::new(false);
pub fn cancelled() -> bool {
    while PAUSED.load(Ordering::Relaxed) && !CANCEL.load(Ordering::Relaxed) {
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    CANCEL.load(Ordering::Relaxed)
}
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub type Preview<'a> = Option<&'a mut dyn FnMut(&Image) -> Result<()>>;
#[derive(Default, Debug, Clone)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<Color>,
    pub moments: Vec<crate::progressive::Moment>,
    pub counts: Vec<u32>,
    pub partial: bool,
    pub samples: usize,
    pub stats: Stats,
    pub first_tile: f64,
    pub first_preview: f64,
    pub device_times: Option<serde_json::Value>,
}
impl Image {
    pub fn count(&self, i: usize) -> usize {
        if let Some(m) = self.moments.get(i) {
            m.count as usize
        } else {
            self.counts.get(i).map_or(self.samples, |n| *n as usize)
        }
    }
    pub fn average(&self, i: usize) -> Color {
        self.pixels[i] / self.count(i).max(1) as f64
    }
    pub fn diagnostic(&self, i: usize, o: &crate::progressive::Options) -> Color {
        match o.debug_view.as_deref() {
            Some("samples") => Color::splat(self.count(i) as f64 / self.samples.max(1) as f64),
            Some("variance") => self.moments.get(i).map_or(Color::ZERO, |m| {
                Color::splat((m.m2 / m.count.saturating_sub(1).max(1) as f64).sqrt())
            }),
            _ => self.average(i),
        }
    }

    pub fn new(w: usize, h: usize) -> Result<Self> {
        let n = w.checked_mul(h).ok_or("Image dimensions overflow")?;
        let mut pixels = Vec::new();
        pixels.try_reserve_exact(n)?;
        pixels.resize(n, Color::ZERO);
        Ok(Self {
            width: w,
            height: h,
            pixels,
            ..Self::default()
        })
    }
}
#[derive(Clone, Copy)]
struct Tile {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}
#[derive(Default)]
struct Buffer {
    colors: Vec<Color>,
    moments: Vec<crate::progressive::Moment>,
    stats: Stats,
}
struct Pass<'a> {
    scene: &'a Scene,
    frame: &'a CameraFrame,
    first: usize,
    end: usize,
}
impl Pass<'_> {
    fn compute(&self, t: Tile, buf: &mut Buffer) {
        let c = &self.scene.camera;
        let seed = self.scene.settings.seed;
        buf.stats = Stats::default();
        let debug = self.scene.preview.debug_view.as_deref();
        let cost = matches!(debug, Some("nodes" | "boxes" | "primitives"));
        crate::bvh::COUNTS.set((self.scene.settings.stats || cost).then_some([0; 3]));
        for j in 0..t.h {
            if cancelled() {
                return;
            }
            for i in 0..t.w {
                let (x, y) = (t.x + i, t.y + j);
                let idx = (y * c.image_width + x) as u64;
                let mut sum = buf.colors[j * t.w + i];
                let moment = buf.moments.get_mut(j * t.w + i);
                if moment.as_ref().is_some_and(|m| m.done(&self.scene.preview)) {
                    continue;
                }
                let mut moment = moment;
                for sample in self.first..self.end {
                    if sample % 64 == 0 && CANCEL.load(Ordering::Relaxed) {
                        return;
                    }
                    let key = seed
                        ^ idx.wrapping_mul(0x9e3779b97f4a7c15)
                        ^ (sample as u64).wrapping_mul(0xd1b54a32d192ed03);
                    let mut rng = StdRng::seed_from_u64(key);
                    let ray = self.frame.get_ray(x, y, sample, &mut rng);
                    let rays = buf.stats.rays;
                    let before = if cost { crate::bvh::COUNTS.get() } else { None };
                    let mut v = self.frame.expose(ray, &mut rng, |r, g| {
                        trace_keyed(self.scene, r, g, &mut buf.stats, key)
                    });
                    if let Some(a) = before {
                        let channel = match debug {
                            Some("nodes") => 0,
                            Some("boxes") => 1,
                            _ => 2,
                        };
                        let n = crate::bvh::COUNTS.get().unwrap()[channel] - a[channel];
                        let x = (n as f64 + 1.).log2() / 10.;
                        v = Color::new(x * x, x, (1. - x).max(0.) * x);
                    } else if debug == Some("bounces") {
                        v = Color::splat((buf.stats.rays - rays) as f64 / c.max_depth as f64);
                    }

                    let v = Color::select(v.is_finite_mask(), v, Color::ZERO);
                    sum += v;
                    if let Some(m) = moment.as_deref_mut() {
                        m.add(v);
                    }
                }
                buf.colors[j * t.w + i] = sum;
            }
        }
        if let Some([nodes, boxes, primitives]) = crate::bvh::COUNTS.take() {
            buf.stats.nodes = nodes;
            buf.stats.boxes = boxes;
            buf.stats.primitives = primitives;
        }
    }
}

pub struct Engine {
    pool: Option<rayon::ThreadPool>,
}
impl Engine {
    pub fn new(scene: &Scene) -> Result<Self> {
        let s = &scene.settings;
        let pool = if matches!(s.backend, Backend::Rayon | Backend::Hybrid) {
            Some(
                rayon::ThreadPoolBuilder::new()
                    .num_threads(s.threads)
                    .build()?,
            )
        } else {
            None
        };
        Ok(Self { pool })
    }
    pub fn render(
        &self,
        scene: &Scene,
        mut preview: impl FnMut(&Image) -> Result<()>,
    ) -> Result<Image> {
        self.execute(scene, &mut preview, None)
    }
    pub fn stream(&self, scene: &Scene, sink: &mut dyn Write) -> Result<Image> {
        self.execute(scene, &mut |_| Ok(()), Some(sink))
    }
    fn execute(
        &self,
        scene: &Scene,
        preview: &mut dyn FnMut(&Image) -> Result<()>,
        mut sink: Option<&mut dyn Write>,
    ) -> Result<Image> {
        let c = &scene.camera;
        let f = c.initialize();
        let s = &scene.settings;
        let (w, h) = (c.image_width, f.image_height);
        let step = s.tile_size;
        let cols = w.div_ceil(step);
        let rows = h.div_ceil(step);
        let n = if s.backend == Backend::Sequential {
            1
        } else {
            s.threads
        };
        let band = if sink.is_some() {
            step * (n * 2).div_ceil(cols)
        } else {
            h
        };
        let opt = &scene.preview;
        let mut image = if let Some(file) = &opt.resume {
            crate::progressive::load(file, scene)?
        } else {
            Image::new(w, h.min(band))?
        };
        if opt.adaptive || opt.debug_view.as_deref() == Some("variance") {
            image.moments.resize(w * h, Default::default())
        }
        if opt.partial {
            image.counts.resize(w * h, image.samples as u32);
        }
        let id = opt
            .checkpoint_file
            .as_ref()
            .map(|_| crate::progressive::identity(scene))
            .transpose()?;
        let mut saved = Instant::now();
        let mut shown = Instant::now();
        let order = opt
            .tile_order
            .as_deref()
            .map(|kind| crate::progressive::order(cols, rows, kind, s.seed));
        let mut buffers = Vec::<Buffer>::new();
        let start = Instant::now();
        let mut last = start;
        let mut done = 0usize;
        let mut tiles = 0;
        let batch = if s.progressive && sink.is_none() {
            s.batch_size
        } else {
            c.samples_per_pixel
        };
        let total = w as f64 * h as f64 * c.samples_per_pixel as f64;
        let mut first = image.samples;
        if first == c.samples_per_pixel {
            preview(&image)?;
        }
        while first < c.samples_per_pixel {
            let size = if opt.increasing {
                first.max(1).min(batch)
            } else {
                batch
            };
            let end = first.saturating_add(size).min(c.samples_per_pixel);
            let pass = Pass {
                scene,
                frame: &f,
                first,
                end,
            };
            for top in (0..h).step_by(band) {
                let bottom = (top + band).min(h);
                if first == 0 {
                    image.pixels.fill(Color::ZERO);
                }
                let count = cols * (bottom - top).div_ceil(step);
                // Limit scratch space and keep bounded queues independent of the frame size.
                for base in (0..count).step_by(n * 8) {
                    if CANCEL.load(Ordering::Relaxed) {
                        return Err("Render cancelled".into());
                    }
                    let len = (count - base).min(n * 8);
                    let tile = |k: usize| {
                        let idx = order.as_ref().map_or(base + k, |v| v[base + k]);
                        let x = idx % cols * step;
                        let y = top + idx / cols * step;
                        Tile {
                            x,
                            y,
                            w: step.min(w - x),
                            h: step.min(bottom - y),
                        }
                    };
                    if len > buffers.len() {
                        buffers.resize_with(len, Buffer::default);
                    }
                    let buffers = &mut buffers[..len];
                    for (k, b) in buffers.iter_mut().enumerate() {
                        let t = tile(k);
                        b.colors.clear();
                        b.moments.clear();
                        for j in 0..t.h {
                            let a = (t.y - top + j) * w + t.x;
                            b.colors.extend_from_slice(&image.pixels[a..a + t.w]);
                            if !image.moments.is_empty() {
                                b.moments.extend_from_slice(&image.moments[a..a + t.w]);
                            }
                        }
                    }
                    let mut finish = |k: usize, b: &Buffer| {
                        if CANCEL.load(Ordering::Relaxed) {
                            return;
                        }
                        let t = tile(k);
                        for j in 0..t.h {
                            let a = (t.y - top + j) * w + t.x;
                            image.pixels[a..a + t.w]
                                .copy_from_slice(&b.colors[j * t.w..(j + 1) * t.w]);
                            if !b.moments.is_empty() {
                                image.moments[a..a + t.w]
                                    .copy_from_slice(&b.moments[j * t.w..(j + 1) * t.w]);
                            }
                            if opt.partial {
                                image.counts[a..a + t.w].fill(end as u32);
                            }
                        }
                        image.stats.merge(&b.stats);
                        done += t.w * t.h * (end - first);
                        tiles += 1;
                        if tiles == 1 {
                            image.first_tile = start.elapsed().as_secs_f64();
                        }
                        if s.progress && (last.elapsed().as_millis() > 400 || done as f64 >= total)
                        {
                            let secs = start.elapsed().as_secs_f64();
                            let frac = done as f64 / total;
                            eprint!(
                                "\r{:.1}% | {tiles}/{} tiles | {} pixel equivalents | {n} workers | {secs:.1}s ETA {:.1}s | {:.0} samples/s | {:.0} rays/s     ",
                                frac * 100.,
                                cols * rows * c.samples_per_pixel.div_ceil(batch),
                                done / c.samples_per_pixel,
                                secs * (1. / frac - 1.),
                                done as f64 / secs,
                                (image.stats.rays + image.stats.shadow) as f64 / secs
                            );
                            last = Instant::now();
                        }
                    };
                    match s.backend {
                        Backend::Sequential => {
                            for (k, b) in buffers.iter_mut().enumerate() {
                                pass.compute(tile(k), b);
                                finish(k, b);
                            }
                        }
                        Backend::Rayon => {
                            let pool = self.pool.as_ref().ok_or("Missing Rayon pool")?;
                            pool.install(|| {
                                buffers
                                    .par_iter_mut()
                                    .enumerate()
                                    .for_each(|(k, b)| pass.compute(tile(k), b))
                            });
                            for (k, b) in buffers.iter().enumerate() {
                                finish(k, b);
                            }
                        }
                        Backend::Crossbeam | Backend::Hybrid => {
                            // This thread drains completed work outside the Rayon pool, even with one worker.
                            std::thread::scope(|scope| {
                                let (tx, rx) = bounded::<(usize, &mut Buffer)>(n * 2);
                                let work = &pass;
                                let items = buffers;
                                if s.backend == Backend::Hybrid {
                                    let pool = self.pool.as_ref().expect("hybrid pool");
                                    scope.spawn(move || {
                                        pool.install(|| {
                                            items.par_iter_mut().enumerate().for_each_with(
                                                tx,
                                                |sender, (k, b)| {
                                                    work.compute(tile(k), b);
                                                    let _ = sender.send((k, b));
                                                },
                                            )
                                        })
                                    });
                                } else {
                                    let (jobs, queue) = bounded::<(usize, &mut Buffer)>(n * 2);
                                    for _ in 0..n.min(len) {
                                        let (q, out) = (queue.clone(), tx.clone());
                                        scope.spawn(move || {
                                            for (k, b) in q {
                                                work.compute(tile(k), b);
                                                if out.send((k, b)).is_err() {
                                                    break;
                                                }
                                            }
                                        });
                                    }
                                    drop(queue);
                                    drop(tx);
                                    scope.spawn(move || {
                                        for job in items.iter_mut().enumerate() {
                                            if jobs.send(job).is_err() {
                                                break;
                                            }
                                        }
                                    });
                                }
                                for (k, b) in rx {
                                    finish(k, b);
                                }
                            });
                        }
                        _ => return Err("Expected a CPU backend".into()),
                    }
                    if CANCEL.load(Ordering::Relaxed) {
                        return Err("Render cancelled".into());
                    }
                    if opt.partial
                        && base + len < count
                        && (base == 0 && first == 0 || shown.elapsed().as_millis() >= 50)
                    {
                        image.partial = true;
                        preview(&image)?;
                        image.partial = false;
                        shown = Instant::now();
                    }
                }
                image.samples = end;
                if let Some(out) = sink.as_deref_mut() {
                    crate::output::rows(out, &image, bottom - top, s)?;
                }
            }
            if first == 0 {
                image.first_preview = start.elapsed().as_secs_f64();
            }
            let stop = opt
                .time_budget
                .is_some_and(|t| start.elapsed().as_secs_f64() >= t)
                || opt.adaptive && image.moments.iter().all(|m| m.done(opt));
            if let (Some(path), Some(id)) = (&opt.checkpoint_file, id)
                && (first == 0
                    || stop
                    || end == c.samples_per_pixel
                    || saved.elapsed().as_secs() >= opt.checkpoint_interval.unwrap_or(30))
            {
                crate::progressive::save(path, id, &image)?;
                saved = Instant::now();
            }
            if sink.is_none() {
                preview(&image)?;
            }
            if stop {
                break;
            }
            first = end;
        }
        if s.progress {
            eprintln!();
        }
        Ok(image)
    }
}

// Retain the existing pool-based scaling benchmark.
pub fn legacy(scene: &Scene, out: &mut Vec<u8>) -> std::io::Result<()> {
    let c = &scene.camera;
    let f = c.initialize();
    let w = c.image_width;
    writeln!(out, "P3\n{w} {}\n255", f.image_height)?;
    let pass = Pass {
        scene,
        frame: &f,
        first: 0,
        end: c.samples_per_pixel,
    };
    let rows: Vec<_> = (0..f.image_height)
        .into_par_iter()
        .map(|y| {
            let mut b = Buffer {
                colors: vec![Color::ZERO; w],
                ..Default::default()
            };
            pass.compute(Tile { x: 0, y, w, h: 1 }, &mut b);
            b
        })
        .collect();
    for row in rows {
        for pixel in row.colors {
            crate::color::write_color(out, pixel / c.samples_per_pixel as f64)?;
        }
    }
    Ok(())
}
