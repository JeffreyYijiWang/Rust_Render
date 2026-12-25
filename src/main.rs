use clap::Parser;
use render::{
    benchmark, compare, dispatch, parser,
    renderer::{CANCEL, Result},
    settings::Cli,
};
use std::{path::PathBuf, sync::atomic::Ordering, time::Instant};
fn main() -> Result<()> {
    if std::env::args().nth(1).as_deref() == Some("--bench") {
        return benchmark::run(std::env::args().skip(2));
    }
    let args = Cli::parse();
    if args.list_gpus || args.gpu_info || args.system_info {
        return dispatch::info(&args);
    }
    ctrlc::set_handler(|| CANCEL.store(true, Ordering::Relaxed))?;
    let path = args
        .scene
        .as_ref()
        .ok_or("Supply a scene JSON file. See --help")?;
    let start = Instant::now();
    if args.shading.compare_materials {
        let mut trial = args.clone();
        trial.shading.compare_materials = false;
        let dir = args
            .output
            .as_deref()
            .unwrap_or(std::path::Path::new("benchmarks/images/materials"));
        std::fs::create_dir_all(dir)?;
        for name in [
            "lambertian",
            "phong",
            "blinn_phong",
            "pbr",
            "disney",
            "disney_bsdf",
        ] {
            trial.shading.material = Some(name.to_string());
            let mut scene = parser::load_with(path, Some(&trial))?;
            dispatch::run(&mut scene, &dir.join(format!("{name}.png")))?;
        }
        return Ok(());
    }
    let mut scene = parser::load_with(path, Some(&args))?;
    println!(
        "Loaded {} in {:.4} s",
        path.display(),
        start.elapsed().as_secs_f64()
    );
    if args.benchmark || args.benchmark_all {
        return compare::run(&mut scene, args.benchmark_all);
    }
    let dest = args
        .output
        .clone()
        .or(args.destination.clone())
        .unwrap_or_else(|| {
            if args.viewer
                || args.interactive
                || scene.settings.format == Some(render::settings::Format::Png)
            {
                PathBuf::from("image.png")
            } else {
                PathBuf::from("image.ppm")
            }
        });
    if args.viewer || args.interactive {
        #[cfg(feature = "viewer")]
        return render::viewer::run(scene, dest, args);
        #[cfg(not(feature = "viewer"))]
        return Err("Rebuild with --features preview".into());
    }
    dispatch::run(&mut scene, &dest)?;
    println!("End to end {:.4} s", start.elapsed().as_secs_f64());
    Ok(())
}
