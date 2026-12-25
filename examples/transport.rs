//! Raw linear CPU benchmark and selected primary ray replay.
use rand::{SeedableRng, rngs::StdRng};
use render::{
    integrator::{Stats, trace_keyed},
    parser::load_scene,
    renderer::{Engine, Result},
};
use std::{
    fs::File,
    io::{BufWriter, Write},
    time::Instant,
};
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    let start = Instant::now();
    let mut s = load_scene(&args[1])?;
    let prep = start.elapsed().as_secs_f64();
    let width = args[2].parse()?;
    if s.camera.height.is_some() && width != s.camera.image_width {
        s.camera.height = Some((width as f64 / s.camera.aspect_ratio).round().max(1.) as usize);
    }
    s.camera.image_width = width;
    s.camera.samples_per_pixel = args[3].parse()?;
    s.settings.seed = args[4].parse()?;
    s.settings.threads = args[5].parse()?;
    s.settings.tile_size = 8;
    if let Some(sms) = &mut s.sms {
        if let Some(mode) = args.get(7) {
            sms.cfg.mode = mode.clone()
        }
        if let Some(seed) = args.get(8) {
            sms.cfg.seed_strategy = seed.clone()
        }
        if let Some(n) = args.get(9) {
            let n: usize = n.parse()?;
            if n > 64 {
                return Err("Maximum 64 trials".into());
            }
            if n != 0 {
                sms.cfg.estimator = "unique".into();
                sms.cfg.unique_root_trials = n
            }
        }
    }
    if let Some(i) = args.get(10) {
        let i: usize = i.parse()?;
        let k: usize = args[11].parse()?;
        let key = s.settings.seed
            ^ (i as u64).wrapping_mul(0x9e3779b97f4a7c15)
            ^ (k as u64).wrapping_mul(0xd1b54a32d192ed03);
        let mut rng = StdRng::seed_from_u64(key);
        let w = s.camera.image_width;
        let frame = s.camera.initialize();
        let ray = frame.get_ray(i % w, i / w, k, &mut rng);
        let mut stats = Stats::default();
        let value = frame.expose(ray, &mut rng, |r, g| trace_keyed(&s, r, g, &mut stats, key));
        println!(
            "{}",
            serde_json::json!({"rgb":value.to_array(),"stats":stats,"pixel":i,"sample":k,"ray":ray.direction.to_array()})
        );
        return Ok(());
    }
    let engine = Engine::new(&s)?;
    let start = Instant::now();
    let im = engine.render(&s, |_| Ok(()))?;
    let seconds = start.elapsed().as_secs_f64();
    let mut f = BufWriter::new(File::create(&args[6])?);
    for i in 0..im.pixels.len() {
        for x in im.average(i).to_array() {
            f.write_all(&(x as f32).to_le_bytes())?
        }
    }
    f.flush()?;
    println!(
        "{}",
        serde_json::json!({"seconds":seconds,"prep":prep,"width":im.width,"height":im.height,"spp":im.samples,"seed":s.settings.seed,"threads":s.settings.threads,"stats":im.stats})
    );
    Ok(())
}
