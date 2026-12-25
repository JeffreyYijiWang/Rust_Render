//! UI owns presentation. The coordinator owns the scene and all render resources.
use crate::{
    camera::Camera,
    controller,
    parser::{self, Scene},
    progressive::{Display, Options},
    renderer::{CANCEL, Engine, Image, PAUSED, Result},
    settings::{Backend, Cli, Integrator},
};
use crossbeam_channel::{Receiver, Sender, bounded};
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering::SeqCst},
    },
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Fullscreen, Window, WindowId},
};
#[cfg(feature = "gpu")]
mod device;
#[cfg(feature = "gpu")]
type Graphics = Option<device::Context>;
#[cfg(not(feature = "gpu"))]
type Graphics = Option<()>;

#[derive(Clone)]
struct Request {
    edits: Vec<crate::brdf::edit::Edit>,
    camera: Camera,
    home: Camera,
    backend: Backend,
    mode: Integrator,
    beauty: Integrator,
    moving: bool,
    reload: bool,
    stop: bool,
    epoch: u64,
}
struct Shared {
    notice: Mutex<String>,
    current: Mutex<Request>,
    epoch: AtomicU64,
    wake: Sender<()>,
    latest: Mutex<Option<Frame>>,
}
impl Shared {
    fn edit(&self, action: crate::brdf::edit::Edit) {
        self.change(|state| {
            if state.edits.len() < 32 {
                state.edits.push(action)
            }
        });
    }
    fn change(&self, edit: impl FnOnce(&mut Request)) {
        let mut state = self.current.lock().unwrap();
        edit(&mut state);
        state.epoch = self.epoch.fetch_add(1, SeqCst) + 1;
        CANCEL.store(true, SeqCst);
        let _ = self.wake.try_send(());
    }
    fn publish(&self, frame: Frame) {
        let mut slot = self.latest.lock().unwrap();
        if frame.epoch == self.epoch.load(SeqCst) {
            *slot = Some(frame)
        }
    }
}
#[derive(Clone)]
enum Picture {
    Cpu(Arc<Image>),
    #[cfg(feature = "gpu")]
    Gpu(device::Resident),
}
impl Picture {
    fn metrics(&self) -> (usize, usize, usize, u64) {
        match self {
            Self::Cpu(i) => (i.width, i.height, i.samples, i.stats.rays),
            #[cfg(feature = "gpu")]
            Self::Gpu(r) => (r.width as usize, r.height as usize, r.samples as usize, 0),
        }
    }
    fn host(&self, _ctx: &Graphics) -> Result<Arc<Image>> {
        match self {
            Self::Cpu(img) => Ok(img.clone()),
            #[cfg(feature = "gpu")]
            Self::Gpu(r) => Ok(Arc::new(
                r.download(_ctx.as_ref().ok_or("No presentation device")?)?,
            )),
        }
    }
}
struct Frame {
    epoch: u64,
    picture: Picture,
    title: String,
}
fn worker(mut scene: Scene, cli: Cli, shared: Arc<Shared>, rx: Receiver<()>, _ctx: Graphics) {
    let mut pool = None;
    #[cfg(feature = "gpu")]
    let mut tracer: Option<device::Tracer> = None;
    let mut editor = crate::brdf::edit::Editor::default();
    let mut last_backend = None;
    #[cfg(feature = "gpu")]
    let mut adapter_match = None;
    #[cfg(feature = "gpu")]
    let mut packed_mode = None;
    while rx.recv().is_ok() {
        let mut r = {
            let mut state = shared.current.lock().unwrap();
            if state.stop {
                return;
            }
            while rx.try_recv().is_ok() {}
            CANCEL.store(false, SeqCst);
            let r = state.clone();
            state.reload = false;
            state.edits.clear();
            r
        };
        if r.reload {
            match parser::reload(&scene, &cli) {
                Ok(new) => {
                    let mut state = shared.current.lock().unwrap();
                    if state.epoch != r.epoch {
                        continue;
                    }
                    state.camera = new.camera.clone();
                    state.home = new.camera.clone();
                    state.mode = new.settings.integrator;
                    state.beauty = state.mode;
                    state.moving = false;
                    r = state.clone();
                    if new.settings.threads != scene.settings.threads {
                        pool = None;
                    }
                    #[cfg(feature = "gpu")]
                    {
                        if !Arc::ptr_eq(&scene.world, &new.world)
                            || new.settings.workgroup_size != scene.settings.workgroup_size
                            || new.settings.gpu != scene.settings.gpu
                        {
                            tracer = None;
                            adapter_match = None;
                        }
                    }
                    scene = new;
                    eprintln!("Reloaded {}", scene.source.display());
                }
                Err(e) => {
                    eprintln!("Reload failed, retaining current scene: {e}");
                }
            }
        }
        scene.camera = r.camera.clone();
        for action in &r.edits {
            use crate::brdf::edit::Edit;
            let message = editor
                .apply(&mut scene, *action)
                .unwrap_or_else(|e| format!("Edit failed: {e}"));
            eprintln!("{message}");
            *shared.notice.lock().unwrap() = message;
            #[cfg(feature = "gpu")]
            if matches!(action, Edit::Duplicate | Edit::Preset | Edit::Step(_))
                && let Some(t) = tracer.as_mut()
                && (matches!(action, Edit::Duplicate | Edit::Preset)
                    || !t.refresh(&scene).unwrap_or(false))
            {
                tracer = None;
            }
            #[cfg(not(feature = "gpu"))]
            let _: Edit = *action;
        }
        let o = scene.preview.clone();
        let scale = if r.moving {
            o.interactive_scale.unwrap_or(0.35)
        } else {
            o.render_scale.unwrap_or(1.)
        };
        controller::scale(&mut scene.camera, scale);
        if r.moving {
            scene.camera.samples_per_pixel = 1;
            scene.camera.max_depth = scene.camera.max_depth.min(o.interactive_depth.unwrap_or(3));
            scene.preview.checkpoint_file = None;
            scene.preview.resume = None;
        }
        if r.epoch != 0 {
            scene.preview.resume = None;
        }
        scene.preview.partial = true;
        scene.settings.backend = r.backend;
        scene.settings.integrator = r.mode;
        let start = Instant::now();
        let target = scene.camera.samples_per_pixel;
        let mut prev = Instant::now();
        let mut seen = false;
        let publish = |picture: Picture, ms: f64| {
            let (w, h, n, rays) = picture.metrics();
            let elapsed = start.elapsed().as_secs_f64().max(1e-9);
            let mode = if r.moving {
                "Motion"
            } else if n >= target {
                "Final"
            } else {
                "Refining"
            };
            let (primary, bytes, kind) = match &picture {
                Picture::Cpu(i) => {
                    let count = if !i.moments.is_empty() {
                        i.moments.iter().map(|m| m.count).sum()
                    } else if i.partial {
                        i.counts.iter().map(|&x| x as u64).sum()
                    } else {
                        (w * h * n) as u64
                    };
                    (
                        count,
                        (i.pixels.len() * 24 + i.counts.len() * 4 + i.moments.len() * 24) as u64,
                        "host",
                    )
                }
                #[cfg(feature = "gpu")]
                Picture::Gpu(b) => ((w * h * n) as u64, b.hdr.size(), "GPU"),
            };
            let rate = primary as f64 / elapsed;
            let eta = if n > 0 && target < u32::MAX as usize {
                format!("{:.1}s", elapsed * (target - n) as f64 / n as f64)
            } else {
                "—".into()
            };
            let goal = if target == u32::MAX as usize {
                "∞".into()
            } else {
                target.to_string()
            };
            let camera = &scene.camera;
            let stats = if rays > 0 {
                format!(
                    "{} workers  {:.0} rays/s  {:.2} depth",
                    if r.backend == Backend::Sequential {
                        1
                    } else {
                        scene.settings.threads
                    },
                    rays as f64 / elapsed,
                    rays as f64 / primary.max(1) as f64
                )
            } else if ms > 0. {
                format!("{ms:.2} ms dispatch")
            } else {
                String::new()
            };
            let title = format!(
                "{mode} {:?}  {w}×{h}  {n}/{goal} spp  {elapsed:.2}s  ETA {eta}  {rate:.0} primary/s  {:.1} spp/s  {stats}  {:?} {:?}  scale {scale:.2}  eye {:.2} dir {:.2}  {kind} frame {bytes} B",
                r.backend,
                n as f64 / elapsed,
                r.mode,
                scene.settings.acceleration,
                camera.lookfrom,
                (camera.lookat - camera.lookfrom).normalize()
            );
            shared.publish(Frame {
                epoch: r.epoch,
                picture,
                title,
            });
        };
        let mut update = |i: &Image| -> Result<()> {
            if shared.epoch.load(SeqCst) != r.epoch {
                return Err("Superseded view".into());
            }
            if !seen
                || i.samples == target
                || prev.elapsed().as_secs_f64() >= 1. / o.target_fps.unwrap_or(60) as f64
            {
                publish(Picture::Cpu(Arc::new(i.clone())), 0.);
                prev = Instant::now();
                seen = true;
            }
            Ok(())
        };
        let result = (|| -> Result<()> {
            if matches!(r.backend, Backend::Gpu | Backend::VulkanRt)
                && (o.cpu_diagnostic()
                    || o.adaptive
                    || o.resume.is_some()
                    || o.checkpoint_file.is_some())
            {
                return Err(
                    "This diagnostic, checkpoint or sampling option requires CPU rendering".into(),
                );
            }
            #[cfg(feature = "gpu")]
            let shared_gpu = if r.backend == Backend::Gpu
                && let Some(ctx) = &_ctx
            {
                *adapter_match.get_or_insert_with(||{
                    let matched=crate::gpu::selected_info(scene.settings.gpu)
                        .is_ok_and(|info|info.vendor==ctx.2.vendor && info.device==ctx.2.device);
                    if matched{println!("Direct compute presentation on {}",ctx.2.name);}
                    else{eprintln!("Display adapter {} differs from the requested compute device. Using staged frames.",ctx.2.name);}
                    matched
                })
            } else {
                false
            };
            match r.backend {
                #[cfg(feature = "gpu")]
                Backend::Gpu if shared_gpu => {
                    if tracer.is_none() || packed_mode != Some(r.mode) {
                        packed_mode = Some(r.mode);
                        tracer = Some(device::Tracer::new(_ctx.clone().unwrap(), &scene)?);
                    }
                    tracer
                        .as_ref()
                        .unwrap()
                        .trace(&scene, |r, ms| publish(Picture::Gpu(r), ms))?;
                }
                Backend::Gpu | Backend::VulkanRt => {
                    let img = match r.backend {
                        #[cfg(feature = "gpu")]
                        Backend::Gpu => crate::gpu::render(&scene, Some(&mut update))?,
                        #[cfg(feature = "vulkan")]
                        Backend::VulkanRt => crate::vulkan::render(&scene, Some(&mut update))?,
                        _ => crate::dispatch::device(&scene, r.backend)?,
                    };
                    publish(Picture::Cpu(Arc::new(img)), 0.);
                }
                _ => {
                    if pool.is_none() || last_backend != Some(r.backend) {
                        pool = Some(Engine::new(&scene)?);
                        last_backend = Some(r.backend);
                    }
                    let img = pool.as_ref().unwrap().render(&scene, &mut update)?;
                    publish(Picture::Cpu(Arc::new(img)), 0.);
                }
            }
            Ok(())
        })();
        scene.preview = o;
        if let Err(e) = result
            && !CANCEL.load(SeqCst)
        {
            eprintln!("Preview: {e}");
        }
    }
}
struct Shot {
    pic: Picture,
    display: Display,
    options: Options,
}
fn save(shot: Shot, ctx: &Graphics, path: &std::path::Path) -> Result<()> {
    let img = shot.pic.host(ctx)?;
    let mut dest = Image::new(img.width, img.height)?;
    dest.samples = 1;
    for (i, v) in dest.pixels.iter_mut().enumerate() {
        *v = glam::DVec3::from(
            shot.display
                .rgb(img.diagnostic(i, &shot.options))
                .map(|x| x as f64 / 255.),
        );
    }
    use crate::settings::{Format, Settings};
    let s = Settings {
        linear: true,
        format: Some(
            if path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("ppm"))
            {
                Format::P6
            } else {
                Format::Png
            },
        ),
        ..Default::default()
    };
    crate::output::save(&dest, path, &s)?;
    println!("Saved {}", path.display());
    Ok(())
}
struct Ui {
    exiting: bool,
    save_on_timeout: bool,
    intervals: std::collections::VecDeque<f64>,
    last_present: Option<Instant>,
    shared: Arc<Shared>,
    o: Options,
    display: Display,
    overlay: bool,
    frame: Option<Frame>,
    shots: Sender<Shot>,
    source: PathBuf,
    keys: HashSet<KeyCode>,
    speed: f64,
    velocity: glam::DVec3,
    last: Instant,
    moved: Option<Instant>,
    started: Instant,
    modified: Option<std::time::SystemTime>,
    check: Instant,
    pending: Option<Instant>,
    redraw: bool,
    fps: f64,
    frames: u64,
    period: Instant,
    next: Instant,
    first: bool,
}
impl Ui {
    fn motion(&mut self, edit: impl FnOnce(&mut Camera)) {
        self.shared.change(|s| {
            edit(&mut s.camera);
            s.moving = true;
        });
        self.moved = Some(Instant::now());
    }
    fn key(&mut self, k: KeyCode, pressed: bool) {
        use KeyCode::*;
        if !pressed {
            self.keys.remove(&k);
            return;
        }
        if !self.keys.insert(k) {
            return;
        }
        self.redraw = true;
        use crate::brdf::edit::Edit;
        match k {
            KeyU => self.shared.edit(Edit::Next),
            KeyY => self.shared.edit(Edit::Field),
            KeyV => self.shared.edit(Edit::Preset),
            KeyC => self.shared.edit(Edit::Duplicate),
            KeyO => self.shared.edit(Edit::Save),
            PageUp | PageDown => self
                .shared
                .edit(Edit::Step(if k == PageUp { 1. } else { -1. })),
            Space => {
                PAUSED.fetch_xor(true, SeqCst);
            }
            Tab => self.overlay = !self.overlay,
            KeyP => {
                if let Some(f) = &self.frame
                    && f.epoch == self.shared.epoch.load(SeqCst)
                    && self
                        .shots
                        .try_send(Shot {
                            pic: f.picture.clone(),
                            display: self.display,
                            options: self.o.clone(),
                        })
                        .is_err()
                {
                    eprintln!("Snapshot writer is busy")
                }
            }
            KeyR => self.shared.change(|_| {}),
            KeyL => self.shared.change(|s| s.reload = true),
            Home => self.shared.change(|s| s.camera = s.home.clone()),
            Equal | Minus => self
                .motion(|c| c.vfov = (c.vfov + if k == Equal { -2. } else { 2. }).clamp(1., 175.)),
            BracketLeft | BracketRight => self.motion(|c| {
                c.defocus_angle =
                    (c.defocus_angle + if k == BracketLeft { -0.1 } else { 0.1 }).clamp(0., 90.)
            }),
            Comma | Period => self.motion(|c| {
                c.focus_dist =
                    (c.focus_dist * if k == Comma { 0.95 } else { 1.05 }).clamp(0.001, 1e9)
            }),
            KeyT => self.display.tone = (self.display.tone + 1) % 3,
            KeyG => self.display.gamma = (self.display.gamma + 1) % 4,
            KeyI => self.display.invalid = !self.display.invalid,
            KeyZ | KeyX => {
                self.display.stops =
                    (self.display.stops + if k == KeyZ { -0.5 } else { 0.5 }).clamp(-32., 32.)
            }
            Digit1 | Digit2 | Digit3 | Digit4 | Digit5 | Digit6 => {
                let backend = match k {
                    Digit1 => Backend::Sequential,
                    Digit2 => Backend::Rayon,
                    Digit3 => Backend::Crossbeam,
                    Digit4 => Backend::Hybrid,
                    Digit5 => Backend::Gpu,
                    _ => Backend::VulkanRt,
                };
                if backend == Backend::Gpu && !cfg!(feature = "gpu")
                    || backend == Backend::VulkanRt && !cfg!(feature = "vulkan")
                {
                    eprintln!("Device feature disabled");
                    return;
                }
                self.shared.change(|s| s.backend = backend)
            }
            KeyB | KeyN | KeyH | KeyJ | KeyM => self.shared.change(|s| {
                s.mode = match k {
                    KeyN => Integrator::Normals,
                    KeyH => Integrator::Albedo,
                    KeyJ => Integrator::Depth,
                    KeyM => Integrator::Mis,
                    _ => s.beauty,
                }
            }),
            _ => {}
        }
    }
    fn drag(&mut self, dx: f64, dy: f64, button: MouseButton) {
        let sensitivity = self.o.sensitivity.unwrap_or(0.004);
        let orbit = button == MouseButton::Left
            && (self.keys.contains(&KeyCode::AltLeft) || self.keys.contains(&KeyCode::AltRight));
        self.motion(|c| {
            if button == MouseButton::Middle {
                let s = c.focus_dist * sensitivity;
                controller::move_by(c, -dx * s, dy * s, 0.)
            } else {
                controller::rotate(c, -dx * sensitivity, -dy * sensitivity, orbit)
            }
        });
    }
    fn scroll(&mut self, delta: f64) {
        self.speed = (self.speed * (delta * self.o.scroll_sensitivity.unwrap_or(0.15)).exp())
            .clamp(0.0001, 1e7)
    }
    fn tick(&mut self) -> bool {
        use KeyCode::*;
        let now = Instant::now();
        if self
            .o
            .exit_after
            .is_some_and(|s| self.started.elapsed().as_secs_f64() >= s)
        {
            if self.exiting {
                return false;
            }
            self.exiting = true;
            if self.save_on_timeout {
                self.key(KeyP, true);
            }
            if let Some(f) = &self.frame {
                println!("{}", f.title);
            }
            if !self.intervals.is_empty() {
                let mut intervals: Vec<_> = self.intervals.iter().copied().collect();
                intervals.sort_by(f64::total_cmp);
                let frames = intervals.len();
                println!(
                    "{} presentation intervals | {:.2} fps | p99 interval {:.3} ms",
                    frames,
                    frames as f64 / intervals.iter().sum::<f64>(),
                    1000. * intervals[frames * 99 / 100]
                );
            }
            return false;
        }
        if now < self.next {
            return true;
        }
        self.next = now + Duration::from_secs_f64(1. / self.o.target_fps.unwrap_or(60) as f64);
        let dt = (now - self.last).as_secs_f64().min(0.1);
        self.last = now;
        let key = |k| self.keys.contains(&k) as u8 as f64;
        let input = glam::DVec3::new(
            key(KeyD) - key(KeyA),
            key(KeyE) - key(KeyQ),
            key(KeyW) - key(KeyS),
        )
        .normalize_or_zero();
        let speed = self.speed
            * dt
            * if key(ShiftLeft) > 0. {
                4.
            } else if key(ControlLeft) > 0. {
                0.25
            } else {
                1.
            };
        self.velocity = controller::smooth(self.velocity, input, dt, self.o.damping.unwrap_or(30.));
        let d = self.velocity * speed;
        let yaw = (key(ArrowLeft) - key(ArrowRight)) * dt;
        let pitch = (key(ArrowUp) - key(ArrowDown)) * dt;
        if d != glam::DVec3::ZERO || yaw != 0. || pitch != 0. {
            self.motion(|c| {
                controller::move_by(c, d.x, d.y, d.z);
                controller::rotate(c, yaw, pitch, false)
            });
        } else if self.moved.is_some_and(|t| {
            t.elapsed().as_millis() >= self.o.idle_threshold_ms.unwrap_or(200) as u128
        }) {
            self.moved = None;
            self.shared.change(|s| s.moving = false)
        }
        if self.o.watch && self.check.elapsed().as_millis() > 100 {
            self.check = now;
            let stamp = std::fs::metadata(&self.source)
                .and_then(|m| m.modified())
                .ok();
            if stamp != self.modified {
                self.modified = stamp;
                self.pending = Some(now);
            }
            if self.pending.is_some_and(|t| {
                t.elapsed().as_millis() >= self.o.debounce_ms.unwrap_or(250) as u128
            }) {
                self.pending = None;
                self.shared.change(|s| s.reload = true);
            }
        }
        if let Some(f) = self.shared.latest.lock().unwrap().take()
            && f.epoch == self.shared.epoch.load(SeqCst)
        {
            self.frame = Some(f);
            self.redraw = true;
        }
        if self.period.elapsed().as_secs_f64() >= 1. {
            self.fps = self.frames as f64 / self.period.elapsed().as_secs_f64();
            self.frames = 0;
            self.period = now;
        }
        true
    }
    fn presented(&mut self) {
        let now = Instant::now();
        if let Some(last) = self.last_present.replace(now) {
            if self.intervals.len() >= 4096 {
                self.intervals.pop_front();
            }
            self.intervals.push_back((now - last).as_secs_f64());
        }
        self.frames += 1;
        self.redraw = false;
        if !self.first {
            self.first = true;
            println!(
                "First presentation {:.4}s",
                self.started.elapsed().as_secs_f64()
            );
        }
    }
    fn title(&self, w: u32, h: u32) -> String {
        let selection = self.shared.notice.lock().unwrap();
        let name = self
            .source
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        if !self.overlay {
            return name.to_string();
        }
        let info = self.frame.as_ref().map_or("Loading", |f| f.title.as_str());
        let status = if PAUSED.load(SeqCst) { "PAUSED " } else { "" };
        format!(
            "{name} | {selection} {status}{:.1} display FPS | {w}×{h} | {info}",
            self.fps
        )
    }
}
struct App {
    ui: Ui,
    window: Option<Arc<Window>>,
    pixels: Option<pixels::Pixels<'static>>,
    start: Option<Sender<Graphics>>,
    button: Option<MouseButton>,
    cursor: (f64, f64),
    captured: bool,
    #[cfg(feature = "gpu")]
    resolve: Option<device::Resolve>,
    error: Option<String>,
}
impl App {
    fn open(&mut self, events: &ActiveEventLoop) -> Result<()> {
        let width = self.ui.o.window_width.unwrap_or(960);
        let height = self.ui.o.window_height.unwrap_or(540);
        let w = Arc::new(
            events.create_window(
                Window::default_attributes()
                    .with_title("Rust path tracer")
                    .with_inner_size(winit::dpi::PhysicalSize::new(width, height)),
            )?,
        );
        let surface = pixels::SurfaceTexture::new(width, height, w.clone());
        let mut p = pixels::PixelsBuilder::new(1, 1, surface)
            .request_adapter_options(pixels::wgpu::RequestAdapterOptions {
                power_preference: pixels::wgpu::PowerPreference::HighPerformance,
                ..Default::default()
            })
            .build()?;
        p.set_scaling_mode(pixels::ScalingMode::Fill);
        #[cfg(feature = "gpu")]
        let ctx = Some(device::Context(
            p.device().clone(),
            p.queue().clone(),
            p.adapter().get_info(),
        ));
        #[cfg(not(feature = "gpu"))]
        let ctx = None;
        self.start
            .take()
            .unwrap()
            .send(ctx)
            .map_err(|_| "Render thread unavailable")?;
        self.ui.started = Instant::now();
        self.window = Some(w);
        self.pixels = Some(p);
        Ok(())
    }
    fn draw(&mut self) -> Result<()> {
        let (Some(p), Some(f)) = (&mut self.pixels, &self.ui.frame) else {
            return Ok(());
        };
        if f.epoch != self.ui.shared.epoch.load(SeqCst) {
            self.ui.redraw = false;
            return Ok(());
        }
        let (w, h, _, _) = f.picture.metrics();
        if p.texture().width() != w as u32 || p.texture().height() != h as u32 {
            p.resize_buffer(w as u32, h as u32)?;
        }
        match &f.picture {
            Picture::Cpu(i) => {
                for (k, pixel) in p.frame_mut().chunks_exact_mut(4).enumerate() {
                    pixel[..3].copy_from_slice(&self.ui.display.rgb(i.diagnostic(k, &self.ui.o)));
                    pixel[3] = 255;
                }
                p.render()?;
            }
            #[cfg(feature = "gpu")]
            Picture::Gpu(r) => {
                if self.resolve.is_none() {
                    self.resolve = Some(device::Resolve::new(p.device())?)
                }
                self.resolve.as_mut().unwrap().draw(p, r, self.ui.display)?;
            }
        }
        self.ui.presented();
        Ok(())
    }
}
impl ApplicationHandler for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.window.is_none()
            && let Err(e) = self.open(events)
        {
            self.error = Some(e.to_string());
            events.exit()
        }
    }
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if !self.ui.tick() {
            events.exit();
            return;
        }
        events.set_control_flow(ControlFlow::WaitUntil(self.ui.next));
        if let Some(w) = &self.window
            && self.ui.redraw
        {
            let s = w.inner_size();
            w.set_title(&self.ui.title(s.width, s.height));
            w.request_redraw();
        }
    }
    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(w) = &self.window else { return };
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(s) if s.width > 0 && s.height > 0 => {
                if let Err(e) = self
                    .pixels
                    .as_mut()
                    .unwrap()
                    .resize_surface(s.width, s.height)
                {
                    eprintln!("Resize failed: {e}")
                }
                self.ui.redraw = true;
            }
            WindowEvent::Focused(false) => {
                self.ui.keys.clear();
                self.button = None;
                w.set_cursor_visible(true);
                let _ = w.set_cursor_grab(winit::window::CursorGrabMode::None);
                self.captured = false;
            }
            WindowEvent::KeyboardInput { event: key, .. } if !key.repeat => {
                if let PhysicalKey::Code(code) = key.physical_key {
                    if code == KeyCode::Escape && key.state.is_pressed() {
                        if self.captured {
                            self.button = None;
                            self.captured = false;
                            w.set_cursor_visible(true);
                            let _ = w.set_cursor_grab(winit::window::CursorGrabMode::None);
                        } else {
                            events.exit()
                        }
                    } else if code == KeyCode::KeyF && key.state.is_pressed() {
                        w.set_fullscreen(
                            w.fullscreen()
                                .is_none()
                                .then_some(Fullscreen::Borderless(None)),
                        )
                    } else {
                        self.ui.key(code, key.state.is_pressed());
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if state.is_pressed()
                    && button == MouseButton::Left
                    && self.ui.keys.contains(&KeyCode::ControlLeft)
                {
                    let size = w.inner_size();
                    if size.width > 0 && size.height > 0 {
                        self.ui.shared.edit(crate::brdf::edit::Edit::Pick(
                            self.cursor.0 / size.width as f64,
                            self.cursor.1 / size.height as f64,
                        ));
                    }
                    return;
                }
                self.button = (state == ElementState::Pressed).then_some(button);
                if self.ui.o.capture_mouse {
                    use winit::window::CursorGrabMode::{Confined, None as Free};
                    self.captured = self.button.is_some() && w.set_cursor_grab(Confined).is_ok();
                    if !self.captured {
                        let _ = w.set_cursor_grab(Free);
                    }
                    w.set_cursor_visible(!self.captured);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(b) = self.button {
                    self.ui
                        .drag(position.x - self.cursor.0, position.y - self.cursor.1, b)
                }
                self.cursor = (position.x, position.y);
            }
            WindowEvent::MouseWheel { delta, .. } => self.ui.scroll(match delta {
                MouseScrollDelta::LineDelta(_, v) => v as f64,
                MouseScrollDelta::PixelDelta(p) => p.y / 100.,
            }),
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.draw() {
                    self.error = Some(e.to_string());
                    events.exit()
                }
            }
            _ => {}
        }
    }
}

