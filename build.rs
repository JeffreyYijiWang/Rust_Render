fn main() {
    println!("cargo:rerun-if-changed=shaders");
    let dir = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    if std::env::var_os("CARGO_FEATURE_GPU").is_some() {
        let shared = std::fs::read_to_string("shaders/brdf.glsl").unwrap();
        let code = shared.lines().map(wgsl).collect::<Vec<_>>().join("\n");
        std::fs::write(dir.join("brdf.wgsl"), code).unwrap();
    }
    if std::env::var_os("CARGO_FEATURE_VULKAN").is_none() {
        return;
    }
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

// Our shared math uses only scalar/vector expressions and one declaration
// per line. Convert those declarations, keeping one source for both GPUs.
fn wgsl(line: &str) -> String {
    let s = line.trim();
    let mut result = s.to_string();
    if let Some((ty, rest)) = s.split_once(' ')
        && matches!(
            ty,
            "float" | "vec2" | "vec3" | "vec4" | "mat3" | "bool" | "Mat"
        )
    {
        if let Some(signature) = rest.strip_suffix("){") {
            let (name, args) = signature.split_once('(').unwrap();
            let params = args
                .split(',')
                .map(|arg| {
                    let (t, n) = arg.trim().split_once(' ').unwrap();
                    format!("{n}:{t}")
                })
                .collect::<Vec<_>>()
                .join(",");
            result = format!("fn {name}({params})->{ty}{{");
        } else {
            let (name, value) = rest.split_once('=').expect("initialize shader variables");
            result = format!("var {name}:{ty}={value}");
        }
    }
    result
        .replace("float", "f32")
        .replace("vec2", "vec2f")
        .replace("vec3", "vec3f")
        .replace("vec4", "vec4f")
        .replace("mat3", "mat3x3f")
        .replace("rnd()", "rand()")
        .replace("pi", "PI")
}
