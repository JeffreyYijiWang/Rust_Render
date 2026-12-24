use std::fs::File;
use std::io::{self, BufWriter, Write};
mod color;
mod math;
pub mod ray;

use crate::color::write_color;
use crate::math::{Color};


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
            let pixel_color = Color::new(
                i as f64 / (image_width - 1) as f64,
                j as f64 / (image_height - 1) as f64,
                0.0,
            );

            write_color(&mut writer, pixel_color)?;
        }
    }

    eprintln!("\rDone.                 ");

    writer.flush()?;

    Ok(())
}