use std::fs::File;
use std::io::{self, BufWriter, Write};

fn main() -> io::Result<()> {
    // Image
    let image_width = 256;
    let image_height = 256;

    // Output file
    let file = File::create("image.ppm")?;
    let mut writer = BufWriter::new(file);

    // PPM header
    writeln!(writer, "P3")?;
    writeln!(writer, "{image_width} {image_height}")?;
    writeln!(writer, "255")?;

    // Render
    for j in 0..image_height {
        eprint!("\rScanlines remaining: {} ", image_height - j);

        for i in 0..image_width {
            let r = i as f64 / (image_width - 1) as f64;
            let g = j as f64 / (image_height - 1) as f64;
            let b = 0.0;

            let ir = (255.999 * r) as i32;
            let ig = (255.999 * g) as i32;
            let ib = (255.999 * b) as i32;

            writeln!(writer, "{ir} {ig} {ib}")?;
        }
    }

    eprintln!("\rDone.                 ");

    writer.flush()?;

    Ok(())
}