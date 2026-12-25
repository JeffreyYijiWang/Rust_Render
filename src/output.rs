use crate::{
    math::Color,
    renderer::{Image, Result},
    settings::{Format, Settings},
};
use std::{fs::File, io::Write, path::Path};
pub fn rgb(color: Color, samples: usize, linear: bool) -> [u8; 3] {
    (color / samples as f64).to_array().map(|v| {
        if !v.is_finite() {
            return 0;
        }
        let x = v.clamp(0., 1.);
        (255.999 * if linear { x } else { x.sqrt() }) as u8
    })
}
pub fn rows(out: &mut dyn Write, img: &Image, height: usize, s: &Settings) -> std::io::Result<()> {
    for &pixel in &img.pixels[..height * img.width] {
        let bytes = rgb(pixel, img.samples, s.linear);
        if s.format == Some(Format::P6) {
            out.write_all(&bytes)?;
        } else {
            let [r, g, b] = bytes;
            writeln!(out, "{r} {g} {b}")?;
        }
    }
    Ok(())
}
pub fn header(out: &mut dyn Write, w: usize, h: usize, s: &Settings) -> std::io::Result<()> {
    writeln!(
        out,
        "{}\n{w} {h}\n255",
        if s.format == Some(Format::P6) {
            "P6"
        } else {
            "P3"
        }
    )
}
pub fn atomic<T>(
    path: &Path,
    run: impl FnOnce(&mut std::io::BufWriter<File>) -> Result<T>,
) -> Result<T> {
    let name = path
        .file_name()
        .ok_or("Missing output filename")?
        .to_string_lossy();
    let tmp = path.with_file_name(format!(".{name}.{}.part", std::process::id()));
    let file = File::create_new(&tmp)?;
    let write = || -> Result<T> {
        let mut out = std::io::BufWriter::new(file);
        let value = run(&mut out)?;
        out.flush()?;
        drop(out);
        std::fs::rename(&tmp, path)?;
        Ok(value)
    };
    let result = write();
    if result.is_err() {
        let _ = std::fs::remove_file(tmp);
    }
    result
}
pub fn save(img: &Image, path: &Path, s: &Settings) -> Result<()> {
    atomic(path, |out| {
        if s.format == Some(Format::Png) {
            use image::ImageEncoder;
            let bytes: Vec<_> = img
                .pixels
                .iter()
                .flat_map(|&v| rgb(v, img.samples, s.linear))
                .collect();
            image::codecs::png::PngEncoder::new(out).write_image(
                &bytes,
                img.width as u32,
                img.height as u32,
                image::ExtendedColorType::Rgb8,
            )?;
        } else {
            header(out, img.width, img.height, s)?;
            rows(out, img, img.height, s)?;
        }
        Ok(())
    })
}
