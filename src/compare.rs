use crate::{
    dispatch, output,
    parser::Scene,
    renderer::{Engine, Image, Result},
    settings::{Backend, Format},
};
use std::{
    fs::{self, File},
    io::Write,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

pub fn errors(a: &Image, b: &Image) -> (f64, f64, Image) {
    let mut diff = Image::new(a.width, a.height).expect("same dimensions");
    diff.samples = 1;
    let mut mse = 0.;
    let mut mae = 0.;
    for ((x, y), p) in a.pixels.iter().zip(&b.pixels).zip(&mut diff.pixels) {
        let d = (*x / a.samples as f64 - *y / b.samples as f64).abs();
        *p = d;
        mse += d.length_squared();
        mae += d.element_sum();
    }
    let n = (a.width * a.height * 3) as f64;
    (mse / n, mae / n, diff)
}

pub fn run(scene: &mut Scene, all: bool) -> Result<()> {
    let dir = std::path::PathBuf::from(format!(
        "benchmarks/results/run-{}",
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis()
    ));
    fs::create_dir_all(&dir)?;
    println!("Results in {}", dir.display());
    let mut file = File::create(dir.join("results.csv"))?;
    writeln!(
        file,
        "backend,trial,workers,tile,seconds,primary_per_second,first_preview_s,mse,rmse,mae,psnr,device_wall_s,gpu_ms"
    )?;
    let mut reference = None;
    let selected = scene.settings.backend;
    let selected_mode = scene.settings.rt_mode;
    let list = if all {
        vec![
            Backend::Sequential,
            Backend::Rayon,
            Backend::Crossbeam,
            Backend::Hybrid,
            Backend::Gpu,
            Backend::VulkanRt,
        ]
    } else {
        if selected == Backend::Auto {
            return Err(
                "Choose an explicit backend for reproducible trials or use --benchmark-all".into(),
            );
        }
        vec![selected]
    };
    for (backend, rt) in list.into_iter().flat_map(|backend| {
        let extra = all && backend == Backend::VulkanRt;
        std::iter::once((
            backend,
            if extra {
                crate::settings::RtMode::Query
            } else {
                selected_mode
            },
        ))
        .chain(extra.then_some((backend, crate::settings::RtMode::Pipeline)))
    }) {
        scene.settings.rt_mode = rt;
        let name = if backend == Backend::VulkanRt {
            format!("Vulkan{rt:?}")
        } else {
            format!("{backend:?}")
        };
        scene.settings.backend = backend;
        let gpu = matches!(backend, Backend::Gpu | Backend::VulkanRt);
        let engine = Engine::new(scene)?;
        for trial in 0..=3 {
            let start = Instant::now();
            let image = if gpu {
                match dispatch::device(scene, backend) {
                    Ok(i) => i,
                    Err(e) if all => {
                        eprintln!("Skipped {backend:?}: {e}");
                        break;
                    }
                    Err(e) => return Err(e),
                }
            } else {
                dispatch::cpu(scene, None, &engine)?
            };
            let seconds = start.elapsed().as_secs_f64();
            let samples = image.width as f64 * image.height as f64 * image.samples as f64;
            let (mse, mae, diff) = errors(reference.as_ref().unwrap_or(&image), &image);
            if !gpu && mse != 0. {
                return Err("CPU backend divergence".into());
            }
            let workers = match backend {
                Backend::Sequential => 1,
                _ if gpu => 0,
                _ => scene.settings.threads,
            };
            let psnr = -10. * mse.log10();
            let time = |key: &str| {
                image
                    .device_times
                    .as_ref()
                    .and_then(|x| x[key].as_f64())
                    .map(|v| v.to_string())
                    .unwrap_or_default()
            };
            writeln!(
                file,
                "{name},{trial},{workers},{},{seconds},{},{},{mse},{},{mae},{psnr},{},{}",
                scene.settings.tile_size,
                samples / seconds,
                image.first_preview,
                mse.sqrt(),
                time("synchronized_s"),
                time("gpu_ms")
            )?;
            if trial == 0 {
                let mut opts = scene.settings.clone();
                opts.format = Some(Format::Png);
                output::save(&image, &dir.join(format!("{name}.png")), &opts)?;
                if gpu {
                    output::save(&diff, &dir.join(format!("{name}-error.png")), &opts)?;
                }
            }
            if reference.is_none() {
                reference = Some(image);
            }
            println!(
                "{name} trial {trial} | {seconds:.4} s | RMSE {:.6}",
                mse.sqrt()
            );
        }
    }
    scene.settings.backend = selected;
    scene.settings.rt_mode = selected_mode;
    Ok(())
}
