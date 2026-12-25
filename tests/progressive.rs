use clap::Parser;
use render::{
    controller,
    parser::{self, Scene},
    progressive::{self, Display, Moment, Options},
    renderer::{Engine, Image},
    settings::{Backend, Cli},
};
use std::path::Path;
fn scene(args: &[&str]) -> Scene {
    let cli = Cli::parse_from(
        [
            "Render",
            "scenes/single.json",
            "--width",
            "17",
            "--height",
            "11",
            "--threads",
            "2",
            "--samples",
            "9",
            "--tile-size",
            "4",
        ]
        .into_iter()
        .chain(args.iter().copied()),
    );
    parser::load_with(cli.scene.as_deref().unwrap(), Some(&cli)).unwrap()
}
#[test]
fn validated_reload_preserves_geometry() {
    let f = std::env::temp_dir().join(format!("preview-reload-{}.json", std::process::id()));
    let mut doc: serde_json::Value =
        serde_json::from_str(include_str!("../scenes/single.json")).unwrap();
    doc["preview"] =
        serde_json::json!({"render_scale":0.25,"target_fps":24,"tile_order":"center_out"});
    std::fs::write(&f, doc.to_string()).unwrap();
    let cli = Cli::parse_from(["Render", "--interactive", "--target-fps", "30"]);
    let s = parser::load_with(&f, Some(&cli)).unwrap();
    assert_eq!(s.preview.target_fps, Some(30));
    std::fs::write(&f, b"{").unwrap();
    assert!(parser::reload(&s, &cli).is_err());
    doc["camera"]["vfov"] = 30.into();
    std::fs::write(&f, doc.to_string()).unwrap();
    let next = parser::reload(&s, &cli).unwrap();
    assert!(std::sync::Arc::ptr_eq(&next.world, &s.world));
    assert_eq!(next.camera.vfov, 30.);
    doc["objects"][0]["radius"] = 0.75.into();
    std::fs::write(&f, doc.to_string()).unwrap();
    let changed = parser::reload(&next, &cli).unwrap();
    assert!(!std::sync::Arc::ptr_eq(&next.world, &changed.world));
    std::fs::remove_file(f).unwrap();
}
fn render(s: &Scene) -> Image {
    Engine::new(s).unwrap().render(s, |_| Ok(())).unwrap()
}
#[test]
fn schedules_and_weighted_passes() {
    let mut s = scene(&[]);
    let reference = render(&s);
    for kind in [
        "random",
        "checkerboard",
        "scanline",
        "center_out",
        "dynamic",
    ] {
        let mut v = progressive::order(5, 3, kind, 1);
        v.sort_unstable();
        assert_eq!(v, (0..15).collect::<Vec<_>>());
        s.preview.tile_order = Some(kind.to_string());
        s.preview.partial = true;
        s.settings.progressive = true;
        s.settings.batch_size = 4;
        s.preview.increasing = true;
        for b in [
            Backend::Sequential,
            Backend::Rayon,
            Backend::Crossbeam,
            Backend::Hybrid,
        ] {
            s.settings.backend = b;
            let mut passes = vec![];
            let out = Engine::new(&s)
                .unwrap()
                .render(&s, |i| {
                    if !i.partial {
                        passes.push(i.samples)
                    }
                    assert!(i.counts.iter().all(|&n| n <= 9));
                    Ok(())
                })
                .unwrap();
            assert_eq!(passes, [1, 2, 4, 8, 9]);
            assert_eq!(reference.pixels, out.pixels);
            assert!(out.counts.iter().all(|&n| n == 9));
        }
    }
}
#[test]
fn checkpoint_continuation() {
    let mut s = scene(&["--progressive", "--batch-size", "3"]);
    let id = progressive::identity(&s).unwrap();
    let file = std::env::temp_dir().join(format!("render-state-{}.bin", std::process::id()));
    let full = Engine::new(&s)
        .unwrap()
        .render(&s, |i| {
            if i.samples == 3 {
                progressive::save(&file, id, i)?;
            }
            Ok(())
        })
        .unwrap();
    s.preview.resume = Some(file.clone());
    s.settings.threads = 1;
    s.settings.batch_size = 2;
    assert_eq!(render(&s).pixels, full.pixels);
    s.settings.seed += 1;
    assert!(progressive::load(&file, &s).is_err());
    s.settings.seed -= 1;
    s.camera.lookfrom.x += 0.1;
    assert!(progressive::load(&file, &s).is_err());
    std::fs::write(&file, b"bad").unwrap();
    assert!(progressive::load(&file, &s).is_err());
    std::fs::remove_file(file).unwrap();
}
#[test]
fn variance_and_display() {
    use glam::DVec3 as V;
    let mut m = Moment::default();
    m.add(V::ZERO);
    m.add(V::ONE);
    assert!((m.mean - 0.5).abs() < 1e-12 && (m.m2 - 0.5).abs() < 1e-12);
    let mut s = scene(&[
        "--adaptive",
        "--min-samples",
        "2",
        "--batch-size",
        "1",
        "--variance-threshold",
        "100",
    ]);
    let out = render(&s);
    assert!(out.moments.iter().all(|m| m.count == 2));
    s.preview.adaptive = false;
    s.camera.samples_per_pixel = 2;
    assert_eq!(render(&s).pixels, out.pixels);
    assert_eq!(Display::default().rgb(V::splat(0.25)), [127; 3]);
    assert_eq!(
        Display {
            invalid: true,
            ..Default::default()
        }
        .rgb(V::NAN),
        [255, 0, 255]
    );
    assert_eq!(Image::new(2, 2).unwrap().average(0), V::ZERO);
    let opt: Options = serde_json::from_str(r#"{"gamma":2.2,"tone_mapping":"aces"}"#).unwrap();
    assert_eq!(opt.display().gamma, 1);
}
#[test]
fn camera_and_isolation() {
    let mut c = scene(&[]).camera;
    let at = c.lookat;
    let d = at.distance(c.lookfrom);
    for _ in 0..1000 {
        controller::rotate(&mut c, 0.003, 0.01, true)
    }
    assert_eq!(c.lookat, at);
    assert!(c.validate().is_ok());
    controller::move_by(&mut c, 1., 0., 1.);
    assert!((c.lookfrom.distance(c.lookat) - d).abs() < 1e-10);
    controller::scale(&mut c, 0.5);
    assert_eq!(c.image_width, 9);
    let p = Path::new("scenes/single.json");
    let cli = Cli::parse_from(["Render", "--preview"]);
    assert!(!cli.interactive && !cli.viewer);
    assert_eq!(
        parser::load_with(p, Some(&cli))
            .unwrap()
            .camera
            .samples_per_pixel,
        8
    );
    assert_eq!(scene(&["--interactive"]).settings.backend, Backend::Hybrid);
}
