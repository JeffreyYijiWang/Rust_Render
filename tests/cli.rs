use std::{fs, process::Command};

#[test]
fn encodings_and_batches_match_and_invalid_input_preserves_output() {
    let dir = std::env::temp_dir().join(format!("render-tests-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let mut reference = None;
    for (name, format) in [
        ("ascii.ppm", "p3"),
        ("binary.ppm", "p6"),
        ("frame.png", "png"),
    ] {
        let path = dir.join(name);
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_Render"));
        cmd.args([
            "scenes/single.json",
            "--width",
            "17",
            "--height",
            "9",
            "--threads",
            "2",
            "--samples",
            "3",
            "--format",
            format,
            "--output",
        ])
        .arg(&path);
        if format == "png" {
            cmd.args(["--checkpoint", "--batch-size", "2"]);
        }
        let result = cmd.output().unwrap();
        assert!(result.status.success(), "{result:?}");
        let img = image::open(&path).unwrap().to_rgb8();
        assert_eq!(img.dimensions(), (17, 9));
        assert_eq!(reference.get_or_insert_with(|| img.clone()), &img);
        let before = fs::read(&path).unwrap();
        assert!(
            !cmd.args(["--tile-size", "0"])
                .output()
                .unwrap()
                .status
                .success()
        );
        assert_eq!(before, fs::read(&path).unwrap());
    }
    assert!(fs::read_dir(&dir).unwrap().count() > 3);
    fs::remove_dir_all(dir).unwrap();
}
