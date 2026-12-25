//! End-to-end CPU rendering benchmark. Keep the Rayon pool and scene alive
//! across trials and compare the exact PPM bytes outside each timed interval.
use crate::parser::load_scene;
use rayon::ThreadPoolBuilder;
use std::{
    error::Error,
    fs::{self, File},
    io::Write,
    path::PathBuf,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

const USAGE: &str = "Usage: cargo run --release -- --bench <scene.json> [threads e.g. 1,2,4,8] [repetitions] [new output directory]";

fn median(sorted: &[f64]) -> f64 {
    let m = sorted.len() / 2;
    (sorted[m] + sorted[(sorted.len() - 1) / 2]) / 2.
}

fn counts(arg: Option<String>, available: usize) -> Result<Vec<usize>, Box<dyn Error>> {
    let mut values = if let Some(arg) = arg {
        arg.split(',')
            .map(|s| s.trim().parse())
            .collect::<Result<Vec<usize>, _>>()?
    } else {
        let mut v: Vec<_> = [1, 2, 4, 8, 12, 16]
            .into_iter()
            .filter(|&n| n < available)
            .collect();
        v.push(available);
        v
    };
    values.push(1);
    values.sort_unstable();
    values.dedup();
    if values[0] == 0 || values.iter().any(|&n| n > rayon::max_num_threads()) {
        return Err("Invalid Rayon thread count".into());
    }
    Ok(values)
}

pub fn run(mut args: impl Iterator<Item = String>) -> Result<(), Box<dyn Error>> {
    let path = args.next().ok_or(USAGE)?;
    let available = std::thread::available_parallelism()?.get();
    let threads = counts(args.next(), available)?;
    let repeats: usize = args.next().unwrap_or_else(|| "3".into()).parse()?;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    let dir = PathBuf::from(
        args.next()
            .unwrap_or_else(|| format!("captures/bench-{stamp}")),
    );
    if repeats == 0 || args.next().is_some() {
        return Err(USAGE.into());
    }
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "optimized"
    };
    let start = Instant::now();
    let scene = load_scene(&path)?;
    let load_ms = start.elapsed().as_secs_f64() * 1000.;
    let cam = &scene.camera;
    let width = cam.image_width;
    let height = ((width as f64 / cam.aspect_ratio) as usize).max(1);
    let spp = cam.samples_per_pixel;
    let depth = cam.max_depth;
    let samples = width as f64 * height as f64 * spp as f64;
    if let Some(parent) = dir.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::create_dir(&dir)?;
    let mut raw = File::create(dir.join("trials.csv"))?;
    writeln!(
        raw,
        "round,order,threads,seconds,primary_samples_per_second,ppm_bytes"
    )?;
    let pools = threads
        .iter()
        .map(|&n| ThreadPoolBuilder::new().num_threads(n).build())
        .collect::<Result<Vec<_>, _>>()?;
    let mut times = vec![Vec::new(); threads.len()];
    let mut reference = Vec::new();
    let mut output = Vec::new();
    println!(
        "{path} | {width}x{height} | {spp} spp | {profile} | {available} logical CPUs available"
    );
    println!("Results in {}. Warming each pool once.", dir.display());
    // Rotate the starting pool each round to spread ordering effects.
    for round in 0..=repeats {
        for order in 0..threads.len() {
            let index = (order + round.saturating_sub(1)) % threads.len();
            let n = threads[index];
            output.clear();
            let start = Instant::now();
            pools[index].install(|| crate::renderer::legacy(&scene, &mut output))?;
            let sec = start.elapsed().as_secs_f64();
            if reference.is_empty() {
                reference.clone_from(&output);
            }
            if output != reference {
                return Err(format!(
                    "Image differs from the one-thread reference at {n} threads, round {round}"
                )
                .into());
            }
            if round == 0 {
                continue;
            }
            times[index].push(sec);
            writeln!(
                raw,
                "{round},{},{n},{sec:.9},{:.3},{}",
                order + 1,
                samples / sec,
                output.len()
            )?;
            println!("Round {round}/{repeats} | {n:2} threads | {sec:.4} s");
        }
    }
    for group in &mut times {
        group.sort_by(f64::total_cmp);
    }
    let baseline = median(&times[0]);
    let best = (0..threads.len())
        .min_by(|&a, &b| median(&times[a]).total_cmp(&median(&times[b])))
        .unwrap();
    let fastest = median(&times[best]);
    let mut summary = File::create(dir.join("summary.csv"))?;
    writeln!(
        summary,
        "threads,median_s,min_s,max_s,speedup,efficiency_pct,primary_samples_per_second"
    )?;
    let mut rows = String::new();
    for (&n, group) in threads.iter().zip(&times) {
        let sec = median(group);
        let speed = baseline / sec;
        let efficiency = 100. * speed / n as f64;
        let min = group[0];
        let max = group[repeats - 1];
        let rate = samples / sec;
        writeln!(
            summary,
            "{n},{sec:.9},{min:.9},{max:.9},{speed:.5},{efficiency:.3},{rate:.3}"
        )?;
        let percent = 100. * fastest / sec;
        let class = if n == threads[best] { "best" } else { "" };
        let millions = rate / 1e6;
        rows.push_str(&format!(r#"<tr class="{class}"><th>{n}</th><td class="plot"><div style="width:{percent:.3}%"></div></td><td>{speed:.2}×</td><td>{sec:.4}</td><td>{min:.4} – {max:.4}</td><td>{efficiency:.1}%</td><td>{millions:.3}</td></tr>"#));
    }
    let best_n = threads[best];
    let gain = baseline / fastest;
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    let scene_name = path
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let report = format!(
        include_str!("benchmark.html"),
        scene_name = scene_name,
        width = width,
        height = height,
        spp = spp,
        depth = depth,
        profile = profile,
        available = available,
        repeats = repeats,
        load_ms = load_ms,
        rows = rows,
        best_n = best_n,
        gain = gain,
        fastest = fastest,
        baseline = baseline,
        os = os,
        arch = arch
    );
    fs::write(dir.join("report.html"), report)?;
    println!("Fastest median: {best_n} threads, {fastest:.4} s ({gain:.2}x). All images matched.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn baseline_and_medians() {
        assert_eq!(counts(Some("4,2,4".into()), 8).unwrap(), vec![1, 2, 4]);
        assert!(counts(Some("0".into()), 8).is_err());
        assert_eq!(median(&[1., 3., 9.]), 3.);
        assert_eq!(median(&[1., 3., 5., 9.]), 4.);
    }
}
