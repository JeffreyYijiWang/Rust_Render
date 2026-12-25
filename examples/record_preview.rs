//! Capture the CPU viewer's progressive framebuffer without opening a window.
use clap::Parser;
use render::{
    parser,
    renderer::{Engine, Result},
    settings::{Backend, Cli},
};
use std::{fs, io::Write, time::Instant};

fn main() -> Result<()> {
    let cli = Cli::parse();
    let path = cli.scene.as_ref().ok_or("Supply a scene")?;
    let dir = cli
        .output
        .as_ref()
        .ok_or("Supply a new --output directory")?;
    let mut scene = parser::load_with(path, Some(&cli))?;
    if !matches!(
        scene.settings.backend,
        Backend::Sequential | Backend::Rayon | Backend::Crossbeam | Backend::Hybrid
    ) || scene.preview.adaptive
        || scene.preview.resume.is_some()
    {
        return Err("Select a CPU scheduler with fixed sampling and a fresh accumulation".into());
    }
    scene.settings.progressive = true;
    scene.preview.partial = true;
    let display = scene.preview.display();
    let engine = Engine::new(&scene)?;
    fs::create_dir_all(
        dir.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(std::path::Path::new(".")),
    )?;
    fs::create_dir(dir)?;
    let mut log = fs::File::create(dir.join("frames.csv"))?;
    writeln!(log, "file,elapsed_s,mean_spp,complete_pass")?;
    let start = Instant::now();
    let mut last = -1.;
    let mut index = 0;
    engine.render(&scene, |frame| {
        let mean =
            frame.counts.iter().map(|&x| x as u64).sum::<u64>() as f64 / frame.pixels.len() as f64;
        // Keep early tile updates, then thin partial frames as passes grow.
        if frame.partial && mean - last < (frame.samples as f64 / 5.).max(0.04) {
            return Ok(());
        }
        let elapsed = start.elapsed().as_secs_f64();
        let name = format!("{index:04}.png");
        let bytes: Vec<u8> = (0..frame.pixels.len())
            .flat_map(|i| display.rgb(frame.diagnostic(i, &scene.preview)))
            .collect();
        image::save_buffer(
            dir.join(&name),
            &bytes,
            frame.width as u32,
            frame.height as u32,
            image::ColorType::Rgb8,
        )?;
        writeln!(log, "{name},{elapsed:.4},{mean:.6},{}", !frame.partial)?;
        index += 1;
        last = mean;
        Ok(())
    })?;
    println!("Saved {index} frames to {}", dir.display());
    Ok(())
}
