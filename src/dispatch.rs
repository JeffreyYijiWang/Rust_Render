use crate::{
    output,
    parser::Scene,
    renderer::{Engine, Image, Result},
    settings::{Backend, Cli, Format},
};
use std::{path::Path, time::Instant};
pub fn info(args: &Cli) -> Result<()> {
    if args.system_info {
        println!(
            "{}",
            serde_json::json!({"os":std::env::consts::OS,"arch":std::env::consts::ARCH,"logical_workers":std::thread::available_parallelism()?.get(),"cpu":std::env::var("PROCESSOR_IDENTIFIER").ok(),"wgpu":cfg!(feature="gpu"),"ash":cfg!(feature="vulkan")})
        );
    }
    if args.list_gpus || args.gpu_info {
        #[cfg(feature = "gpu")]
        crate::gpu::info(args.gpu, args.gpu_info);
        #[cfg(feature = "vulkan")]
        crate::vulkan::info(args.gpu)?;
        #[cfg(not(any(feature = "gpu", feature = "vulkan")))]
        return Err("Rebuild with --features gpu,vulkan to enumerate graphics adapters".into());
    }
    Ok(())
}

pub fn cpu(scene: &Scene, path: Option<&Path>, engine: &Engine) -> Result<Image> {
    let s = &scene.settings;
    let c = &scene.camera;
    if let Some(file) = path
        && !s.progressive
        && s.format != Some(Format::Png)
    {
        return output::atomic(file, |out| {
            output::header(out, c.image_width, c.initialize().image_height, s)?;
            engine.stream(scene, out)
        });
    }
    if let Some(file) = path
        && s.checkpoint
    {
        return std::thread::scope(|scope| {
            let (sender, receiver) = crossbeam_channel::bounded::<(usize, Vec<u8>)>(1);
            let writer = scope.spawn(move || -> std::result::Result<(), String> {
                use image::ImageEncoder;
                for (count, bytes) in receiver {
                    let dest = file.with_file_name(format!(
                        "{}.{count}.png",
                        file.file_stem().unwrap_or_default().to_string_lossy()
                    ));
                    output::atomic(&dest, |out| {
                        image::codecs::png::PngEncoder::new(out).write_image(
                            &bytes,
                            c.image_width as u32,
                            c.initialize().image_height as u32,
                            image::ExtendedColorType::Rgb8,
                        )?;
                        Ok(())
                    })
                    .map_err(|err| err.to_string())?;
                }
                Ok(())
            });
            let rendered = engine.render(scene, |image| {
                if image.samples < c.samples_per_pixel {
                    let display = scene.preview.display();
                    let bytes = (0..image.pixels.len())
                        .flat_map(|i| {
                            if s.linear {
                                output::rgb(image.average(i), 1, true)
                            } else {
                                display.rgb(image.diagnostic(i, &scene.preview))
                            }
                        })
                        .collect();
                    sender
                        .send((image.samples, bytes))
                        .map_err(|_| "Checkpoint receiver closed")?;
                }
                Ok(())
            });
            drop(sender);
            writer.join().map_err(|_| "Checkpoint worker failed")??;
            rendered
        });
    }
    engine.render(scene, |_| Ok(()))
}
pub fn device(scene: &Scene, backend: Backend) -> Result<Image> {
    let _ = scene;
    if scene.preview.cpu_diagnostic() {
        return Err("This diagnostic requires a CPU backend".into());
    }
    if scene.preview.adaptive
        || scene.preview.resume.is_some()
        || scene.preview.checkpoint_file.is_some()
    {
        return Err("Adaptive sampling and raw checkpoints need a CPU backend".into());
    }
    if scene.settings.checkpoint {
        return Err("Intermediate checkpoint files require a CPU backend".into());
    }
    match backend {
        #[cfg(feature = "gpu")]
        Backend::Gpu => crate::gpu::run(scene),
        #[cfg(feature = "vulkan")]
        Backend::VulkanRt => crate::vulkan::run(scene),
        #[cfg(not(feature = "gpu"))]
        Backend::Gpu => Err("Build with --features gpu".into()),
        #[cfg(not(feature = "vulkan"))]
        Backend::VulkanRt => Err(format!(
            "Backend {backend:?} not enabled. Build with --features gpu or --features vulkan"
        )
        .into()),
        _ => Err("Expected an accelerator backend".into()),
    }
}
pub fn run(scene: &mut Scene, path: &Path) -> Result<()> {
    let start = Instant::now();
    let s = &mut scene.settings;
    if s.format.is_none() {
        s.format = Some(
            if path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("png"))
            {
                Format::Png
            } else {
                Format::P3
            },
        );
    }
    let requested = s.backend;
    let mut image = None;
    if matches!(requested, Backend::Auto | Backend::Gpu | Backend::VulkanRt) {
        for &backend in &[Backend::VulkanRt, Backend::Gpu] {
            if requested != Backend::Auto && requested != backend {
                continue;
            }
            match device(scene, backend) {
                Ok(img) => {
                    scene.settings.backend = backend;
                    image = Some(img);
                    break;
                }
                Err(err) if requested == Backend::Auto || scene.settings.allow_fallback => {
                    eprintln!("{backend:?} unavailable: {err}")
                }
                Err(err) => return Err(err),
            }
        }
        if image.is_none() {
            eprintln!("Using CPU Rayon");
            scene.settings.backend = Backend::Rayon;
        }
    }
    let s = &scene.settings;
    let c = &scene.camera;
    let height = c.initialize().image_height;
    let workers = if s.backend == Backend::Sequential {
        1
    } else {
        s.threads
    };
    println!(
        "{}x{} | {} spp | depth {} | {:?} | {:?} | {:?} | seed {}",
        c.image_width,
        height,
        c.samples_per_pixel,
        c.max_depth,
        s.backend,
        s.acceleration,
        s.integrator,
        s.seed
    );
    let streaming = image.is_none() && !s.progressive && s.format != Some(Format::Png);
    let mut image = match image {
        Some(v) => v,
        None => {
            println!("{workers} CPU workers | tile {}", s.tile_size);
            cpu(scene, Some(path), &Engine::new(scene)?)?
        }
    };
    let elapsed = start.elapsed().as_secs_f64();
    let o = &scene.preview;
    let mut encoding = s.clone();
    if !streaming
        && (!image.moments.is_empty()
            || o.tone_map.is_some()
            || o.exposure.is_some()
            || o.gamma.is_some()
            || o.invalid_pixels
            || o.debug_view.is_some())
    {
        let display = o.display();
        encoding.linear = true;
        for i in 0..image.pixels.len() {
            let v = image.diagnostic(i, o);
            image.pixels[i] = if s.linear {
                v
            } else {
                crate::math::Color::from(display.rgb(v).map(|n| n as f64 / 255.))
            } * image.samples as f64;
        }
    }
    if !streaming {
        output::save(&image, path, &encoding)?;
    }
    let total = start.elapsed().as_secs_f64();
    let samples = if image.moments.is_empty() {
        c.image_width as f64 * height as f64 * image.samples as f64
    } else {
        image.moments.iter().map(|v| v.count as f64).sum()
    };
    println!(
        "{} | {:.3} s | {:.0} primary samples/s",
        path.display(),
        total,
        samples / total
    );
    if s.stats {
        let cpu = image.device_times.is_none();
        println!(
            "{}",
            serde_json::json!({
                "execution_s":elapsed,"encoding_s":if streaming{None}else{Some(total-elapsed)},
                "streaming":streaming,"world_build_s":scene.build_seconds,"primary":samples,
                "secondary":cpu.then_some((image.stats.rays as f64-samples).max(0.)),
                "mean_depth":cpu.then_some(image.stats.rays as f64/samples),
                "first_tile_s":cpu.then_some(image.first_tile),"preview_s":image.first_preview,
                "counts":cpu.then_some(&image.stats),"device":image.device_times
            })
        );
    }
    Ok(())
}
