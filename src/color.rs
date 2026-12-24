use crate::math::{Color, Real};
use std::io::{self, Write};

// Convert [0, 1] to [0, 255]
fn channel(value: Real) -> u8 {
    (255.999 * value.clamp(0.0, 1.0)) as u8
}

pub fn write_color(
    out: &mut impl Write,
    pixel: Color,
) -> io::Result<()> {
    let r = channel(pixel.x);
    let g = channel(pixel.y);
    let b = channel(pixel.z);

    writeln!(out, "{r} {g} {b}")
}