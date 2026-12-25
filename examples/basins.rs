//! Color the converged branch for each point of a uniform mirror seed grid.
use glam::DVec3 as V;
use render::{
    parser::load_scene,
    sms::{Counters, solver::Walk},
};
fn main() -> render::renderer::Result<()> {
    let scene = load_scene("scenes/sms/wave.json")?;
    let s = scene.sms.unwrap();
    let walk = Walk {
        sms: &s,
        x: V::ZERO,
        y: s.light.at(0.5, 0.5),
        offset: V::ZERO,
    };
    let mut stats = Counters::default();
    let mut roots: Vec<V> = vec![];
    let mut counts = [0; 128];
    let im = image::RgbImage::from_fn(192, 128, |i, j| {
        let seed = s.chain[0]
            .shape
            .at((j as f64 + 0.5) / 128., (i as f64 + 0.5) / 192.);
        let Some(root) = walk.solve([seed, V::ZERO], &mut stats) else {
            return image::Rgb([12, 18, 27]);
        };
        let k = roots
            .iter()
            .position(|p| p.distance(root.p[0]) < s.cfg.match_tolerance)
            .unwrap_or_else(|| {
                roots.push(root.p[0]);
                roots.len() - 1
            });
        counts[k] += 1;
        image::Rgb([
            35 + (k * 87 % 220) as u8,
            50 + (k * 143 % 206) as u8,
            225 - (k * 59 % 200) as u8,
        ])
    });
    for (i, p) in roots.iter().enumerate() {
        println!("root {i} {p} {}", counts[i])
    }
    println!("{stats:?}");
    im.save("benchmarks/transport/basins.png")?;
    Ok(())
}