#[cfg(feature = "preview-minifb")]
fn mini(mut ui: Ui, start: Sender<Graphics>) -> Result<()> {
    use KeyCode::*;
    use minifb::{Key, MouseMode, WindowOptions};
    let mut w = minifb::Window::new(
        "Rust renderer",
        ui.o.window_width.unwrap_or(960) as usize,
        ui.o.window_height.unwrap_or(540) as usize,
        WindowOptions {
            resize: true,
            ..Default::default()
        },
    )?;
    w.set_target_fps(ui.o.target_fps.unwrap_or(60) as usize);
    start.send(None).map_err(|_| "Worker disconnected")?;
    let mut rgb = Vec::new();
    let mut cursor = (0., 0.);
    while w.is_open() && !w.is_key_down(Key::Escape) && ui.tick() {
        for (key, code) in [
            (Key::W, KeyW),
            (Key::S, KeyS),
            (Key::A, KeyA),
            (Key::D, KeyD),
            (Key::Q, KeyQ),
            (Key::E, KeyE),
            (Key::P, KeyP),
            (Key::R, KeyR),
            (Key::L, KeyL),
            (Key::Home, Home),
            (Key::Tab, Tab),
            (Key::Space, Space),
            (Key::Left, ArrowLeft),
            (Key::Right, ArrowRight),
            (Key::Up, ArrowUp),
            (Key::Down, ArrowDown),
            (Key::LeftShift, ShiftLeft),
            (Key::LeftCtrl, ControlLeft),
            (Key::LeftAlt, AltLeft),
            (Key::T, KeyT),
            (Key::G, KeyG),
            (Key::Z, KeyZ),
            (Key::X, KeyX),
            (Key::Key1, Digit1),
            (Key::Key2, Digit2),
            (Key::Key3, Digit3),
            (Key::Key4, Digit4),
            (Key::Key5, Digit5),
            (Key::Key6, Digit6),
            (Key::N, KeyN),
            (Key::B, KeyB),
            (Key::H, KeyH),
            (Key::J, KeyJ),
            (Key::M, KeyM),
        ] {
            ui.key(code, w.is_key_down(key));
        }
        if let Some((x, y)) = w.get_mouse_pos(MouseMode::Pass) {
            for (a, b) in [
                (minifb::MouseButton::Right, MouseButton::Right),
                (minifb::MouseButton::Left, MouseButton::Left),
                (minifb::MouseButton::Middle, MouseButton::Middle),
            ] {
                if w.get_mouse_down(a) {
                    ui.drag((x - cursor.0) as f64, (y - cursor.1) as f64, b);
                }
            }
            cursor = (x, y);
        }
        if let Some((_, y)) = w.get_scroll_wheel() {
            ui.scroll(y as f64)
        }
        if let Some(f) = &ui.frame
            && f.epoch == ui.shared.epoch.load(SeqCst)
        {
            let (a, b) = w.get_size();
            if ui.redraw {
                w.set_title(&ui.title(a as u32, b as u32));
                let img = f.picture.host(&None)?;
                rgb.resize(img.pixels.len(), 0);
                for (k, p) in rgb.iter_mut().enumerate() {
                    let [r, g, b] = ui.display.rgb(img.diagnostic(k, &ui.o));
                    *p = u32::from_be_bytes([0, r, g, b]);
                }
            }
            let (width, height, _, _) = f.picture.metrics();
            w.update_with_buffer(&rgb, width, height)?;
            ui.presented();
        } else {
            w.update()
        }
    }
    Ok(())
}
pub fn run(scene: Scene, out: PathBuf, cli: Cli) -> Result<()> {
    let o = scene.preview.clone();
    let mini_window = o.window_backend.as_deref() == Some("minifb");
    if mini_window && !cfg!(feature = "preview-minifb") {
        return Err("Rebuild with --features preview-minifb".into());
    }
    let source = scene.source.clone();
    let speed = o
        .movement_speed
        .unwrap_or_else(|| (scene.camera.lookat - scene.camera.lookfrom).length() * 0.5);
    let (wake, rx) = bounded(1);
    wake.send(())?;
    let backend = if scene.settings.backend == Backend::Auto {
        Backend::Hybrid
    } else {
        scene.settings.backend
    };
    let current = Request {
        edits: Vec::new(),
        camera: scene.camera.clone(),
        home: scene.camera.clone(),
        backend,
        mode: scene.settings.integrator,
        beauty: scene.settings.integrator,
        moving: false,
        reload: false,
        stop: false,
        epoch: 0,
    };
    let shared = Arc::new(Shared {
        notice: Mutex::new(String::new()),
        current: Mutex::new(current),
        epoch: AtomicU64::new(0),
        wake,
        latest: Mutex::new(None),
    });
    let (tx, start) = bounded::<Graphics>(1);
    let (shots, writer) = bounded::<Shot>(1);
    let now = Instant::now();
    let ui = Ui {
        exiting: false,
        save_on_timeout: cli.output.is_some(),
        last_present: None,
        intervals: Default::default(),
        frame: None,
        shared: shared.clone(),
        display: o.display(),
        overlay: o.overlay || o.show_overlay.unwrap_or(true),
        o,
        shots,
        modified: std::fs::metadata(&source)?.modified().ok(),
        source,
        keys: HashSet::new(),
        speed,
        velocity: glam::DVec3::ZERO,
        last: now,
        moved: None,
        started: now,
        check: now,
        pending: None,
        redraw: false,
        fps: 0.,
        frames: 0,
        period: now,
        next: now,
        first: false,
    };
    let state = shared.clone();
    let handle = std::thread::spawn(move || {
        if let Ok(ctx) = start.recv() {
            let graphics = ctx.clone();
            let encoder = std::thread::spawn(move || {
                for shot in writer {
                    if let Err(e) = save(shot, &graphics, &out) {
                        eprintln!("Snapshot failed: {e}")
                    }
                }
            });
            worker(scene, cli, state, rx, ctx);
            if encoder.join().is_err() {
                eprintln!("Snapshot writer panicked")
            }
        }
    });
    let result = (move || -> Result<()> {
        #[cfg(feature = "preview-minifb")]
        if mini_window {
            return mini(ui, tx);
        }
        let mut app = App {
            ui,
            window: None,
            pixels: None,
            start: Some(tx),
            button: None,
            cursor: (0., 0.),
            captured: false,
            error: None,
            #[cfg(feature = "gpu")]
            resolve: None,
        };
        EventLoop::new()?.run_app(&mut app)?;
        if let Some(e) = app.error {
            return Err(e.into());
        }
        Ok(())
    })();
    shared.change(|s| s.stop = true);
    PAUSED.store(false, SeqCst);
    handle.join().map_err(|_| "Preview coordinator panicked")?;
    result
}
