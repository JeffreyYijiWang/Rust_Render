fn main() {
    println!("cargo:rerun-if-changed=shaders");
    if std::env::var_os("CARGO_FEATURE_VULKAN").is_none() {
        return;
    }
    let dir = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    for stage in ["comp", "rgen", "rchit", "rmiss", "rint"] {
        let status = std::process::Command::new("glslc")
            .args([
                "--target-env=vulkan1.2",
                "-O",
                "-Ishaders",
                &format!("shaders/path.{stage}"),
                "-o",
            ])
            .arg(dir.join(format!("{stage}.spv")))
            .status()
            .expect("Install Vulkan SDK glslc for --features vulkan");
        assert!(status.success(), "glslc failed for {stage}");
    }
}
